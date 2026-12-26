//! 短夜 — 状態と規則 (純粋関数)。
//!
//! 灯の油は燃え続け、尽きたら夜が終わる。武器は無く、光そのものが魔物を
//! 焼く。どこを照らすかが唯一の操作で、1秒ごとに油を払って選ぶ:
//!
//! - 群れの真ん中を焼くか、落ちそうな1体を先に焼くか
//! - 焼き続けるか、落ちた火種を拾いに行くか (拾わなければ消える)
//!
//! 持ち帰った火種は、月へ向かって伸びる「灯の木」に使う。枝は3本 (火力・
//! 長さ・実入り) あり、どれか1本が先端まで届けば満月に挑める。

use super::super::state::{EnemyKind, LANTERN_Y, WORLD_W};

pub const TICKS_PER_SEC: f64 = 10.0;
const DT: f64 = 1.0 / TICKS_PER_SEC;

/// 光の柱の半幅 (強化なし)。
const BASE_HALF_WIDTH: f64 = 8.0;
/// 柱の中の魔物が1秒に受ける熱 (強化なし)。
const BASE_HEAT: f64 = 13.0;
/// 夜の始めの油 (秒)。
const BASE_OIL: f64 = 20.0;
const LANTERN_SPEED: f64 = 9.0;
/// 魔物がここまで降りると、灯の油を奪って消える。
pub const GROUND_Y: f64 = LANTERN_Y + 8.0;
const EMBER_FALL: f64 = 5.0;
/// 地面の火種が消えるまで。
pub const EMBER_REST_TICKS: u32 = 35;
const EMBER_CATCH: f64 = 8.0;
const EMBER_PULL: f64 = 14.0;
pub const BURST_TICKS: u32 = 5;
/// この間に次を焼けば連なりが続く。
const CHAIN_TICKS: u32 = 12;
/// 灯が消えてから木へ戻るまで。結果を見せる間。
const AFTERGLOW_TICKS: u32 = 14;
const IGNITE_TICKS: u32 = 25;
const METEOR_RADIUS: f64 = 15.0;
/// 満月が昇るまでの秒数。それまでは普通の夜として稼げる。
const MOON_RISES_AT: f64 = 5.0;
const MOON_HP: f64 = 3400.0;
/// 油虫1匹で戻る油 (秒)。
const OIL_MOTH_SECS: f64 = 1.5;
/// 油虫で戻せる合計の上限 (始めの油に対する割合)。上限が無いと、油虫だけで
/// 夜が終わらなくなる。
const OIL_BACK_CAP: f64 = 0.75;
const MAX_SHADES: usize = 90;

// ── 灯の木 ──────────────────────────────────────────────────────

/// 灯の木の節。下段が根で、上段ほど月に近い。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Wick,
    Oil,
    Swarm,
    Spread,
    Width,
    Magnet,
    Ignite,
    OilMoth,
    Chain,
    Meteor,
    Twin,
    Giant,
    Moon,
}

pub const NODE_COUNT: usize = 13;

struct NodeSpec {
    name: &'static str,
    effect: &'static str,
    /// (列, 段)。段0が月、段4が根。
    place: (u16, u16),
    max: u8,
    cost: f64,
    growth: f64,
}

impl Node {
    pub const ALL: [Node; NODE_COUNT] = [
        Node::Wick,
        Node::Oil,
        Node::Swarm,
        Node::Spread,
        Node::Width,
        Node::Magnet,
        Node::Ignite,
        Node::OilMoth,
        Node::Chain,
        Node::Meteor,
        Node::Twin,
        Node::Giant,
        Node::Moon,
    ];

