//! 星獣 — ルール。星の獣を呼び、5つの座に並べて、夜の影を越える。
//!
//! 勝敗は並べ方で決まる。隣り合う同じ色は線で結ばれて強くなり、前の列は敵の
//! 攻撃を引き受ける。影の色は夜ごとに、月の色は日ごとに変わるので、いつも同じ
//! 5体が最善にはならない。星 (✦) は1種類だけ。新しく呼ぶか、今いる獣を育てるか
//! を選ばせる。

use std::cell::Cell;

use super::beast::{Beast, Hue, Role, BEASTS, COUNT};
use crate::games::proto::away::HOUR;
use crate::games::proto::{Rng, Touch};
use crate::sound;

pub const SLOTS: usize = 5;
/// 座どうしのつながり。前の列が 0・1・2、後ろの列が 3・4。
pub const EDGES: [(usize, usize); 7] = [(0, 1), (1, 2), (0, 3), (1, 3), (1, 4), (2, 4), (3, 4)];
pub const LAST_NIGHT: u32 = 30;
pub const CALL_COST: f64 = 40.0;
/// 一度に呼ぶ数。
pub const FLOCK: usize = 5;
/// 初日と、日が変わるたびに降ってくる星の数。
const DAILY_CALLS: u32 = 10;
/// 留守の星が貯まる長さ。
pub const HEAP_SECS: f64 = 8.0 * HOUR;
const LINK: f32 = 0.30;
const MOON: f32 = 1.5;
const EDGE_WIN: f32 = 1.8;
const EDGE_LOSE: f32 = 0.6;
const LEVEL_GAIN: f32 = 1.07;
const TRAIN_COST: f64 = 24.0;
const TRAIN_GROWTH: f64 = 1.20;
const FOE_START: f32 = 110.0;
const FOE_GROWTH: f32 = 1.125;
const FOE_WALL: f32 = 1.4;
const RANK_MAX: u32 = 5;
const BEATS_MAX: u32 = 60 * 45;
/// 光が1体ぶん降りて開くまで。
pub const CALL_STEPS: u32 = 16;

#[derive(Clone, Copy, Debug)]
struct Stats {
    hp: f32,
    atk: f32,
    heal: f32,
}

impl Stats {
    fn of(b: &Beast, grown: f32) -> Self {
        let k = [1.0, 1.55, 2.4][b.rarity as usize - 1] * grown;
        let (hp, atk, heal) = match b.role {
            Role::Fang => (44.0, 11.0, 0.0),
            Role::Shield => (120.0, 4.5, 0.0),
            Role::Heal => (52.0, 3.5, 9.0),
        };
        Self { hp: hp * k, atk: atk * k, heal: heal * k }
    }
}

pub struct Fighter {
    pub beast: usize,
    pub foe: bool,
    pub at: usize,
    pub hp: f32,
    pub max: f32,
    atk: f32,
    heal: f32,
    wait: u32,
    /// 前へ踏み込む動き (1→0)。
    pub lunge: f32,
    /// 打たれて光る残り (1→0)。
    pub hurt: f32,
}

/// 飛んでいく光。当たった時に効き目が出る。
pub struct Shot {
    pub from: usize,
    pub to: usize,
    pub t: f32,
    amount: f32,
}

impl Shot {
    pub fn heals(&self) -> bool {
        self.amount < 0.0
    }
}

