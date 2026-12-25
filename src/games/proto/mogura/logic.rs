//! もぐら — ルール。地面に線を引くと、もぐらがその通りに掘る。離れていても進む。
//!
//! 手の空いたもぐらは鉱脈で稼ぎ、線があれば掘りに回る。だから線を引くたびに
//! 「稼ぎを減らして先を急ぐか」を選ぶことになる。引ける線の長さには限りがあり、
//! 掘り終わると止まるので、帰る前にどこまで描いておくかが次に戻る時刻を決める。

use std::cell::Cell;

use super::relics;
use super::world::{layer_at, surface_at, Sight, World, DOTS_PER_METER, H, HOME, RICHES, SURFACE, W};
use crate::dot_field::Rgb;
use crate::games::proto::away::HOUR;
use crate::games::proto::{Rng, Touch};
use crate::sound;

pub const STEP: f64 = 1.0 / 60.0;
/// 道の点どうしの間隔 (点)。
const GAP: f32 = 2.0;
/// 掘った土から出る稼ぎ (1点ごと)。鉱脈を外した線でも手ぶらでは戻らない。
const SPOIL: f64 = 2.0;
/// 手の空いたもぐらが拾い集める稼ぎ (毎秒)。
const GLEAN: f64 = 0.05;
pub const TUNNEL: f32 = 3.4;
/// ここまで近づけば鉱脈・宝石・名所に届いたことになる。
const REACH_VEIN: f32 = 9.0;
const REACH_GEM: f32 = 7.0;
const REACH_SIGHT: f32 = 17.0;
const REACH_LUMP: f32 = 10.0;
/// 線を引き始められる、道からの近さ。
const GRAB: f32 = 13.0;
/// 留守の稼ぎが貯まる長さ。
pub const HEAP_SECS: f64 = 8.0 * HOUR;
/// 留守の間に掘り続ける長さの上限。
const AWAY_MAX: f64 = 72.0 * HOUR;
/// 名所1つごとの稼ぎの倍率。
const SIGHT_BONUS: f64 = 1.5;
const HELP: f32 = 0.35;
/// 掘り出し物1種ごとの稼ぎの上乗せ。
const RELIC_BONUS: f64 = 0.05;
/// 山を1つ越えるごとの、稼ぎと掘る速さの倍率。
const MOUNTAIN_BONUS: f64 = 2.0;
/// もぐらを押し続けて力が溜まるまで。
pub const URGE_STEPS: u32 = 50;
/// 溜めた一掘りで進む、ふだんの何秒ぶんか。柔らかい土では点の数で頭打ちにする。
const HEAVE_SECS: f32 = 5.0;
const HEAVE_NODES: usize = 4;
/// 蛍に指が届く近さと、灯した時に照らす広さ。
const REACH_FLY: f32 = 14.0;
pub const FLARE: f32 = 46.0;
const FLY_LIFE: u32 = 660;
/// 「次の山へ」の確かめを待つ長さ。
const PARTING_STEPS: u32 = 300;
/// 留守の掘り進みを見せ終えるまでの、おおよその長さ。
const REPLAY_STEPS: f32 = 200.0;
/// 触らなくなってから、掘っている所を映しに行くまで。
const FOLLOW_AFTER: u32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Mole,
    Claw,
    Lamp,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Mole, Tool::Claw, Tool::Lamp];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Mole => "もぐら",
            Tool::Claw => "爪",
            Tool::Lamp => "灯り",
        }
    }

    fn max(self) -> u8 {
        match self {
            Tool::Mole => 6,
            Tool::Claw => 16,
            Tool::Lamp => 8,
        }
    }
}

pub struct Node {
    pub x: f32,
    pub y: f32,
    pub parent: usize,
    /// 留守の間に掘られた道。戻った時に光らせる。
    pub fresh: bool,
}

/// これから掘る線。`from` は掘り進んだ先端。
pub struct Route {
    pub from: usize,
    pub ahead: Vec<(f32, f32)>,
    pub done: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Rest,
    Dig(usize),
    Mine(usize),
}

pub struct Mole {
    pub job: Job,
    pub at: usize,
    path: Vec<usize>,
    /// 向き (-1 か 1)。
    pub facing: f32,
}

/// 稼ぎを運ぶ光。見た目だけで、勘定は `earn` が済ませている。
pub struct Cart {
    pub node: usize,
    pub layer: usize,
    wait: u8,
}

pub struct Chip {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub life: f32,
    pub color: Rgb,
}

/// 留守の成果。受け取るまで画面に出しておく。
///
/// 掘った道は `from` 番目の点から順に、早回しで見せる。結果はもう決まっていて、
/// 隠してある地面を少しずつ開けていくだけなので、途中で受け取っても変わらない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Harvest {
    pub secs: f64,
    pub coins: f64,
    pub meters: f32,
    pub sights: Vec<Sight>,
    pub lumps: usize,
    from: usize,
    /// 早回しで見せる範囲の終わり。
    to: usize,
    seen: f32,
    pause: u32,
    /// まだ見せていない名所。
    hidden: Vec<Sight>,
}

/// 闇をただよう光。触れるとその場に灯り、まわりの地面が見えるようになる。
pub struct Fly {
    pub x: f32,
    pub y: f32,
    pub age: u32,
    drift: f32,
}

pub const RUB_W: usize = 54;
pub const RUB_H: usize = 48;

/// こすって土を落としている掘り出し物。
pub struct Rub {
    pub kind: usize,
    pub dirt: Vec<bool>,
    total: usize,
    /// 出てきてからのステップ数。
    pub out: u32,
    /// 初めて見つけた種類か。
    pub first: bool,
}

impl Rub {
    pub fn touched(&self) -> bool {
        self.dirt.iter().filter(|&&d| d).count() < self.total
    }
}

/// 地面の上に重ねて開いている物。
pub enum Desk {
    Rub(Rub),
    Shelf,
}

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Idle,
    /// 線を引いている (道の番号)。
    Draw(usize),
    Pan { x: f32, y: f32, cam: (f32, f32), moved: bool },
    /// 掘っているもぐらを押して急かしている (線の番号, 溜めたステップ)。
    Urge(usize, u32),
}