    fn spec(self) -> NodeSpec {
        let s = |name, effect, place, max, cost, growth| NodeSpec { name, effect, place, max, cost, growth };
        match self {
            Node::Wick => s("芯", "光が熱くなる", (0, 4), 6, 15.0, 2.1),
            Node::Oil => s("油", "夜が3秒長くなる", (1, 4), 6, 15.0, 2.1),
            Node::Swarm => s("群れ", "魔物が増え、手強い者も混ざる", (2, 4), 6, 20.0, 2.2),
            Node::Spread => s("延焼", "焼けた魔物が弾け、周りも焼く", (0, 3), 4, 90.0, 2.2),
            Node::Width => s("幅", "光の柱が広がる", (1, 3), 5, 70.0, 2.1),
            Node::Magnet => s("引き寄せ", "火種を遠くから拾える", (2, 3), 3, 60.0, 2.3),
            Node::Ignite => s("引火", "光を出ても燃え続ける", (0, 2), 3, 260.0, 2.2),
            Node::OilMoth => s("油虫", "焼くと油が戻る虫が来る", (1, 2), 3, 240.0, 2.2),
            Node::Chain => s("連なり", "続けて焼くほど火種が増える", (2, 2), 3, 220.0, 2.2),
            Node::Meteor => s("流星", "群れに星が落ちる", (0, 1), 3, 900.0, 2.0),
            Node::Twin => s("合わせ灯", "反対側にも光の柱が立つ", (1, 1), 1, 1400.0, 1.0),
            Node::Giant => s("巨影", "火種を抱えた大物が来る", (2, 1), 3, 800.0, 2.0),
            Node::Moon => s("満月", "月が昇る。焼き尽くせば夜明け", (1, 0), 1, 4000.0, 1.0),
        }
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn effect(self) -> &'static str {
        self.spec().effect
    }

    pub fn place(self) -> (u16, u16) {
        self.spec().place
    }

    pub fn max_level(self) -> u8 {
        self.spec().max
    }

    pub fn from_index(i: usize) -> Option<Node> {
        Self::ALL.get(i).copied()
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&n| n == self).unwrap_or(0)
    }

    /// 1つ下にある節。根は `None`。満月は上段のどれからでも届く。
    pub fn roots(self) -> Vec<Node> {
        let (col, row) = self.place();
        Self::ALL
            .into_iter()
            .filter(|n| {
                let (c, r) = n.place();
                r == row + 1 && (self == Node::Moon || c == col)
            })
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub embers: u64,
    pub levels: [u8; NODE_COUNT],
    pub nights: u32,
    pub best: u64,
    /// 満月を焼き尽くした夜 (何夜目か)。
    pub dawn: Option<u32>,
    pub seed: u32,
}

impl Progress {
    pub fn level(&self, node: Node) -> u8 {
        self.levels[node.index()]
    }

    fn lv(&self, node: Node) -> f64 {
        self.level(node) as f64
    }

    /// 買えるところまで枝が伸びているか。
    pub fn reachable(&self, node: Node) -> bool {
        let below = node.roots();
        below.is_empty() || below.into_iter().any(|n| self.level(n) > 0)
    }

    /// 次の1段の値段。伸ばしきった節は `None`。
    pub fn cost(&self, node: Node) -> Option<u64> {
        let spec = node.spec();
        let level = self.level(node);
        (level < spec.max).then(|| (spec.cost * spec.growth.powi(level as i32)).round() as u64)
    }

    pub fn affordable(&self, node: Node) -> bool {
        self.reachable(node) && self.cost(node).is_some_and(|c| c <= self.embers)
    }

    pub fn buy(&mut self, node: Node) -> bool {
        if !self.affordable(node) {
            return false;
        }
        self.embers -= self.cost(node).unwrap_or(0);
        self.levels[node.index()] += 1;
        true
    }

    pub fn half_width(&self) -> f64 {
        BASE_HALF_WIDTH + 2.0 * self.lv(Node::Width)
    }

    fn heat(&self) -> f64 {
        BASE_HEAT * 1.38f64.powf(self.lv(Node::Wick))
    }

    fn oil(&self) -> f64 {
        BASE_OIL + 3.0 * self.lv(Node::Oil)
    }

    fn catch_radius(&self) -> f64 {
        EMBER_CATCH + 9.0 * self.lv(Node::Magnet)
    }

    /// 群れを増やすほど、同じ魔物も硬くなる。
    fn toughness(&self) -> f64 {
        1.0 + 0.22 * self.lv(Node::Swarm)
    }
}

// ── 夜 ──────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Shade {
    pub id: u32,
    pub kind: EnemyKind,
    pub x: f64,
    pub y: f64,
    pub prev: (f64, f64),
    pub hp: f64,
    pub max_hp: f64,
    pub value: u64,
    /// 光を出た後も燃え続ける残りtick。
    pub burning: u32,
    pub lit: bool,
    /// 焼くと油が戻る虫。
    pub oily: bool,
}