pub struct Battle {
    pub fighters: Vec<Fighter>,
    pub shots: Vec<Shot>,
    pub beats: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Called {
    pub beast: usize,
    pub new: bool,
}

pub enum Phase {
    Home,
    Calling { got: Vec<Called>, age: u32 },
    Battle(Battle),
    Result { won: bool, age: u32, reward: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Slot(usize),
    Bench(usize),
}

/// 指でつまんでいる獣。
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub beast: usize,
    from: Place,
    pub x: f32,
    pub y: f32,
    start: (f32, f32),
    pub moved: bool,
}

pub struct State {
    /// 獣ごとに重ねた数。0 はまだ会っていない。
    pub ranks: [u32; COUNT],
    /// 全員に共通の段。
    pub level: u32,
    pub slots: [Option<usize>; SLOTS],
    pub night: u32,
    pub stars: f64,
    pub free_calls: u32,
    pub day: u32,
    pub chosen: Option<usize>,
    pub phase: Phase,
    pub held: Option<Held>,
    pub harvest: Option<(f64, f64)>,
    /// 日が変わって星が降ってきた知らせ (残りステップ)。
    pub dawn: u32,
    pub cleared: bool,
    pub clock: u32,
    pub view: Cell<(f32, f32)>,
    rng: Rng,
}

/// 画面の中での置き場所。
pub fn slot_at((w, h): (f32, f32), i: usize) -> (f32, f32) {
    let mid = w / 2.0;
    match i {
        0..=2 => (mid + (i as f32 - 1.0) * 33.0, h * 0.50),
        _ => (mid + (i as f32 - 3.5) * 33.0, h * 0.70),
    }
}

pub fn bench_at((w, h): (f32, f32), i: usize, n: usize) -> (f32, f32) {
    let gap = (w / n.max(1) as f32).min(16.0);
    (w / 2.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * gap, h * 0.915)
}

pub fn foe_at((w, h): (f32, f32), i: usize, n: usize) -> (f32, f32) {
    (w / 2.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 33.0, h * 0.20 + if n == 3 && i == 1 { -4.0 } else { 0.0 })
}

impl State {
    pub fn new(seed: u32) -> Self {
        Self {
            ranks: [0; COUNT],
            level: 1,
            slots: [None; SLOTS],
            night: 1,
            stars: 0.0,
            free_calls: DAILY_CALLS,
            day: 0,
            chosen: None,
            phase: Phase::Home,
            held: None,
            harvest: None,
            dawn: 0,
            cleared: false,
            clock: 0,
            view: Cell::new((99.0, 132.0)),
            rng: Rng::new(seed),
        }
    }

    // ── 強さ ──────────────────────────────────────────────

    /// 今夜の影の色。同じ色が続かないように回す。
    pub fn foe_hue(&self) -> Hue {
        Hue::ALL[[2, 1, 0, 1, 2, 0][(self.night as usize - 1) % 6]]
    }

    pub fn moon(&self) -> Hue {
        Hue::ALL[(self.day % 3) as usize]
    }

    fn grown(&self, beast: usize) -> f32 {
        LEVEL_GAIN.powi(self.level as i32 - 1) * (1.0 + 0.22 * self.ranks[beast].saturating_sub(1) as f32)
    }

    /// 同じ色どうしで結ばれている線。
    pub fn links(&self, slots: &[Option<usize>; SLOTS]) -> Vec<(usize, usize)> {
        EDGES
            .into_iter()
            .filter(|&(a, b)| matches!((slots[a], slots[b]), (Some(x), Some(y)) if BEASTS[x].hue == BEASTS[y].hue))
            .collect()
    }

    fn stats_in(&self, slots: &[Option<usize>; SLOTS], i: usize) -> Option<Stats> {
        let beast = slots[i]?;
        let b = &BEASTS[beast];
        let links = self.links(slots).iter().filter(|&&(x, y)| x == i || y == i).count();
        let mut s = Stats::of(b, self.grown(beast) * (1.0 + LINK * links as f32));
        if b.hue == self.moon() {
            s.atk *= MOON;
            s.heal *= MOON;
        }
        Some(s)
    }

    fn against(hue: Hue, foe: Hue) -> f32 {
        if hue.beats(foe) {
            EDGE_WIN
        } else if foe.beats(hue) {
            EDGE_LOSE
        } else {
            1.0
        }
    }