pub struct State {
    pub seed: u32,
    pub world: World,
    pub nodes: Vec<Node>,
    pub routes: Vec<Route>,
    pub moles: Vec<Mole>,
    pub carts: Vec<Cart>,
    pub chips: Vec<Chip>,
    pub coins: f64,
    pub levels: [u8; 3],
    pub found: [bool; 6],
    /// いくつめの山か (0 から)。
    pub mountain: u32,
    /// 持ち帰って、まだこすっていない塊 (掘り出し物の番号)。
    pub bag: Vec<usize>,
    pub relics: [bool; relics::COUNT],
    pub desk: Option<Desk>,
    pub fly: Option<Fly>,
    /// 蛍を灯した所。
    pub lamps: Vec<(f32, f32)>,
    /// もぐらを急かしたことがあるか。まだなら、押す所を指で見せる。
    pub hurried: bool,
    /// すぐ保存したい出来事があった。線を引いてそのまま閉じても失わないため。
    pub dirty: bool,
    /// 「次の山へ」を一度押した後、確かめを待つ残りのステップ数。
    pub parting: u32,
    /// 一掘りの揺れの残り。
    pub thump: u32,
    next_fly: u32,
    rng: Rng,
    pub harvest: Option<Harvest>,
    /// 名所を見つけた演出 (名所, 経過ステップ)。
    pub reveal: Option<(Sight, u32)>,
    pub camera: (f32, f32),
    pub view: Cell<(f32, f32)>,
    pub clock: u32,
    /// 留守の計算の間は音を鳴らさない。
    quiet: bool,
    hand: Hand,
    hands_off: u32,
}

impl State {
    pub fn new(seed: u32) -> Self {
        Self::on_mountain(seed, 0)
    }

    pub fn on_mountain(seed: u32, mountain: u32) -> Self {
        let mut s = Self {
            seed,
            mountain,
            world: World::generate(seed, mountain),
            bag: Vec::new(),
            relics: [false; relics::COUNT],
            desk: None,
            fly: None,
            lamps: Vec::new(),
            hurried: false,
            dirty: false,
            parting: 0,
            thump: 0,
            next_fly: 420,
            rng: Rng::new(seed ^ 0x5EED),
            nodes: vec![Node { x: HOME.0, y: HOME.1, parent: 0, fresh: false }],
            routes: Vec::new(),
            moles: Vec::new(),
            carts: Vec::new(),
            chips: Vec::new(),
            coins: 0.0,
            levels: [0; 3],
            found: [false; 6],
            harvest: None,
            reveal: None,
            camera: (0.0, 0.0),
            view: Cell::new((99.0, 130.0)),
            clock: 0,
            quiet: false,
            hand: Hand::Idle,
            hands_off: 0,
        };
        // 家の下の立て坑。線を引き始める場所が最初から見えるようにする。
        let mut at = 0;
        for i in 1..=5 {
            at = s.extend(at, HOME.0, HOME.1 + i as f32 * GAP);
        }
        s.refresh();
        s
    }

    /// 読み込んだ道や強化の段数から、明かりとつながりを作り直す。
    pub fn refresh(&mut self) {
        for i in 0..self.nodes.len() {
            self.touch_down(i);
        }
        self.repaint();
        while self.moles.len() < self.mole_count() {
            self.moles.push(Mole { job: Job::Rest, at: 0, path: Vec::new(), facing: 1.0 });
        }
        self.assign();
        for m in 0..self.moles.len() {
            self.moles[m].at = self.workplace(m);
        }
    }

    /// 見せてよい道だけで、掘れた所と明かりを塗り直す。
    fn repaint(&mut self) {
        self.world.dug.fill(false);
        self.world.lit.fill(0.0);
        for i in 0..self.shown() {
            self.open_node(i);
        }
        for i in 0..6 {
            if self.shows(Sight::ALL[i]) {
                self.open_sight(i);
            }
        }
        for i in 0..self.lamps.len() {
            let (x, y) = self.lamps[i];
            self.world.light(x, y, FLARE);
        }
    }

    fn open_node(&mut self, i: usize) {
        let (x, y) = (self.nodes[i].x, self.nodes[i].y);
        let reach = self.sight_radius();
        self.world.carve(x, y, TUNNEL);
        self.world.light(x, y, reach);
    }

    /// 画面に見せてよい道の点の数。留守の道は早回しが追いつくまで隠す。
    pub fn shown(&self) -> usize {
        match &self.harvest {
            Some(h) if self.replay().is_some() => h.from + h.seen as usize,
            _ => self.nodes.len(),
        }
    }

    pub fn shows(&self, sight: Sight) -> bool {
        self.found[sight as usize] && self.harvest.as_ref().is_none_or(|h| !h.hidden.contains(&sight))
    }

    /// 留守の道を見せている途中なら、その進み具合 (0..1)。
    pub fn replay(&self) -> Option<f32> {
        let h = self.harvest.as_ref()?;
        let total = h.to - h.from;
        (h.seen < total as f32).then(|| h.seen / total as f32)
    }

    pub fn mole_count(&self) -> usize {
        // 1匹が掘っていても、もう1匹は稼げる。
        2 + self.levels[Tool::Mole as usize] as usize
    }

    pub fn sight_radius(&self) -> f32 {
        19.0 + 3.5 * self.levels[Tool::Lamp as usize] as f32
    }

    /// 引いておける線の長さの合計 (点)。
    pub fn line_max(&self) -> f32 {
        (34 + 13 * self.levels[Tool::Lamp as usize] as i32) as f32 * DOTS_PER_METER as f32
    }

    pub fn line_used(&self) -> f32 {
        self.routes.iter().map(|r| r.ahead.len() as f32 * GAP).sum()
    }