#[derive(Clone, Debug)]
pub struct Ember {
    pub x: f64,
    pub y: f64,
    pub prev: (f64, f64),
    pub value: u64,
    pub rest_ticks: u32,
    pub caught: bool,
}

#[derive(Clone, Debug)]
pub struct Burst {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub ticks_left: u32,
    pub kind: EnemyKind,
}

/// 夜の中で起きた出来事の数。音と演出は前フレームとの差で鳴らす。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub kills: u32,
    pub embers: u32,
    pub leaks: u32,
    pub meteors: u32,
}

#[derive(Clone, Debug)]
pub struct Night {
    pub x: f64,
    pub prev_x: f64,
    pub target_x: f64,
    pub oil: f64,
    pub oil_max: f64,
    pub ticks: u32,
    pub shades: Vec<Shade>,
    pub embers: Vec<Ember>,
    pub bursts: Vec<Burst>,
    pub gained: u64,
    pub chain: u32,
    pub chain_left: u32,
    pub best_chain: u32,
    pub meteor: Option<(f64, f64, u32)>,
    /// 直前に油を奪われてからのtick。
    pub leak_flash: u32,
    pub tally: Tally,
    /// 灯が消えた後の残りtick。`Some(0)` で木へ戻る。
    pub afterglow: Option<u32>,
    pub moon_felled: bool,
    pub steered: bool,
    oil_back: f64,
    spawn_debt: f64,
    next_id: u32,
}

impl Night {
    /// いま夜が終わったら持ち帰れる火種。灯へ飛んでいる途中のものも、もう
    /// 拾ったものとして数える。
    fn carried(&self) -> u64 {
        self.gained + self.embers.iter().filter(|e| e.caught).map(|e| e.value).sum::<u64>()
    }
}

/// 直前の夜の結果。木の画面の見出しに使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub gained: u64,
    pub kills: u32,
    pub best_chain: u32,
    pub is_best: bool,
    pub dawn: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ShortNight {
    pub progress: Progress,
    pub night: Option<Night>,
    pub last: Option<Outcome>,
    /// 木で最後に触れた節。効果を1行だけ下に出す。
    pub focus: Option<Node>,
    /// tickの間のどこを描いているか (0..=1)。
    pub frame_alpha: f64,
    /// 木の画面でも進む時計。明滅の位相に使う。
    pub clock: u64,
    /// 木の画面が出た直後の入力ロックの残りtick。夜の終わり際に押した指が、
    /// 現れたばかりの木を押さないようにする。
    pub guard: u32,
}

const TREE_GUARD_TICKS: u32 = 4;

fn roll(seed: &mut u32) -> f64 {
    let mut s = if *seed == 0 { 0x2545_F491 } else { *seed };
    s ^= s << 13;
    s ^= s >> 17;
    s ^= s << 5;
    *seed = s;
    s as f64 / u32::MAX as f64
}

impl ShortNight {
    pub fn start_night(&mut self) {
        let oil = self.progress.oil();
        self.progress.nights += 1;
        self.last = None;
        self.night = Some(Night {
            x: WORLD_W / 2.0,
            prev_x: WORLD_W / 2.0,
            target_x: WORLD_W / 2.0,
            oil,
            oil_max: oil,
            ticks: 0,
            shades: Vec::new(),
            embers: Vec::new(),
            bursts: Vec::new(),
            gained: 0,
            chain: 0,
            chain_left: 0,
            best_chain: 0,
            meteor: None,
            leak_flash: 0,
            tally: Tally::default(),
            afterglow: None,
            moon_felled: false,
            steered: false,
            oil_back: 0.0,
            // 始まってすぐ画面に魔物がいるよう、少し先に湧かせておく。
            spawn_debt: 5.0,
            next_id: 1,
        });
    }

    pub fn steer(&mut self, x: f64) {
        if let Some(night) = &mut self.night {
            night.target_x = x.clamp(0.0, WORLD_W);
            night.steered = true;
        }
    }

    pub fn nudge(&mut self, dx: f64) {
        if let Some(x) = self.night.as_ref().map(|n| n.target_x) {
            self.steer(x + dx);
        }
    }