    /// 今夜の影を相手にした時の強さ。並べ替えるとその場で変わる。
    pub fn power(&self, slots: &[Option<usize>; SLOTS]) -> f32 {
        let foe = self.foe_hue();
        let (mut hit, mut body) = (0.0, 0.0);
        for i in 0..SLOTS {
            let Some(s) = self.stats_in(slots, i) else { continue };
            let hue = BEASTS[slots[i].unwrap()].hue;
            hit += s.atk * Self::against(hue, foe) + s.heal * 0.8;
            // 後ろの列は狙われにくいぶん、体力は壁の役に立たない。
            body += s.hp * if i < 3 { 1.0 } else { 0.45 } / Self::against(foe, hue);
        }
        (hit * body).sqrt()
    }

    pub fn my_power(&self) -> u32 {
        self.power(&self.slots) as u32
    }

    pub fn boss_night(&self) -> bool {
        self.night.is_multiple_of(5)
    }

    /// 今夜の影の強さ。5夜ごとに、並べ替えないと越えにくい段差を置く。
    pub fn foe_power(&self) -> u32 {
        let wall = if self.boss_night() { FOE_WALL } else { 1.0 };
        (FOE_START * FOE_GROWTH.powi(self.night as i32 - 1) * wall) as u32
    }

    /// 今夜の影の顔ぶれ。
    pub fn foe_kinds(&self) -> Vec<usize> {
        let hue = self.foe_hue();
        let find = |role: Role| BEASTS.iter().position(|b| b.hue == hue && b.role == role && b.rarity < 3).unwrap_or(0);
        let (fang, shield, heal) = (find(Role::Fang), find(Role::Shield), find(Role::Heal));
        match self.night % 5 {
            0 => vec![BEASTS.iter().position(|b| b.hue == hue && b.rarity == 3).unwrap_or(0)],
            1 => vec![fang],
            2 => vec![fang, shield],
            3 => vec![fang, shield, fang],
            _ => vec![shield, fang, heal],
        }
    }

    /// 顔ぶれが何体でも、合わせた強さが `foe_power` になるよう割り振る。
    fn foe_stats(&self) -> Vec<(usize, Stats)> {
        // 少ない数で5体を相手にするので、体力を厚くする。
        let thick = |b: usize| {
            let s = Stats::of(&BEASTS[b], 1.0);
            Stats { hp: s.hp * 3.6, atk: s.atk * 1.9, heal: s.heal * 0.8 }
        };
        let foes: Vec<(usize, Stats)> = self.foe_kinds().into_iter().map(|b| (b, thick(b))).collect();
        let hit: f32 = foes.iter().map(|(_, s)| s.atk + s.heal * 0.8).sum();
        let body: f32 = foes.iter().map(|(_, s)| s.hp).sum();
        let k = self.foe_power() as f32 / (hit * body).sqrt();
        foes.into_iter().map(|(b, s)| (b, Stats { hp: s.hp * k, atk: s.atk * k, heal: s.heal * k })).collect()
    }

    // ── 星の使い道 ────────────────────────────────────────

    /// 何もしなくても降ってくる星 (毎秒)。越えた夜の数で増える。
    pub fn rate(&self) -> f64 {
        (0.3 + 0.10 * (self.night - 1) as f64) / 60.0
    }

    /// 育てると全員が一緒に強くなる。1体ずつ育てる作りにすると、手塩にかけた
    /// 5体から入れ替えられなくなり、並べる楽しみが消える。
    pub fn train_cost(&self) -> f64 {
        (TRAIN_COST * TRAIN_GROWTH.powi(self.level as i32 - 1)).ceil()
    }

    pub fn train(&mut self) -> bool {
        let cost = self.train_cost();
        if cost > self.stars || self.collection() == 0 {
            return false;
        }
        self.stars -= cost;
        self.level += 1;
        true
    }

    pub fn collection(&self) -> usize {
        self.ranks.iter().filter(|&&r| r > 0).count()
    }