    fn claw(&self) -> f32 {
        5.2 * 1.3_f32.powi(self.levels[Tool::Claw as usize] as i32) * (MOUNTAIN_BONUS as f32).powi(self.mountain as i32)
    }

    pub fn cost(&self, tool: Tool) -> Option<f64> {
        let n = self.levels[tool as usize];
        (n < tool.max()).then(|| {
            let n = n as i32;
            match tool {
                Tool::Mole => 60.0 * 11.0_f64.powi(n),
                Tool::Claw => 20.0 * 3.0_f64.powi(n),
                Tool::Lamp => 90.0 * 8.0_f64.powi(n),
            }
            .floor()
        })
    }

    pub fn buy(&mut self, tool: Tool) -> bool {
        let Some(cost) = self.cost(tool).filter(|&c| c <= self.coins && self.harvest.is_none()) else { return false };
        self.coins -= cost;
        self.levels[tool as usize] += 1;
        match tool {
            Tool::Mole => self.moles.push(Mole { job: Job::Rest, at: 0, path: Vec::new(), facing: 1.0 }),
            Tool::Lamp => {
                let reach = self.sight_radius();
                for i in 0..self.nodes.len() {
                    self.world.light(self.nodes[i].x, self.nodes[i].y, reach);
                }
            }
            Tool::Claw => {}
        }
        self.assign();
        true
    }

    pub fn depth_m(&self, y: f32) -> i32 {
        ((y - SURFACE as f32) / DOTS_PER_METER as f32).max(0.0) as i32
    }

    pub fn deepest(&self) -> i32 {
        self.nodes[..self.shown()].iter().map(|n| self.depth_m(n.y)).max().unwrap_or(0)
    }

    pub fn next_sight(&self) -> Option<Sight> {
        Sight::ALL.into_iter().find(|&s| !self.found[s as usize])
    }

    fn bonus(&self) -> f64 {
        let relics = self.relics.iter().filter(|&&r| r).count();
        SIGHT_BONUS.powi(self.found.iter().filter(|&&f| f).count() as i32) * (1.0 + RELIC_BONUS * relics as f64) * MOUNTAIN_BONUS.powi(self.mountain as i32)
    }

    fn vein_income(&self, v: usize) -> f64 {
        RICHES[self.world.veins[v].layer] * self.bonus()
    }

    /// 今の稼ぎ (毎秒)。
    pub fn income(&self) -> f64 {
        self.moles.iter().map(|m| match m.job {
            Job::Mine(v) => self.vein_income(v),
            Job::Rest => GLEAN * self.bonus(),
            Job::Dig(_) => 0.0,
        }).sum()
    }

    // ── 仕事の割り振り ────────────────────────────────────

    /// 線1本に1匹ずつ、残りは値打ちの高い鉱脈へ。それでも余れば掘りを手伝う。
    fn assign(&mut self) {
        let mut jobs: Vec<Job> = (0..self.routes.len()).map(Job::Dig).collect();
        let mut veins: Vec<usize> = (0..self.world.veins.len()).filter(|&v| self.world.veins[v].node.is_some()).collect();
        veins.sort_by_key(|&v| std::cmp::Reverse(self.world.veins[v].layer));
        jobs.extend(veins.into_iter().map(Job::Mine));
        let spare = self.moles.len().saturating_sub(jobs.len());
        for i in 0..spare {
            jobs.push(if self.routes.is_empty() { Job::Rest } else { Job::Dig(i % self.routes.len()) });
        }
        jobs.truncate(self.moles.len());
        // 今と同じ仕事が残っていれば、そのもぐらに続けさせる。
        let mut idle = Vec::new();
        for (m, mole) in self.moles.iter_mut().enumerate() {
            match jobs.iter().position(|&j| j == mole.job) {
                Some(p) => {
                    jobs.swap_remove(p);
                }
                None => idle.push(m),
            }
        }
        for (m, job) in idle.into_iter().zip(jobs) {
            self.moles[m].job = job;
        }
    }

    /// そのもぐらが居るべき道の点。
    fn workplace(&self, m: usize) -> usize {
        match self.moles[m].job {
            Job::Rest => 0,
            Job::Mine(v) => self.world.veins[v].node.unwrap_or(0),
            Job::Dig(r) => {
                let mut at = self.routes[r].from;
                // 手伝いは先頭の後ろに並ぶ。
                let rank = self.moles[..m].iter().filter(|o| o.job == Job::Dig(r)).count();
                for _ in 0..rank * 4 {
                    at = self.nodes[at].parent;
                }
                at
            }
        }
    }

    // ── 時間 ──────────────────────────────────────────────

    /// `dt` 秒ぶん掘り、稼ぐ。画面の前でも留守でも同じ計算をする。稼いだ額を返す。
    fn work(&mut self, dt: f64) -> f64 {
        let earned = self.income() * dt;
        let mut r = 0;
        while r < self.routes.len() {
            let crew = self.moles.iter().filter(|m| m.job == Job::Dig(r)).count();
            if crew > 0 {
                self.dig(r, dt as f32 * self.power(crew), usize::MAX);
            }
            if self.routes[r].ahead.is_empty() && self.hand != Hand::Draw(r) {
                self.drop_route(r);
            } else {
                r += 1;
            }
        }
        earned
    }

    fn dig(&mut self, r: usize, mut push: f32, most: usize) {
        for _ in 0..most {
            let Some(&(x, y)) = self.routes[r].ahead.first() else { return };
            // 体のすぐ先の土で硬さを測る。体の下はもう掘れている。
            let from = &self.nodes[self.routes[r].from];
            let (dx, dy) = (x - from.x, y - from.y);
            let ahead = (TUNNEL + 0.8) / dx.hypot(dy).max(0.1);
            let need = GAP * self.world.hardness_at(from.x + dx * ahead, from.y + dy * ahead) - self.routes[r].done;
            if push < need {
                self.routes[r].done += push;
                return;
            }
            push -= need;
            self.routes[r].done = 0.0;
            self.routes[r].ahead.remove(0);
            let from = self.routes[r].from;
            self.routes[r].from = self.extend(from, x, y);
            self.coins += SPOIL * RICHES[layer_at(y)] * self.bonus();
        }
    }

