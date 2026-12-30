//! 深淵潜行 — 状態と規則。
//!
//! 潜る人は、決めた深さまで降りて、拾った物を持って上がる。それを留守の間も繰り返す。
//! 決めるのは「どこで引き返すか」と「3つの枠に何を持って行くか」。力尽きると、
//! 拾った物はその深さに沈み、次に通りかかるまで戻らない。

use super::deep::{Beast, Gear, GAP};
use crate::games::proto::{Rng, Touch};
use crate::sound;

pub const STEP: f64 = 1.0 / 60.0;
pub const SLOTS: usize = 3;

/// 降りる速さ (m/秒) と、上がる速さの倍率。
const SINK: f32 = 6.0;
const RISE: f32 = 3.2;
/// 船の上で支度する時間と、力尽きて引き上げられる時間 (秒)。
const READY: f32 = 1.6;
const RESCUE: f32 = 8.0;

/// 1か所に生き物がいる割合。残りは宝。帰り道は数が減る。
const BEASTS: f32 = 0.55;
const BEASTS_UP: f32 = 0.30;
const BITE: f32 = 4.0;
/// 1m 深いごとの、痛みと宝の値打ちの伸び。
const HARSH: f32 = 1.0115;
const RICH: f64 = 1.0235;
const TREASURE: f64 = 3.0;