    pub fn can_call(&self) -> bool {
        matches!(self.phase, Phase::Home) && (self.free_calls > 0 || self.stars >= CALL_COST * FLOCK as f64)
    }

    /// まとめて呼ぶ。5体のうち1体は必ず★2以上にする。
    pub fn call(&mut self) -> bool {
        if !self.can_call() {
            return false;
        }
        if self.free_calls > 0 {
            self.free_calls = self.free_calls.saturating_sub(FLOCK as u32);
        } else {
            self.stars -= CALL_COST * FLOCK as f64;
        }
        let mut got: Vec<Called> = Vec::new();
        for i in 0..FLOCK {
            let sure = i == FLOCK - 1 && got.iter().all(|c| BEASTS[c.beast].rarity == 1);
            let roll = self.rng.unit();
            let rarity = if roll < 0.05 { 3 } else if roll < 0.27 || sure { 2 } else { 1 };
            let mut pool: Vec<usize> = (0..COUNT).filter(|&b| BEASTS[b].rarity == rarity).collect();
            // 控えが数体いないと並べ替えようがない。そこまでは新顔を優先する。
            if self.collection() < SLOTS + 3 && pool.iter().any(|&b| self.ranks[b] == 0) {
                pool.retain(|&b| self.ranks[b] == 0);
            }
            let beast = pool[self.rng.below(pool.len())];
            got.push(Called { beast, new: self.receive(beast) });
        }
        self.phase = Phase::Calling { got, age: 0 };
        sound::play(sound::GACHA);
        true
    }

    /// 獣を迎える。初めてなら空いた座に着く。
    fn receive(&mut self, beast: usize) -> bool {
        match self.ranks[beast] {
            RANK_MAX => self.stars += CALL_COST * 0.5,
            1.. => self.ranks[beast] += 1,
            0 => {
                self.ranks[beast] = 1;
                let order = if BEASTS[beast].role == Role::Shield { [1, 0, 2, 3, 4] } else if BEASTS[beast].role == Role::Heal { [3, 4, 0, 2, 1] } else { [0, 2, 3, 4, 1] };
                if let Some(i) = order.into_iter().find(|&i| self.slots[i].is_none()) {
                    self.slots[i] = Some(beast);
                }
                if self.chosen.is_none() {
                    self.chosen = Some(beast);
                }
                return true;
            }
        }
        false
    }

    pub fn bench(&self) -> Vec<usize> {
        (0..COUNT).filter(|b| self.ranks[*b] > 0 && !self.slots.contains(&Some(*b))).collect()
    }

    // ── 時間 ──────────────────────────────────────────────

    pub fn leave(&mut self, secs: f64) {
        if self.collection() == 0 {
            return;
        }
        let gained = self.rate() * secs.min(HEAP_SECS);
        let (t, sum) = self.harvest.unwrap_or_default();
        self.harvest = Some((t + secs, sum + gained));
        self.held = None;
        if !matches!(self.phase, Phase::Battle(_)) {
            self.phase = Phase::Home;
        }
    }

    pub fn collect(&mut self) -> bool {
        let Some((_, stars)) = self.harvest.take() else { return false };
        self.stars += stars;
        sound::play(sound::LEVEL_UP);
        true
    }