    /// 引いてある線を掘り終えるまでの秒数。
    pub fn eta(&self) -> Option<f64> {
        (0..self.routes.len())
            .filter_map(|r| {
                let route = &self.routes[r];
                let load: f32 = route.ahead.iter().map(|&(x, y)| GAP * self.world.hardness_at(x, y + TUNNEL)).sum();
                let crew = self.moles.iter().filter(|m| m.job == Job::Dig(r)).count();
                (crew > 0).then(|| (load / self.power(crew)) as f64)
            })
            .max_by(f64::total_cmp)
    }

    fn power(&self, crew: usize) -> f32 {
        self.claw() * (1.0 + HELP * (crew - 1) as f32)
    }

    fn drop_route(&mut self, r: usize) {
        self.routes.remove(r);
        self.hand = match self.hand {
            Hand::Draw(d) if d == r => Hand::Idle,
            Hand::Draw(d) if d > r => Hand::Draw(d - 1),
            Hand::Urge(d, _) if d == r => Hand::Idle,
            Hand::Urge(d, n) if d > r => Hand::Urge(d - 1, n),
            h => h,
        };
        for m in &mut self.moles {
            m.job = match m.job {
                Job::Dig(d) if d == r => Job::Rest,
                Job::Dig(d) if d > r => Job::Dig(d - 1),
                j => j,
            };
        }
        self.assign();
    }

    /// 道を1点のばす。
    fn extend(&mut self, parent: usize, x: f32, y: f32) -> usize {
        self.nodes.push(Node { x, y, parent, fresh: false });
        let at = self.nodes.len() - 1;
        self.open_node(at);
        if self.touch_down(at) {
            self.assign();
        }
        at
    }

    /// その点から届く物を取る。鉱脈がつながったら true。
    fn touch_down(&mut self, at: usize) -> bool {
        let (x, y) = (self.nodes[at].x, self.nodes[at].y);
        let mut linked = false;
        for v in self.world.veins.iter_mut().filter(|v| v.node.is_none()) {
            if (v.x - x).hypot(v.y - y) < REACH_VEIN {
                v.node = Some(at);
                linked = true;
            }
        }
        let mut bursts = Vec::new();
        for g in self.world.gems.iter_mut().filter(|g| !g.taken) {
            if (g.x - x).hypot(g.y - y) < REACH_GEM {
                g.taken = true;
                bursts.push((g.x, g.y, g.layer));
            }
        }
        for (gx, gy, layer) in bursts {
            self.coins += RICHES[layer] * 25.0;
            self.burst(gx, gy, super::world::riches_color(layer), 14);
            self.say(sound::EMBER);
        }
        for i in 0..self.world.lumps.len() {
            let l = &mut self.world.lumps[i];
            if !l.taken && (l.x - x).hypot(l.y - y) < REACH_LUMP {
                l.taken = true;
                let (lx, ly, kind) = (l.x, l.y, l.kind);
                self.bag.push(kind);
                self.burst(lx, ly, [0.80, 0.58, 0.38], 22);
                self.say(sound::ENHANCE);
            }
        }
        for i in 0..6 {
            let (sx, sy) = self.world.sights[i];
            if !self.found[i] && (sx - x).hypot(sy - y) < REACH_SIGHT {
                self.found[i] = true;
                self.open_sight(i);
                self.reveal = Some((Sight::ALL[i], 0));
                self.burst(sx, sy, Sight::ALL[i].color(), 60);
                self.say(sound::VICTORY);
            }
        }
        linked
    }

    fn say(&self, cue: &str) {
        if !self.quiet {
            sound::play(cue);
        }
    }

    fn open_sight(&mut self, i: usize) {
        let (x, y) = self.world.sights[i];
        for k in -5..=5 {
            self.world.carve(x + k as f32 * 3.0, y, 13.0 - (k as f32).abs() * 0.9);
        }
        self.world.light(x, y, 40.0);
    }

    fn burst(&mut self, x: f32, y: f32, color: Rgb, n: u32) {
        for i in 0..n {
            let a = i as f32 * 2.399;
            let v = 0.35 + 0.9 * ((i * 7 % 11) as f32 / 11.0);
            self.chips.push(Chip { x, y, vx: a.cos() * v, vy: a.sin() * v - 0.35, life: 1.0, color });
        }
        self.trim_chips();
    }

    /// 留守を過ごす。稼ぎは `HEAP_SECS` ぶんで頭打ち、掘るほうは線が尽きるまで続く。
    pub fn leave(&mut self, secs: f64) {
        if self.next_sight() == Some(Sight::Lake) && self.nodes.len() < 8 && self.routes.is_empty() {
            return;
        }
        self.hand = Hand::Idle;
        self.quiet = true;
        let (before, purse, had, bag) = (self.nodes.len(), self.coins, self.found, self.bag.len());
        let mut heap = 0.0;
        let total = secs.min(AWAY_MAX);
        let mut t = 0.0;
        while t < total && !(self.routes.is_empty() && t >= HEAP_SECS) {
            // 線が尽きたら、あとは同じ稼ぎが続くだけなのでまとめて進める。
            let dt = if self.routes.is_empty() { total.min(HEAP_SECS) - t } else { (total - t).min(2.0) };
            let earned = self.work(dt);
            if t < HEAP_SECS {
                heap += earned;
            }
            t += dt;
        }
        heap += self.coins - purse;
        self.coins = purse;
        for n in &mut self.nodes[before..] {
            n.fresh = true;
        }
        self.chips.clear();
        self.quiet = false;
        self.reveal = None;
        let mut h = self.harvest.take().unwrap_or_default();
        h.secs += secs;
        h.coins += heap;
        h.meters += (self.nodes.len() - before) as f32 * GAP / DOTS_PER_METER as f32;
        h.lumps += self.bag.len() - bag;
        h.sights.extend(Sight::ALL.into_iter().filter(|&s| self.found[s as usize] && !had[s as usize]));
        // 受け取らずにまた出かけたら、最初の留守からまとめて見せる。
        if h.from == 0 {
            h.from = before;
        }
        h.to = self.nodes.len();
        (h.seen, h.pause, h.hidden) = (0.0, 40, h.sights.clone());
        self.harvest = Some(h);
        self.fly = None;
        self.next_fly = 150;
        self.repaint();
        self.resume();
    }