    /// 夜を切り上げる。拾った火種は持ち帰れる。
    pub fn end_early(&mut self) {
        if let Some(night) = &mut self.night {
            night.oil = 0.0;
            pocket_caught(night);
            night.afterglow = Some(0);
        }
    }

    pub fn tick(&mut self) {
        self.clock += 1;
        self.guard = self.guard.saturating_sub(1);
        let Some(night) = &mut self.night else { return };
        let done = step(night, &mut self.progress);
        if done {
            self.settle();
        }
    }

    /// 木の節に触れる。1度目は効果を見せ、見せている節をもう1度押すと買う。
    /// 効果を読む前に火種が減らないようにする。買えたら `true`。
    pub fn touch(&mut self, node: Node) -> bool {
        if self.focus.replace(node) != Some(node) {
            return false;
        }
        self.progress.buy(node)
    }

    /// いま夜が終わったとした時の進行。夜の途中の保存と、夜の終わりの確定の
    /// 両方がこれを使うので、いつ閉じられても残るものが食い違わない。
    pub fn banked(&self) -> Progress {
        let mut p = self.progress.clone();
        if let Some(night) = &self.night {
            let gained = night.carried();
            p.embers += gained;
            p.best = p.best.max(gained);
            if night.moon_felled {
                p.dawn.get_or_insert(p.nights);
            }
        }
        p
    }

    /// 夜の途中で離れても、拾ったぶんは失わせない。
    pub fn settle(&mut self) {
        let settled = self.banked();
        let Some(night) = self.night.take() else { return };
        self.guard = TREE_GUARD_TICKS;
        let gained = night.carried();
        let is_best = gained > self.progress.best;
        self.progress = settled;
        self.last = Some(Outcome {
            gained,
            kills: night.tally.kills,
            best_chain: night.best_chain,
            is_best,
            dawn: night.moon_felled,
        });
    }
}

/// 1tick進める。夜が終わり、結果を見せ終えたら `true`。
fn step(n: &mut Night, p: &mut Progress) -> bool {
    n.prev_x = n.x;
    for s in &mut n.shades {
        s.prev = (s.x, s.y);
    }
    for e in &mut n.embers {
        e.prev = (e.x, e.y);
    }
    n.bursts.retain_mut(|b| {
        b.ticks_left -= 1;
        b.ticks_left > 0
    });
    n.leak_flash = n.leak_flash.saturating_sub(1);
    if let Some((_, _, left)) = &mut n.meteor {
        *left -= 1;
        if *left == 0 {
            n.meteor = None;
        }
    }

    if let Some(left) = &mut n.afterglow {
        if *left == 0 {
            return true;
        }
        *left -= 1;
        return false;
    }

    n.ticks += 1;
    n.oil -= DT;
    let dx = n.target_x - n.x;
    n.x += dx.clamp(-LANTERN_SPEED, LANTERN_SPEED);
    if n.chain_left > 0 {
        n.chain_left -= 1;
        if n.chain_left == 0 {
            n.chain = 0;
        }
    }

    spawn(n, p);
    move_shades(n);
    burn(n, p);
    gather(n, p);

    if n.moon_felled || n.oil <= 0.0 {
        n.oil = n.oil.max(0.0);
        pocket_caught(n);
        n.afterglow = Some(if n.moon_felled { AFTERGLOW_TICKS * 3 } else { AFTERGLOW_TICKS });
    }
    false
}

/// (体力, 火種, 落ちる速さ)。
fn stats(kind: EnemyKind) -> (f64, u64, f64) {
    match kind {
        EnemyKind::Swarmling => (5.0, 1, 15.0),
        EnemyKind::Husk => (52.0, 8, 9.0),
        EnemyKind::Charger => (26.0, 5, 24.0),
        EnemyKind::Wraith => (120.0, 22, 8.0),
        EnemyKind::Brute => (260.0, 60, 7.0),
        EnemyKind::FullMoonBoss => (MOON_HP, 0, 0.0),
        _ => (13.0, 2, 12.0),
    }
}

/// 地面まで降りた時に奪う油 (秒)。
fn leak(kind: EnemyKind) -> f64 {
    match kind {
        EnemyKind::Swarmling => 0.15,
        EnemyKind::Husk => 0.8,
        EnemyKind::Charger => 0.6,
        EnemyKind::Wraith => 1.2,
        EnemyKind::Brute => 2.0,
        _ => 0.35,
    }
}