    /// 日付を合わせる。変わっていれば星が降る。溜め込みはできない。
    pub fn greet(&mut self, day: u32) {
        if self.day != day {
            if self.day != 0 {
                self.free_calls = DAILY_CALLS;
                self.dawn = 240;
            }
            self.day = day;
        }
    }

    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        self.dawn = self.dawn.saturating_sub(1);
        if self.harvest.is_none() && self.collection() > 0 {
            self.stars += self.rate() / 60.0;
        }
        match &mut self.phase {
            Phase::Home => self.handle(touch),
            Phase::Calling { got, age } => {
                let opened = *age / CALL_STEPS;
                *age += 1;
                if touch.pressed && *age > 10 {
                    // 途中なら全部開き、開ききっていれば閉じる。
                    let all = CALL_STEPS * (got.len() as u32 + 1);
                    if *age < all {
                        *age = all;
                    } else {
                        self.phase = Phase::Home;
                    }
                } else if *age / CALL_STEPS != opened && opened < got.len() as u32 {
                    let rare = BEASTS[got[opened as usize].beast].rarity;
                    sound::play([sound::SELECT, sound::LEVEL_UP, sound::VICTORY][rare as usize - 1]);
                }
            }
            Phase::Battle(_) => self.fight(),
            Phase::Result { age, .. } => {
                *age += 1;
                if (touch.pressed && *age > 20) || *age > 200 {
                    self.night = self.night.min(LAST_NIGHT);
                    self.phase = Phase::Home;
                }
            }
        }
    }

    // ── 並べる ────────────────────────────────────────────

    fn spot(&self, x: f32, y: f32) -> Option<Place> {
        let view = self.view.get();
        if let Some(i) = (0..SLOTS).find(|&i| {
            let (sx, sy) = slot_at(view, i);
            (sx - x).abs() < 16.5 && (sy - y).abs() < 14.0
        }) {
            return Some(Place::Slot(i));
        }
        let n = self.bench().len();
        (0..n)
            .map(|i| (i, (bench_at(view, i, n).0 - x).abs()))
            .filter(|&(_, d)| d < 9.0 && y > view.1 * 0.82)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| Place::Bench(i))
    }

    fn handle(&mut self, touch: Touch) {
        let (w, h) = self.view.get();
        let (x, y) = (touch.x * w, touch.y * h);
        if touch.pressed && self.collection() == 0 {
            // 最初の空は、どこに触れても星が降る。
            self.call();
            return;
        }
        if touch.pressed {
            self.held = self.spot(x, y).and_then(|from| {
                let beast = match from {
                    Place::Slot(i) => self.slots[i]?,
                    Place::Bench(i) => *self.bench().get(i)?,
                };
                Some(Held { beast, from, x, y, start: (x, y), moved: false })
            });
        }
        if let Some(h) = &mut self.held {
            if touch.down {
                (h.x, h.y) = (x, y);
                h.moved |= (x - h.start.0).hypot(y - h.start.1) > 5.0;
            }
        }
        if touch.released {
            let Some(held) = self.held.take() else { return };
            self.chosen = Some(held.beast);
            sound::play(sound::CLICK);
            if held.moved {
                let target = self.spot(held.x, held.y);
                self.put(held.beast, held.from, target);
            }
        }
    }

    /// つまんだ獣を置く。座に先客がいれば入れ替える。
    pub fn put(&mut self, beast: usize, from: Place, to: Option<Place>) {
        match (from, to) {
            (Place::Slot(a), Some(Place::Slot(b))) => self.slots.swap(a, b),
            (Place::Bench(_), Some(Place::Slot(b))) => self.slots[b] = Some(beast),
            (Place::Slot(a), Some(Place::Bench(i))) => self.slots[a] = self.bench().get(i).copied(),
            // 控えの空いた所へ下ろすと外れる。それ以外で離せば元の座へ戻る。
            _ => {}
        }
    }

    // ── 戦い ──────────────────────────────────────────────

    pub fn challenge(&mut self) -> bool {
        if !matches!(self.phase, Phase::Home) || self.slots.iter().all(Option::is_none) || self.harvest.is_some() {
            return false;
        }
        let mut fighters = Vec::new();
        for i in 0..SLOTS {
            if let Some(s) = self.stats_in(&self.slots, i) {
                fighters.push(Fighter::new(self.slots[i].unwrap_or(0), false, i, s));
            }
        }
        for (i, (beast, stats)) in self.foe_stats().into_iter().enumerate() {
            fighters.push(Fighter::new(beast, true, i, stats));
        }
        self.held = None;
        self.phase = Phase::Battle(Battle { fighters, shots: Vec::new(), beats: 0 });
        true
    }

    fn fight(&mut self) {
        let Phase::Battle(b) = &mut self.phase else { return };
        let Some(won) = b.beat() else { return };
        let reward = if won { (14.0 + 5.0 * self.night as f64) * if self.boss_night() { 3.0 } else { 1.0 } } else { 0.0 };
        if won {
            self.stars += reward;
            self.cleared |= self.night == LAST_NIGHT;
            self.night += 1;
        }
        self.phase = Phase::Result { won, age: 0, reward };
        sound::play(if won { sound::VICTORY } else { sound::DEFEAT });
    }
}