    /// 留守の道を1ステップぶん先まで見せる。名所に着いたら少し立ち止まる。
    fn play_back(&mut self) {
        let Some(h) = &mut self.harvest else { return };
        let (from, to) = (h.from, h.to);
        if h.seen >= (to - from) as f32 {
            return;
        }
        if h.pause > 0 {
            h.pause -= 1;
            return;
        }
        let was = from + h.seen as usize;
        h.seen += ((to - from) as f32 / REPLAY_STEPS).max(0.25);
        let now = (from + h.seen as usize).min(to);
        for i in was..now {
            self.open_node(i);
            let (x, y) = (self.nodes[i].x, self.nodes[i].y);
            self.scatter(x, y, 2);
            let met = self.harvest.as_ref().and_then(|h| {
                let near = |s: Sight| (self.world.sights[s as usize].0 - x).hypot(self.world.sights[s as usize].1 - y) < REACH_SIGHT;
                h.hidden.iter().position(|&s| near(s))
            });
            if let Some((p, h)) = met.zip(self.harvest.as_mut()) {
                let sight = h.hidden.remove(p);
                h.pause = 55;
                self.unveil(sight);
            }
        }
        if self.clock.is_multiple_of(6) {
            sound::play(sound::EMBER);
        }
    }

    fn unveil(&mut self, sight: Sight) {
        let (x, y) = self.world.sights[sight as usize];
        self.open_sight(sight as usize);
        self.burst(x, y, sight.color(), 60);
        self.say(sound::VICTORY);
    }

    /// 掘った土を散らす。
    fn scatter(&mut self, x: f32, y: f32, n: u32) {
        let shade = super::world::index(x as i32, y as i32).map_or([0.4; 3], |i| self.world.shade[i]);
        for _ in 0..n {
            let (vx, vy) = (self.rng.range(-0.6, 0.6), self.rng.range(-0.7, -0.1));
            self.chips.push(Chip { x, y, vx, vy, life: 0.7, color: shade.map(|c| c * 1.7) });
        }
        self.trim_chips();
    }

    fn trim_chips(&mut self) {
        let extra = self.chips.len().saturating_sub(240);
        self.chips.drain(..extra);
    }

    /// 戻ってきた時の構え。もぐらは持ち場に着き、画面は掘っている所を映す。
    pub fn resume(&mut self) {
        for m in 0..self.moles.len() {
            self.moles[m].at = self.workplace(m);
            self.moles[m].path.clear();
        }
        self.hands_off = FOLLOW_AFTER;
        let deepest = self.nodes[..self.shown()].iter().max_by(|a, b| a.y.total_cmp(&b.y)).map(|n| (n.x, n.y));
        if let Some((x, y)) = self.spotlight().or(deepest) {
            self.camera = self.centered(x, y);
        }
    }

    pub fn collect(&mut self) -> bool {
        let Some(h) = self.harvest.take() else { return false };
        self.repaint();
        self.coins += h.coins;
        for n in &mut self.nodes {
            n.fresh = false;
        }
        if let Some(&s) = h.sights.last() {
            self.reveal = Some((s, 0));
        }
        self.assign();
        sound::play(if h.sights.is_empty() { sound::LEVEL_UP } else { sound::VICTORY });
        true
    }