fn add_shade(n: &mut Night, p: &Progress, kind: EnemyKind, x: f64, y: f64, oily: bool) {
    if n.shades.len() >= MAX_SHADES {
        return;
    }
    let (hp, value, _) = stats(kind);
    let hp = if kind == EnemyKind::FullMoonBoss { hp } else { hp * p.toughness() };
    n.shades.push(Shade {
        id: n.next_id,
        kind,
        x: x.clamp(4.0, WORLD_W - 4.0),
        y,
        prev: (x, y),
        hp,
        max_hp: hp,
        value,
        burning: 0,
        lit: false,
        oily,
    });
    n.next_id += 1;
}

fn spawn(n: &mut Night, p: &mut Progress) {
    let secs = n.ticks as f64 * DT;
    if p.level(Node::Moon) > 0 && n.ticks == (MOON_RISES_AT * TICKS_PER_SEC) as u32 {
        add_shade(n, p, EnemyKind::FullMoonBoss, WORLD_W / 2.0, 26.0, false);
    }
    let swarm = p.lv(Node::Swarm);
    // 夜が更けるほど増える。油を足して長く粘る意味が、時間に比例する以上になる。
    n.spawn_debt += DT * (1.3 + 0.4 * swarm) * (1.0 + secs / 60.0);
    while n.spawn_debt >= 1.0 {
        n.spawn_debt -= 1.0;
        let x = 5.0 + roll(&mut p.seed) * (WORLD_W - 10.0);
        let pick = roll(&mut p.seed);
        let odds = [
            (EnemyKind::Brute, 0.018 * p.lv(Node::Giant)),
            (EnemyKind::Wraith, if swarm >= 4.0 { 0.05 } else { 0.0 }),
            (EnemyKind::Charger, if swarm >= 3.0 { 0.10 } else { 0.0 }),
            (EnemyKind::Husk, if swarm >= 1.0 { 0.10 + 0.02 * swarm } else { 0.0 }),
            (EnemyKind::Swarmling, 0.13),
        ];
        let mut edge = 0.0;
        let kind = odds
            .into_iter()
            .find(|&(_, chance)| {
                edge += chance;
                pick < edge
            })
            .map_or(EnemyKind::Wisp, |(k, _)| k);
        match kind {
            // 羽虫は塊で来る。まとめて焼く気持ちよさの元。
            EnemyKind::Swarmling => {
                for _ in 0..4 {
                    let (dx, dy) = (roll(&mut p.seed) * 14.0 - 7.0, roll(&mut p.seed) * 12.0);
                    add_shade(n, p, kind, x + dx, -dy, false);
                }
            }
            _ => {
                let oily = kind == EnemyKind::Wisp && roll(&mut p.seed) < 0.05 * p.lv(Node::OilMoth);
                add_shade(n, p, kind, x, -4.0, oily);
            }
        }
    }
}

fn move_shades(n: &mut Night) {
    let secs = n.ticks as f64 * DT;
    let mut stolen = 0.0;
    let mut leaks = 0;
    n.shades.retain_mut(|s| {
        let (_, _, speed) = stats(s.kind);
        let phase = s.id as f64 * 1.7;
        if s.kind == EnemyKind::FullMoonBoss {
            s.x = WORLD_W / 2.0 + (secs * 0.55).sin() * 28.0;
            s.y = 26.0 + (secs * 0.8).sin() * 4.0;
            return true;
        }
        // 光の中では怯んで遅くなる。照らし続ければ必ず焼き切れる手応えにする。
        let pace = if s.lit { 0.45 } else { 1.0 };
        s.y += speed * DT * pace;
        s.x = (s.x + (secs * 1.4 + phase).sin() * 0.35).clamp(3.0, WORLD_W - 3.0);
        if s.y >= GROUND_Y {
            stolen += leak(s.kind);
            leaks += 1;
            return false;
        }
        true
    });
    if leaks > 0 {
        n.oil -= stolen;
        n.tally.leaks += leaks;
        n.leak_flash = 4;
        n.chain = 0;
        n.chain_left = 0;
    }
}