/// 効く装備を持っている時の痛みと、段ごとの軽さ。
const GUARD: f32 = 0.5;
const TOUGHER: f32 = 1.15;
const BODY: f32 = 1.13;
/// 力尽きた時に、袋に残る割合。
const SPILL: f64 = 0.5;
pub const LEAST_TURN: f32 = 12.0;
pub const MAX_AWAY: f64 = 14.0 * 24.0 * 3_600.0;
const HAUL_FROM: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// 船の上。残りの秒数。
    Ready(f32),
    Down,
    Up,
    /// 力尽きた。残りの秒数。
    Lost(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buy {
    /// 持って行く装備の、左から何番目か。
    Slot(usize),
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meet {
    Beast(Beast),
    Treasure,
    Nothing,
}

/// 画面に残る出来事。
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub depth: f32,
    pub what: Meet,
    /// 装備が効いて、軽く済んだか。
    pub guarded: bool,
    pub age: f32,
}

#[derive(Clone, Debug)]
pub struct Haul {
    pub secs: f64,
    pub coins: f64,
    pub dives: u32,
    pub lost: u32,
    pub age: u32,
}

pub struct State {
    pub clock: u32,
    pub time: f64,
    pub coins: f64,
    /// 画面に出す金。毎フレーム文字を書き換えないよう、間を置いて追いつく。
    pub shown: f64,
    pub phase: Phase,
    pub depth: f32,
    pub hp: f32,
    pub bag: f64,
    /// 引き返す深さ。
    pub turn: f32,
    pub deepest: f32,
    pub found: [bool; 6],
    pub level: [u32; 6],
    pub body: u32,
    /// 次に潜る時の支度。古い順。
    pub plan: Vec<Gear>,
    /// 今持っている物。海の中では替えられない。
    pub worn: Vec<Gear>,
    /// 沈んだ袋 (深さ, 中身)。
    pub sunk: Option<(f32, f64)>,
    /// この潜りの並び。
    pub seed: u32,
    pub marks: Vec<Mark>,
    pub hurt: f32,
    pub cheer: f32,
    /// 今見つけた装備と、残りの秒数。
    pub news: Option<(Gear, f32)>,
    pub haul: Option<Haul>,
    /// 引き返す深さを1度でも動かしたか。
    pub steered: bool,
    grip: bool,
    pub dives: u32,
    pub lost: u32,
    pub rng: Rng,
    quiet: bool,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let first = rng.roll();
        Self {
            clock: 0,
            time: 0.0,
            coins: 0.0,
            shown: 0.0,
            phase: Phase::Ready(READY),
            depth: 0.0,
            hp: 100.0,
            bag: 0.0,
            turn: 26.0,
            deepest: 0.0,
            found: Gear::ALL.map(|g| g.lies_at() == 0.0),
            level: [0; 6],
            body: 0,
            plan: vec![Gear::Spear, Gear::Net],
            worn: vec![Gear::Spear, Gear::Net],
            sunk: None,
            seed: first,
            marks: vec![],
            hurt: 0.0,
            cheer: 0.0,
            news: None,
            haul: None,
            steered: false,
            grip: false,
            dives: 0,
            lost: 0,
            rng,
            quiet: false,
        }
    }

    // ── 値 ───────────────────────────────────────────────

    pub fn max_hp(&self) -> f32 {
        100.0 * BODY.powi(self.body as i32)
    }

    fn lv(&self, g: Gear) -> f32 {
        self.level[g as usize] as f32
    }

    fn speed(&self, kit: &[Gear]) -> f32 {
        SINK * if kit.contains(&Gear::Fin) { (1.35 + 0.05 * self.lv(Gear::Fin)).min(3.0) } else { 1.0 }
    }

    fn catch(&self, kit: &[Gear]) -> f64 {
        if kit.contains(&Gear::Net) { 1.5 + 0.12 * self.lv(Gear::Net) as f64 } else { 1.0 }
    }

    /// その深さの生き物から受ける、平均の痛み。
    fn bite(&self, kit: &[Gear], depth: f32) -> f32 {
        let guard = Beast::at(depth).counter();
        let eased = if kit.contains(&guard) { GUARD * TOUGHER.powf(-self.lv(guard)) } else { 1.0 };
        BITE * HARSH.powf(depth) * eased
    }

    pub fn worth(depth: f32) -> f64 {
        TREASURE * RICH.powf(depth as f64)
    }

    /// `turn` で引き返す潜りの、痛みの見込み (命に対する割合)。
    pub fn peril(&self, kit: &[Gear], turn: f32) -> f32 {
        self.perils(kit, turn).last().copied().unwrap_or(0.0)
    }

    /// 浅い方から `GAP` ごとに引き返した時の、痛みの見込み。
    pub fn perils(&self, kit: &[Gear], to: f32) -> Vec<f32> {
        let mut sum = 0.0;
        (1..=(to / GAP) as u32)
            .map(|i| {
                sum += self.bite(kit, i as f32 * GAP) * (BEASTS + BEASTS_UP) / self.max_hp();
                sum
            })
            .collect()
    }

    /// 無事に帰った時の、1秒あたりの稼ぎの見込み。
    pub fn income(&self, kit: &[Gear], turn: f32) -> f64 {
        let loot: f64 = (1..=(turn / GAP) as u32).map(|i| Self::worth(i as f32 * GAP)).sum::<f64>() * (1.0 - BEASTS) as f64 * self.catch(kit);
        loot / (READY + turn / self.speed(kit) * (1.0 + 1.0 / RISE)) as f64
    }

    pub fn cost(&self, what: Buy) -> Option<f64> {
        match what {
            Buy::Body => Some((24.0 * 1.55f64.powi(self.body as i32)).floor()),
            Buy::Slot(k) => self.plan.get(k).map(|&g| (16.0 * 1.50f64.powi(self.level[g as usize] as i32)).floor()),
        }
    }

    /// 目盛りの一番下の深さ。はじめから、まだ行けない所まで見せる。
    pub fn floor(&self) -> f32 {
        (self.deepest * 1.25 + 24.0).max(120.0)
    }

    /// `i` 番目の出会い。帰り道は、宝を拾い終えていて、生き物も減っている。
    pub fn meet(&self, i: u32, up: bool) -> Meet {
        let mut v = (self.seed ^ i.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
        v ^= v >> 13;
        v = v.wrapping_mul(0xC2B2_AE35);
        v ^= v >> 16;
        let (what, again) = ((v & 0xFFFF) as f32 / 65_536.0, (v >> 16) as f32 / 65_536.0);
        match what < BEASTS {
            true if !up || again < BEASTS_UP / BEASTS => Meet::Beast(Beast::at(i as f32 * GAP)),
            false if !up => Meet::Treasure,
            _ => Meet::Nothing,
        }
    }

    // ── 進める ───────────────────────────────────────────

    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        self.touch(touch);
        self.advance(STEP);
        let dt = STEP as f32;
        for m in &mut self.marks {
            m.age += dt;
        }
        self.marks.retain(|m| m.age < 1.6);
        self.hurt = (self.hurt - dt * 2.4).max(0.0);
        self.cheer = (self.cheer - dt).max(0.0);
        self.news = self.news.map(|(g, t)| (g, t - dt)).filter(|&(_, t)| t > 0.0);
        if self.clock.is_multiple_of(20) {
            self.shown = self.coins;
        }
        if let Some(h) = &mut self.haul {
            h.age += 1;
            if h.age > 420 || (touch.pressed && h.age > 40) {
                self.haul = None;
            }
        }
    }

    fn touch(&mut self, t: Touch) {
        if t.pressed && t.x >= Self::GRIP_X {
            self.grip = true;
            if !self.quiet {
                sound::play(sound::CLICK);
            }
        }
        if t.down && self.grip {
            // 1m ずつ動くと文字が忙しいので、2m 刻みで止まる。
            let to = (self.depth_at(t.y) / 2.0).round() * 2.0;
            self.steered |= (to - self.turn).abs() > 3.0;
            self.turn = to.clamp(LEAST_TURN, self.floor().max(LEAST_TURN));
        }
        if t.released {
            self.grip = false;
        }
    }

    pub fn holding(&self) -> bool {
        self.grip
    }

    /// 目盛りの上端と高さ (面の高さに対する割合)。
    pub const GAUGE: (f32, f32) = (0.05, 0.90);
    /// ここより右を押すと、引き返す深さを動かせる。
    pub const GRIP_X: f32 = 0.60;

    pub fn gauge_y(&self, depth: f32) -> f32 {
        Self::GAUGE.0 + Self::GAUGE.1 * (depth / self.floor()).clamp(0.0, 1.0)
    }

    fn depth_at(&self, y: f32) -> f32 {
        ((y - Self::GAUGE.0) / Self::GAUGE.1).clamp(0.0, 1.0) * self.floor()
    }

    /// `secs` 秒ぶん進める。出来事から出来事へ飛ぶので、眺めていても留守でも同じ結果になる。
    fn advance(&mut self, mut secs: f64) {
        self.time += secs;
        while secs > 0.0 {
            match self.phase {
                Phase::Ready(t) | Phase::Lost(t) if t as f64 > secs => {
                    let left = t - secs as f32;
                    self.phase = if matches!(self.phase, Phase::Ready(_)) { Phase::Ready(left) } else { Phase::Lost(left) };
                    return;
                }
                Phase::Ready(t) => {
                    secs -= t as f64;
                    self.set_out();
                }
                Phase::Lost(t) => {
                    secs -= t as f64;
                    self.surface();
                }
                Phase::Down if self.depth >= self.turn => self.phase = Phase::Up,
                Phase::Down => {
                    let next = ((self.depth / GAP + 1e-3).floor() + 1.0) * GAP;
                    let to = next.min(self.turn);
                    let v = self.speed(&self.worn);
                    let need = ((to - self.depth) / v) as f64;
                    if need > secs {
                        self.depth += v * secs as f32;
                        return;
                    }
                    secs -= need;
                    self.depth = to;
                    self.deepest = self.deepest.max(to);
                    if to == next {
                        self.pass((next / GAP).round() as u32, false);
                    }
                }
                Phase::Up if self.depth <= 0.0 => self.surface(),
                Phase::Up => {
                    let next = ((self.depth / GAP - 1e-3).ceil() - 1.0).max(0.0) * GAP;
                    let v = self.speed(&self.worn) * RISE;
                    let need = ((self.depth - next) / v) as f64;
                    if need > secs {
                        self.depth -= v * secs as f32;
                        return;
                    }
                    secs -= need;
                    self.depth = next;
                    if next > 0.0 {
                        self.pass((next / GAP).round() as u32, true);
                    }
                }
            }
        }
    }

    fn set_out(&mut self) {
        self.worn = self.plan.clone();
        self.hp = self.max_hp();
        self.depth = 0.0;
        self.seed = self.rng.roll();
        self.phase = Phase::Down;
        self.dives += 1;
    }

    /// 船へ戻る。袋の中身が金になる。
    fn surface(&mut self) {
        if self.bag > 0.0 && !self.quiet {
            self.cheer = 1.0;
            sound::play(sound::PURCHASE);
        }
        self.coins += self.bag;
        self.bag = 0.0;
        self.depth = 0.0;
        self.phase = Phase::Ready(READY);
    }

    fn pass(&mut self, i: u32, up: bool) {
        let depth = i as f32 * GAP;
        if let Some((at, coins)) = self.sunk.filter(|s| (s.0 - depth).abs() < GAP * 0.6) {
            self.bag += coins;
            self.sunk = None;
            self.mark(at, Meet::Treasure, true);
            self.ring(sound::FLOOR_CLEAR);
        }
        for g in Gear::ALL {
            if !self.found[g as usize] && (g.lies_at() - depth).abs() < GAP * 0.6 {
                self.found[g as usize] = true;
                if self.plan.len() < SLOTS {
                    self.plan.push(g);
                }
                if !self.quiet {
                    self.news = Some((g, 3.2));
                }
                self.ring(sound::VICTORY);
            }
        }
        match self.meet(i, up) {
            Meet::Nothing => {}
            Meet::Treasure => {
                self.bag += Self::worth(depth) * self.catch(&self.worn);
                self.mark(depth, Meet::Treasure, false);
                self.ring(sound::EMBER);
            }
            Meet::Beast(b) => {
                let guarded = self.worn.contains(&b.counter());
                self.hp -= self.bite(&self.worn, depth) * self.rng.range(0.6, 1.4);
                self.mark(depth, Meet::Beast(b), guarded);
                self.ring(if guarded { sound::DRILL } else { sound::DAMAGE });
                if !guarded {
                    self.hurt = 1.0;
                }
                if self.hp <= 0.0 {
                    self.hp = 0.0;
                    self.lost += 1;
                    // 袋は破れて、半分こぼれる。前に沈めた袋は、流されて無くなる。
                    if self.bag > 0.0 {
                        self.sunk = Some((depth, self.bag * SPILL));
                    }
                    self.bag = 0.0;
                    self.phase = Phase::Lost(RESCUE);
                }
            }
        }
    }

    /// 力尽きてから引き上げられるまでの、今の高さ (m)。
    pub fn seen_depth(&self) -> f32 {
        match self.phase {
            Phase::Lost(t) => self.depth * (t / (RESCUE * 0.7)).min(1.0),
            _ => self.depth,
        }
    }

    fn mark(&mut self, depth: f32, what: Meet, guarded: bool) {
        if !self.quiet {
            self.marks.push(Mark { depth, what, guarded, age: 0.0 });
        }
    }

    fn ring(&self, name: &str) {
        if !self.quiet {
            sound::play(name);
        }
    }

    pub fn away(&mut self, secs: f64) {
        let secs = secs.clamp(0.0, MAX_AWAY);
        let (coins, dives, lost) = (self.coins, self.dives, self.lost);
        self.quiet = true;
        self.advance(secs);
        self.quiet = false;
        self.marks.clear();
        self.shown = self.coins;
        if secs >= HAUL_FROM {
            self.haul = Some(Haul { secs, coins: self.coins - coins, dives: self.dives - dives, lost: self.lost - lost, age: 0 });
        }
    }

    // ── 決める ────────────────────────────────────────────

    /// 支度に加える。枠が埋まっていれば、一番前に入れた物と入れ替わる。
    pub fn pack(&mut self, g: Gear) -> bool {
        if !self.found[g as usize] || self.plan.contains(&g) {
            return false;
        }
        if self.plan.len() >= SLOTS {
            self.plan.remove(0);
        }
        self.plan.push(g);
        true
    }

    pub fn buy(&mut self, what: Buy) -> bool {
        let Some(cost) = self.cost(what).filter(|&c| c <= self.coins) else { return false };
        self.coins -= cost;
        self.shown = self.coins;
        match what {
            Buy::Body => {
                let before = self.max_hp();
                self.body += 1;
                self.hp += self.max_hp() - before;
            }
            Buy::Slot(k) => self.level[self.plan[k] as usize] += 1,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut State, secs: u32) {
        (0..secs * 60).for_each(|_| s.step(Touch::default()));
    }

    #[test]
    fn leaving_does_what_watching_would_have() {
        let (mut seen, mut gone) = (State::new(5), State::new(5));
        for s in [&mut seen, &mut gone] {
            (s.turn, s.body) = (40.0, 4);
        }
        run(&mut seen, 3_600);
        gone.away(3_600.0);
        assert!((seen.coins / gone.coins - 1.0).abs() < 0.08, "眺めた{:.0} / 留守{:.0}", seen.coins, gone.coins);
        assert!(seen.dives.abs_diff(gone.dives) <= 1);
    }

    #[test]
    fn a_lost_bag_waits_at_its_depth_until_someone_passes() {
        let mut s = State::new(3);
        (s.turn, s.bag, s.phase, s.depth, s.hp) = (60.0, 40.0, Phase::Down, 21.0, 0.01);
        while s.sunk.is_none() {
            s.step(Touch::default());
        }
        let (at, coins) = s.sunk.unwrap();
        assert!(coins >= 20.0 && s.bag == 0.0 && matches!(s.phase, Phase::Lost(_)));
        s.turn = at + 4.0;
        s.body = 12;
        run(&mut s, 40);
        assert!(s.sunk.is_none() && s.coins >= coins, "{} / {coins}", s.coins);
    }

    #[test]
    fn pulling_the_mark_above_the_diver_turns_them_back_at_once() {
        let mut s = State::new(3);
        s.turn = 60.0;
        run(&mut s, 6);
        assert!(s.depth > 20.0);
        s.turn = 14.0;
        run(&mut s, 1);
        assert_eq!(s.phase, Phase::Up);
    }

    #[test]
    fn gear_changes_only_aboard_and_the_oldest_makes_room() {
        let mut s = State::new(3);
        s.found = [true; 6];
        s.pack(Gear::Fin);
        run(&mut s, 3);
        assert_eq!(s.worn, [Gear::Spear, Gear::Net, Gear::Fin]);
        assert!(s.pack(Gear::Lamp) && !s.pack(Gear::Lamp));
        assert_eq!(s.plan, [Gear::Net, Gear::Fin, Gear::Lamp]);
        assert_eq!(s.worn, [Gear::Spear, Gear::Net, Gear::Fin]);
    }
}