    /// 1/60 秒進める。
    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        if self.desk.is_some() {
            self.tend(touch);
        } else {
            self.handle(touch);
        }
        // 早回しの間だけ手を止める。見せ終えたら、受け取る前でも働き続ける。
        if self.replay().is_some() {
            self.play_back();
        } else {
            self.coins += self.work(STEP);
            self.wander();
        }
        self.thump = self.thump.saturating_sub(1);
        self.parting = self.parting.saturating_sub(1);
        self.animate();
        self.aim_camera();
    }

    // ── 蛍 ────────────────────────────────────────────────

    /// 掘っている先の闇に、ときどき蛍が迷い込む。
    fn wander(&mut self) {
        if let Some(f) = &mut self.fly {
            f.age += 1;
            let t = f.age as f32;
            f.x += f.drift + (t * 0.05).sin() * 0.16;
            f.y += (t * 0.037).cos() * 0.14;
            if f.age > FLY_LIFE || f.x < -4.0 || f.x > W as f32 + 4.0 {
                self.fly = None;
            }
            return;
        }
        self.next_fly = self.next_fly.saturating_sub(1);
        if self.next_fly > 0 || self.deepest() < 6 {
            return;
        }
        let (vw, vh) = self.view.get();
        for _ in 0..12 {
            let x = self.camera.0.max(0.0) + self.rng.range(0.15, 0.85) * vw.min(W as f32);
            let y = self.camera.1 + self.rng.range(0.30, 0.85) * vh;
            let dark = super::world::index(x as i32, y as i32).is_some_and(|i| self.world.hardness[i] > 0.0 && self.world.lit[i] < 0.15);
            if dark {
                let drift = if x < W as f32 / 2.0 { 0.10 } else { -0.10 };
                self.fly = Some(Fly { x, y, age: 0, drift });
                break;
            }
        }
        self.next_fly = 1200 + self.rng.below(900) as u32;
    }

    /// 蛍を灯す。まわりの地面が見えたままになり、お礼に少し稼げる。
    fn flare(&mut self, x: f32, y: f32) {
        self.fly = None;
        self.lamps.push((x, y));
        self.world.light(x, y, FLARE);
        self.coins += (self.income() * 60.0).max(10.0);
        self.burst(x, y, [0.80, 1.0, 0.46], 40);
        self.say(sound::LEVEL_UP);
        self.dirty = true;
    }

    // ── 急かす ────────────────────────────────────────────

    /// 溜めた力で一息に掘る。
    fn heave(&mut self, r: usize) {
        let crew = self.moles.iter().filter(|m| m.job == Job::Dig(r)).count().max(1);
        self.dig(r, HEAVE_SECS * self.power(crew), HEAVE_NODES);
        let at = self.routes[r].from;
        let (x, y) = (self.nodes[at].x, self.nodes[at].y);
        self.scatter(x, y, 16);
        self.thump = 9;
        self.hurried = true;
        self.say(sound::DAMAGE);
    }

    // ── 掘り出し物 ────────────────────────────────────────

    /// 手元に届いた塊の数。早回しの途中では、まだ見せていない塊を数えない。
    pub fn arrived(&self) -> usize {
        let unseen = self.replay().and(self.harvest.as_ref()).map_or(0, |h| h.lumps);
        self.bag.len().saturating_sub(unseen)
    }

    /// 塊があればこすり始め、無ければ棚を開く。
    pub fn open_desk(&mut self) {
        self.desk = Some(match self.bag.first().filter(|_| self.arrived() > 0) {
            Some(&kind) => {
                let mut dirt = vec![false; RUB_W * RUB_H];
                let (cx, cy) = (RUB_W as f32 / 2.0, RUB_H as f32 / 2.0);
                for (i, d) in dirt.iter_mut().enumerate() {
                    let (x, y) = ((i % RUB_W) as f32 - cx + 0.5, (i / RUB_W) as f32 - cy + 0.5);
                    let a = y.atan2(x);
                    let lump = 1.0 + 0.05 * (a * 3.0 + kind as f32).sin() + 0.04 * (a * 7.0).cos();
                    *d = (x / 25.0).hypot(y / 22.5) < lump;
                }
                let total = dirt.iter().filter(|&&d| d).count();
                Desk::Rub(Rub { kind, dirt, total, out: 0, first: !self.relics[kind] })
            }
            None => Desk::Shelf,
        });
        self.say(sound::SELECT);
    }

    /// こすり面の左上 (画面の点)。
    pub fn rub_corner(&self) -> (f32, f32) {
        let (vw, vh) = self.view.get();
        (((vw - RUB_W as f32) / 2.0).round(), ((vh - RUB_H as f32) * 0.42).round())
    }

    fn tend(&mut self, touch: Touch) {
        let (vw, vh) = self.view.get();
        let (left, top) = self.rub_corner();
        let clock = self.clock;
        let Some(Desk::Rub(rub)) = &mut self.desk else {
            if touch.pressed {
                self.desk = None;
                self.say(sound::CLICK);
            }
            return;
        };
        if rub.out > 0 {
            rub.out += 1;
            if rub.out > 45 && touch.pressed {
                self.open_desk();
            }
            return;
        }
        if !touch.down {
            return;
        }
        let (x, y) = (touch.x * vw - left, touch.y * vh - top);
        let outside = x < -6.0 || y < -6.0 || x > RUB_W as f32 + 6.0 || y > RUB_H as f32 + 6.0;
        if touch.pressed && outside {
            // 塊は箱に残り、次に開いた時は最初からこすり直す。
            self.desk = None;
            return;
        }
        let mut fell = 0;
        for iy in -7i32..=7 {
            for ix in -7i32..=7 {
                let (dx, dy) = (x as i32 + ix, y as i32 + iy);
                if ix * ix + iy * iy <= 44 && (0..RUB_W as i32).contains(&dx) && (0..RUB_H as i32).contains(&dy) {
                    let d = &mut rub.dirt[dy as usize * RUB_W + dx as usize];
                    fell += u32::from(std::mem::take(d));
                }
            }
        }
        let left_over = rub.dirt.iter().filter(|&&d| d).count();
        let done = left_over * 100 < rub.total * 34;
        if done {
            rub.dirt.fill(false);
            rub.out = 1;
            self.relics[rub.kind] = true;
            // 渡した時点で箱から出す。見せている途中で閉じても、二重に渡さない。
            self.bag.remove(0);
            self.dirty = true;
            // もう持っている物は、10分ぶんの稼ぎに替わる。
            if !rub.first {
                self.coins += self.income() * 600.0;
            }
        }
        // 破片は世界の座標で飛ぶので、画面の位置から戻す。
        let (wx, wy) = (x + left + self.camera.0, y + top + self.camera.1);
        if fell > 0 {
            for _ in 0..(fell / 12 + 1).min(5) {
                let (vx, vy) = (self.rng.range(-0.8, 0.8), self.rng.range(-0.9, 0.1));
                self.chips.push(Chip { x: wx, y: wy, vx, vy, life: 0.9, color: [0.72, 0.50, 0.32] });
            }
            self.trim_chips();
            if clock.is_multiple_of(5) {
                self.say(sound::DRILL);
            }
        }
        if done {
            self.burst(vw / 2.0 + self.camera.0, top + RUB_H as f32 / 2.0 + self.camera.1, [1.0, 0.86, 0.46], 70);
            self.say(sound::VICTORY);
        }
    }

    // ── 次の山 ────────────────────────────────────────────

    pub fn can_climb(&self) -> bool {
        self.next_sight().is_none() && self.harvest.is_none() && self.reveal.is_none() && self.desk.is_none()
    }

    /// 掘り出し物だけを持って、次の山へ移る。稼ぎと道具を手放すので、二度押して決める。
    pub fn climb(&mut self) -> bool {
        if !self.can_climb() {
            return false;
        }
        if self.parting == 0 {
            self.parting = PARTING_STEPS;
            self.say(sound::SELECT);
            return false;
        }
        let mut next = Self::on_mountain(self.rng.roll(), self.mountain + 1);
        next.relics = self.relics;
        next.bag = std::mem::take(&mut self.bag);
        next.hurried = self.hurried;
        next.view = self.view.clone();
        *self = next;
        sound::play(sound::FLOOR_CLEAR);
        true
    }

    // ── 指 ────────────────────────────────────────────────

    fn handle(&mut self, touch: Touch) {
        let (vw, vh) = self.view.get();
        let (sx, sy) = (touch.x * vw, touch.y * vh);
        let (x, y) = (sx + self.camera.0, sy + self.camera.1);
        self.hands_off = if touch.down { 0 } else { self.hands_off.saturating_add(1) };
        if touch.pressed && on_crate(sx, sy) {
            self.open_desk();
            return;
        }
        if touch.pressed {
            if let Some(f) = self.fly.as_ref().filter(|f| (f.x - x).hypot(f.y - y) < REACH_FLY) {
                let (fx, fy) = (f.x, f.y);
                self.flare(fx, fy);
                self.hand = Hand::Idle;
                return;
            }
            self.hand = match self.urged(x, y).map(|r| Hand::Urge(r, 0)).or_else(|| self.grab(x, y).map(Hand::Draw)) {
                Some(hand) => hand,
                None => Hand::Pan { x: sx, y: sy, cam: self.camera, moved: false },
            };
        }
        match self.hand {
            Hand::Draw(r) if touch.down => {
                self.draw_to(r, x, y);
                // 端まで引いたら画面のほうが動き、続きを引ける。
                let edge = 14.0;
                let push = |at: f32, max: f32| if at > max - edge { 1.1 } else if at < edge { -1.1 } else { 0.0 };
                self.camera.0 += push(sx, vw);
                self.camera.1 += push(sy, vh);
                self.clamp_camera();
            }
            Hand::Pan { x: px, y: py, cam, moved } if touch.down => {
                let (dx, dy) = (sx - px, sy - py);
                let moved = moved || dx.hypot(dy) > 4.0;
                self.hand = Hand::Pan { x: px, y: py, cam, moved };
                if moved {
                    self.camera = (cam.0 - dx, cam.1 - dy);
                    self.clamp_camera();
                }
            }
            Hand::Urge(r, n) if touch.down => {
                self.hand = Hand::Urge(r, (n + 1) % URGE_STEPS);
                if n + 1 == URGE_STEPS {
                    self.heave(r);
                }
            }
            _ => {}
        }
        if touch.released {
            if let Hand::Draw(r) = self.hand {
                self.dirty = true;
                self.hand = Hand::Idle;
                if self.routes.get(r).is_some_and(|r| r.ahead.is_empty()) {
                    self.drop_route(r);
                }
            }
            self.hand = Hand::Idle;
        }
    }

    /// 掘っているもぐらに触れたなら、その線の番号。線の先のほうが近ければ引くのを優先する。
    fn urged(&self, x: f32, y: f32) -> Option<usize> {
        self.replay().is_none().then_some(())?;
        self.routes.iter().position(|r| {
            let mole = &self.nodes[r.from];
            let d = (mole.x - x).hypot(mole.y - y);
            r.ahead.last().is_some_and(|tip| d < 10.0 && d < (tip.0 - x).hypot(tip.1 - y))
        })
    }

    /// 急かしているもぐらの溜まり具合 (線の番号, 0..1)。
    pub fn urging(&self) -> Option<(usize, f32)> {
        match self.hand {
            Hand::Urge(r, n) => Some((r, n as f32 / URGE_STEPS as f32)),
            _ => None,
        }
    }

    /// 触れた所から線を引けるなら、その線の番号。線の先に触れたら続きを引く。
    fn grab(&mut self, x: f32, y: f32) -> Option<usize> {
        let tip = |r: &Route| r.ahead.last().copied().unwrap_or((self.nodes[r.from].x, self.nodes[r.from].y));
        let near_tip = self
            .routes
            .iter()
            .enumerate()
            .map(|(i, r)| (i, (tip(r).0 - x).hypot(tip(r).1 - y)))
            .filter(|&(_, d)| d < GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((r, _)) = near_tip {
            return Some(r);
        }
        let (from, d) = self.nodes.iter().enumerate().map(|(i, n)| (i, (n.x - x).hypot(n.y - y))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (d < GRAB && self.routes.len() < self.moles.len()).then(|| {
            self.routes.push(Route { from, ahead: Vec::new(), done: 0.0 });
            self.routes.len() - 1
        })
    }

    /// 線の先を指まで伸ばす。指が線の上を戻ったら、そこまで消す。
    pub fn draw_to(&mut self, r: usize, x: f32, y: f32) {
        let x = x.clamp(6.0, W as f32 - 7.0);
        let y = y.clamp(surface_at(x) + 5.0, H as f32 - 12.0);
        let route = &self.routes[r];
        let n = route.ahead.len();
        if n > 8 {
            if let Some(back) = route.ahead[..n - 6].iter().position(|p| (p.0 - x).hypot(p.1 - y) < 3.0) {
                self.routes[r].ahead.truncate(back + 1);
                return;
            }
        }
        let mut left = self.line_max() - self.line_used();
        loop {
            let route = &mut self.routes[r];
            let (px, py) = route.ahead.last().copied().unwrap_or((self.nodes[route.from].x, self.nodes[route.from].y));
            let d = (x - px).hypot(y - py);
            if d < GAP || left < GAP {
                break;
            }
            // セーブと同じ細かさに丸め、開き直しても同じ道になるようにする。
            let snap = |v: f32| (v * 10.0).round() / 10.0;
            route.ahead.push((snap(px + (x - px) / d * GAP), snap(py + (y - py) / d * GAP)));
            left -= GAP;
        }
        self.assign();
    }

    /// 保存してあった線を引き直す。
    pub fn restore_line(&mut self, from: usize, ahead: Vec<(f32, f32)>, done: f32) {
        self.routes.push(Route { from, ahead, done });
        self.assign();
    }

    /// 指を使わずに線を引く (自動プレイ用)。
    #[cfg(test)]
    pub fn plan(&mut self, from: usize, points: &[(f32, f32)]) {
        self.restore_line(from, Vec::new(), 0.0);
        for &(x, y) in points {
            self.draw_to(self.routes.len() - 1, x, y);
        }
    }

    pub fn drawing(&self) -> bool {
        matches!(self.hand, Hand::Draw(_))
    }

    pub fn scroll(&mut self, dy: f32) {
        self.hands_off = 0;
        self.camera.1 += dy;
        self.clamp_camera();
    }

    // ── 見た目の動き ──────────────────────────────────────

    /// 今いちばん見せたい所。
    fn spotlight(&self) -> Option<(f32, f32)> {
        if let Some((s, _)) = self.reveal {
            return Some(self.world.sights[s as usize]);
        }
        if let Some(h) = &self.harvest {
            // 名所に着いた時と見せ終えた後は名所を、掘っている間は一番深い所を映す。
            let met = h.sights.iter().rev().find(|s| !h.hidden.contains(s)).filter(|_| h.pause > 0 || self.replay().is_none());
            if let Some(&s) = met {
                return Some(self.world.sights[s as usize]);
            }
            let end = if self.replay().is_some() { self.shown() } else { h.to };
            let shown = &self.nodes[h.from.min(self.nodes.len() - 1)..end.max(h.from + 1).min(self.nodes.len())];
            return shown.iter().max_by(|a, b| a.y.total_cmp(&b.y)).map(|n| (n.x, n.y));
        }
        let node = self.routes.last().map(|r| r.from)?;
        Some((self.nodes[node].x, self.nodes[node].y))
    }

    fn centered(&self, x: f32, y: f32) -> (f32, f32) {
        let (vw, vh) = self.view.get();
        (x - vw / 2.0, y - vh * 0.45)
    }

    fn aim_camera(&mut self) {
        let wanted = self.reveal.is_some() || self.replay().is_some() || self.hands_off > FOLLOW_AFTER;
        if let Some((x, y)) = self.spotlight().filter(|_| wanted && self.hand == Hand::Idle) {
            let (tx, ty) = self.centered(x, y);
            let pull = if self.replay().is_some() { 0.12 } else { 0.06 };
            self.camera.0 += (tx - self.camera.0) * pull;
            self.camera.1 += (ty - self.camera.1) * pull;
        }
        self.clamp_camera();
    }

    fn clamp_camera(&mut self) {
        let (vw, vh) = self.view.get();
        let spare = W as f32 - vw;
        self.camera.0 = if spare <= 0.0 { spare / 2.0 } else { self.camera.0.clamp(0.0, spare) };
        self.camera.1 = self.camera.1.clamp(0.0, (H as f32 - vh).max(0.0));
    }

    fn animate(&mut self) {
        for m in 0..self.moles.len() {
            if !self.clock.is_multiple_of(2) {
                break;
            }
            let goal = self.workplace(m);
            let mole = &mut self.moles[m];
            if mole.path.first() != Some(&goal) && mole.at != goal {
                mole.path = way(&self.nodes, mole.at, goal);
            }
            if let Some(next) = mole.path.pop() {
                let dx = self.nodes[next].x - self.nodes[mole.at].x;
                if dx.abs() > 0.4 {
                    mole.facing = dx.signum();
                }
                mole.at = next;
            }
        }
        if self.clock.is_multiple_of(80) {
            for m in 0..self.moles.len() {
                if let Job::Mine(v) = self.moles[m].job {
                    if self.carts.len() < 60 && self.moles[m].path.is_empty() {
                        self.carts.push(Cart { node: self.moles[m].at, layer: self.world.veins[v].layer, wait: (m * 9 % 60) as u8 });
                    }
                }
            }
        }
        for c in &mut self.carts {
            if c.wait > 0 {
                c.wait -= 1;
            } else {
                c.node = self.nodes[c.node].parent;
            }
        }
        self.carts.retain(|c| c.node != 0);
        if self.clock.is_multiple_of(5) {
            for r in 0..self.routes.len() {
                if let Some(&(x, y)) = self.routes[r].ahead.first().filter(|_| self.harvest.is_none()) {
                    let shade = super::world::index(x as i32, y as i32).map_or([0.4; 3], |i| self.world.shade[i]);
                    let k = (self.clock / 5) as f32;
                    self.chips.push(Chip { x, y, vx: (k * 2.4).sin() * 0.5, vy: -0.25 - 0.3 * (k * 1.7).cos().abs(), life: 0.7, color: shade.map(|c| c * 1.7) });
                }
            }
        }
        for c in &mut self.chips {
            c.x += c.vx;
            c.y += c.vy;
            c.vy += 0.03;
            c.life -= 0.022;
        }
        self.chips.retain(|c| c.life > 0.0);
        if let Some((_, age)) = &mut self.reveal {
            *age += 1;
            if *age > 260 {
                self.reveal = None;
            }
        }
    }

    pub fn layer_of(&self, node: usize) -> usize {
        layer_at(self.nodes[node].y)
    }
}

/// 掘り出し物の箱。画面の左上に置き、触れると開く。
pub const CRATE: (f32, f32, f32, f32) = (3.0, 3.0, 19.0, 17.0);

fn on_crate(x: f32, y: f32) -> bool {
    x < CRATE.0 + CRATE.2 + 4.0 && y < CRATE.1 + CRATE.3 + 4.0
}

/// 道の上を `from` から `to` へ行く順路。後ろから取り出して歩く。
fn way(nodes: &[Node], from: usize, to: usize) -> Vec<usize> {
    let climb = |mut n: usize| {
        let mut out = vec![n];
        while n != 0 {
            n = nodes[n].parent;
            out.push(n);
        }
        out
    };
    let (up, mut down) = (climb(from), climb(to));
    let mut shared = 0;
    while shared < up.len().min(down.len()) && up[up.len() - 1 - shared] == down[down.len() - 1 - shared] {
        shared += 1;
    }
    down.truncate(down.len() - shared);
    // 分かれ道までは上り、そこから下る。
    down.extend(up[..=up.len() - shared].iter().rev());
    down.pop();
    down
}