/// 光の柱の中心。合わせ灯があれば左右対称にもう1本立つ。
pub fn beams(x: f64, p: &Progress) -> Vec<f64> {
    if p.level(Node::Twin) > 0 {
        vec![x, WORLD_W - x]
    } else {
        vec![x]
    }
}

fn burn(n: &mut Night, p: &mut Progress) {
    let half = p.half_width();
    let heat = p.heat();
    let centers = beams(n.x, p);
    let ignite = p.lv(Node::Ignite);
    for s in &mut n.shades {
        let hits = centers.iter().filter(|&&c| (s.x - c).abs() <= half + s.kind.radius() * 0.6).count();
        s.lit = hits > 0 && s.y > -2.0 && s.y < LANTERN_Y;
        if s.lit {
            s.hp -= heat * DT * hits as f64;
            if ignite > 0.0 {
                s.burning = IGNITE_TICKS;
            }
        } else if s.burning > 0 {
            s.burning -= 1;
            s.hp -= heat * DT * 0.22 * ignite;
        }
    }
    drop_meteor(n, p, heat);

    // 弾けた火が次を焼き切ることもあるので、誰も倒れなくなるまで続ける。
    let spread = p.lv(Node::Spread);
    loop {
        let (dead, alive): (Vec<Shade>, Vec<Shade>) = n.shades.drain(..).partition(|s| s.hp <= 0.0);
        n.shades = alive;
        if dead.is_empty() {
            break;
        }
        for s in dead {
            fell(n, p, &s);
            if spread > 0.0 {
                let reach = 9.0 + 2.0 * spread + s.kind.radius();
                for other in &mut n.shades {
                    if (other.x - s.x).hypot(other.y - s.y) <= reach {
                        other.hp -= heat * (0.22 + 0.14 * spread);
                    }
                }
            }
        }
    }
}

fn drop_meteor(n: &mut Night, p: &Progress, heat: f64) {
    let level = p.level(Node::Meteor) as u32;
    if level == 0 || !n.ticks.is_multiple_of(55 - 10 * level) {
        return;
    }
    // 一番混み合った所へ落とす。
    let crowd = |s: &Shade| {
        n.shades.iter().filter(|o| (o.x - s.x).hypot(o.y - s.y) <= METEOR_RADIUS).count()
    };
    let Some(target) = n.shades.iter().filter(|s| s.y > 0.0).max_by_key(|s| crowd(s)).map(|s| (s.x, s.y)) else {
        return;
    };
    for s in &mut n.shades {
        if (s.x - target.0).hypot(s.y - target.1) <= METEOR_RADIUS {
            s.hp -= heat * 1.6;
        }
    }
    n.meteor = Some((target.0, target.1, BURST_TICKS));
    n.tally.meteors += 1;
}

fn fell(n: &mut Night, p: &Progress, s: &Shade) {
    n.tally.kills += 1;
    n.chain += 1;
    n.chain_left = CHAIN_TICKS;
    n.best_chain = n.best_chain.max(n.chain);
    let spread = p.lv(Node::Spread);
    let radius = if spread > 0.0 { 5.0 + 1.5 * spread + s.kind.radius() } else { s.kind.radius() };
    n.bursts.push(Burst { x: s.x, y: s.y, radius, ticks_left: BURST_TICKS, kind: s.kind });
    if s.kind == EnemyKind::FullMoonBoss {
        n.moon_felled = true;
        return;
    }
    if s.oily {
        let back = OIL_MOTH_SECS.min(n.oil_max * OIL_BACK_CAP - n.oil_back).max(0.0);
        n.oil_back += back;
        n.oil += back;
    }
    let bonus = 1.0 + 0.05 * p.lv(Node::Chain) * n.chain.min(20) as f64;
    // 端数は確率ではなく繰り上げにする。連なりを伸ばした実感を毎回返す。
    let mut left = (s.value as f64 * bonus).ceil() as u64;
    let pieces = left.clamp(1, 6);
    for i in 0..pieces {
        let value = left.div_ceil(pieces - i);
        left -= value;
        // 体の大きさのまわりへ散らす。並べて置くと1本の棒に見える。
        let turn = (i as f64 + s.id as f64 * 0.37) * 2.4;
        let away = (i as f64).sqrt() * 3.2;
        n.embers.push(Ember {
            x: (s.x + turn.cos() * away).clamp(1.0, WORLD_W - 1.0),
            y: (s.y + turn.sin() * away).min(LANTERN_Y),
            prev: (s.x, s.y),
            value,
            rest_ticks: EMBER_REST_TICKS,
            caught: false,
        });
    }
}