impl Fighter {
    fn new(beast: usize, foe: bool, at: usize, s: Stats) -> Self {
        let wait = 40 + (at as u32 * 13 + if foe { 7 } else { 0 }) % 40;
        Self { beast, foe, at, hp: s.hp, max: s.hp, atk: s.atk, heal: s.heal, wait, lunge: 0.0, hurt: 0.0 }
    }

    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }
}

impl Battle {
    /// 1/60 秒進める。決着したら勝ったかどうかを返す。
    fn beat(&mut self) -> Option<bool> {
        self.beats += 1;
        for i in 0..self.fighters.len() {
            let f = &mut self.fighters[i];
            f.lunge = (f.lunge - 0.07).max(0.0);
            f.hurt = (f.hurt - 0.08).max(0.0);
            if !f.alive() {
                continue;
            }
            f.wait -= 1;
            if f.wait > 0 {
                continue;
            }
            f.wait = 54;
            f.lunge = 1.0;
            self.act(i);
        }
        let mut landed = Vec::new();
        self.shots.retain_mut(|s| {
            s.t += 0.075;
            if s.t >= 1.0 {
                landed.push((s.to, s.amount));
            }
            s.t < 1.0
        });
        for (to, amount) in landed {
            let f = &mut self.fighters[to];
            if !f.alive() {
                continue;
            }
            f.hp = (f.hp - amount).min(f.max);
            if amount > 0.0 {
                f.hurt = 1.0;
                sound::play(if f.alive() { sound::KILL } else { sound::DAMAGE });
            }
        }
        let standing = |foe: bool| self.fighters.iter().any(|f| f.foe == foe && f.alive());
        if !standing(true) {
            return Some(true);
        }
        (!standing(false) || self.beats > BEATS_MAX).then_some(false)
    }

    fn act(&mut self, i: usize) {
        let me = &self.fighters[i];
        let (foe, atk, heal, hue, at) = (me.foe, me.atk, me.heal, BEASTS[me.beast].hue, me.at);
        if heal > 0.0 {
            let worst = (0..self.fighters.len())
                .filter(|&j| self.fighters[j].foe == foe && self.fighters[j].alive())
                .min_by(|&a, &b| {
                    let ratio = |k: usize| self.fighters[k].hp / self.fighters[k].max;
                    ratio(a).total_cmp(&ratio(b))
                });
            if let Some(to) = worst.filter(|&j| self.fighters[j].hp < self.fighters[j].max) {
                self.shots.push(Shot { from: i, to, t: 0.0, amount: -heal });
            }
        }
        // 影は前の列から狙う。盾がいれば盾が引き受ける。
        let target = (0..self.fighters.len()).filter(|&j| self.fighters[j].foe != foe && self.fighters[j].alive()).min_by_key(|&j| {
            let t = &self.fighters[j];
            let row = if t.foe { 0 } else { t.at / 3 };
            let guard = if BEASTS[t.beast].role == Role::Shield { 0 } else { 1 };
            (row, guard, (t.at as i32 % 3 - at as i32 % 3).abs())
        });
        if let Some(to) = target {
            let amount = atk * State::against(hue, BEASTS[self.fighters[to].beast].hue);
            self.shots.push(Shot { from: i, to, t: 0.0, amount });
        }
    }
}