fn pocket_caught(n: &mut Night) {
    n.gained = n.carried();
    n.embers.retain(|e| !e.caught);
}

fn gather(n: &mut Night, p: &Progress) {
    let reach = p.catch_radius();
    let lamps = beams(n.x, p);
    let (mut got, mut count) = (0, 0);
    n.embers.retain_mut(|e| {
        // 合わせ灯があれば、近い方の灯へ集まる。
        let x = lamps.iter().copied().min_by(|a, b| (e.x - a).abs().total_cmp(&(e.x - b).abs())).unwrap_or(WORLD_W / 2.0);
        if !e.caught && (e.x - x).hypot((e.y - LANTERN_Y) * 0.6) <= reach {
            e.caught = true;
        }
        if e.caught {
            let (dx, dy) = (x - e.x, LANTERN_Y - e.y);
            let dist = dx.hypot(dy);
            if dist <= EMBER_PULL {
                got += e.value;
                count += 1;
                return false;
            }
            e.x += dx / dist * EMBER_PULL;
            e.y += dy / dist * EMBER_PULL;
            return true;
        }
        if e.y < LANTERN_Y {
            e.y = (e.y + EMBER_FALL).min(LANTERN_Y);
            return true;
        }
        e.rest_ticks -= 1;
        e.rest_ticks > 0
    });
    n.gained += got;
    n.tally.embers += count;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_embers(embers: u64) -> ShortNight {
        ShortNight { progress: Progress { embers, ..Progress::default() }, ..ShortNight::default() }
    }

    #[test]
    fn a_node_shows_its_effect_first_and_is_bought_on_the_second_touch() {
        let mut game = with_embers(100);
        assert!(!game.touch(Node::Wick));
        assert_eq!((game.focus, game.progress.embers), (Some(Node::Wick), 100));
        assert!(game.touch(Node::Wick));
        assert_eq!(game.progress.level(Node::Wick), 1);
    }

    #[test]
    fn a_branch_opens_only_after_the_node_below_it() {
        let mut p = Progress { embers: 1_000_000, ..Progress::default() };
        assert!(!p.buy(Node::Spread));
        assert!(p.buy(Node::Wick));
        assert!(p.buy(Node::Spread));
        assert!(!p.reachable(Node::Moon));
    }

    #[test]
    fn embers_flying_to_the_lantern_are_kept_when_the_night_ends() {
        let mut game = with_embers(0);
        game.start_night();
        let night = game.night.as_mut().unwrap();
        let ember = |caught, value| Ember { x: 10.0, y: 20.0, prev: (10.0, 20.0), value, rest_ticks: 30, caught };
        night.embers = vec![ember(true, 7), ember(false, 100)];
        assert_eq!(game.banked().embers, 7, "途中の保存にも含める");
        // 切り上げても、メニューへ直接離れても、同じだけ残る。
        let mut left = game.clone();
        left.settle();
        game.end_early();
        game.tick();
        for g in [&game, &left] {
            assert_eq!(g.progress.embers, 7);
            assert_eq!(g.last.unwrap().gained, 7);
        }
    }

    #[test]
    fn closing_the_page_mid_night_keeps_what_was_gathered() {
        let mut game = with_embers(5);
        game.start_night();
        game.night.as_mut().unwrap().gained = 12;
        assert_eq!(game.banked().embers, 17);
        assert_eq!(game.progress.embers, 5, "夜が終わるまで本体には足さない");
    }

    #[test]
    fn closing_the_page_right_after_felling_the_moon_keeps_the_dawn() {
        let mut game = with_embers(0);
        game.start_night();
        let night = game.night.as_mut().unwrap();
        night.gained = 30;
        night.moon_felled = true;
        let closed = game.banked();
        assert_eq!((closed.embers, closed.best, closed.dawn), (30, 30, Some(1)));
        // 見届けてから閉じても同じ記録になる。
        game.settle();
        let p = &game.progress;
        assert_eq!((p.embers, p.best, p.dawn), (30, 30, Some(1)));
        assert!(game.last.unwrap().is_best);
    }
}
