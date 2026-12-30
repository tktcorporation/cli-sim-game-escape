//! 千回目の勇者 — 遊びの規則。群れの中で1分あまりの一生を送り、倒れては強く生まれ直す。
//!
//! 位置は勇者のいる平面の座標。画面には勇者を中心に横100ぶんが映る。

use super::data::*;
use crate::games::proto::Rng;

/// 画面の外から湧く距離。
const RIM: f32 = 66.0;
const MOST: usize = 110;
/// 世界が1つ進むごとの、敵の体力・力・魂の伸び。
const TOUGHER: f64 = 3.9;
const FIERCER: f64 = 3.2;
const RICHER: f64 = 5.0;
const DEARER: f64 = 1.32;
const STRONGER: f64 = 1.16;
/// 札を選ばずにいる時、勇者が自分で選ぶまで。
pub const WAIT: f32 = 7.0;
const FADE: f32 = 2.8;
const ASCEND: f32 = 3.4;
const SPEED: f32 = 21.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Alive,
    /// 倒れて、次の一生を待つ。
    Dying(f32),
    /// 主を倒し、次の世界へ昇る。
    Rising(f32),
}

#[derive(Clone, Debug)]
pub struct Foe {
    pub id: u32,
    pub breed: Breed,
    pub x: f32,
    pub y: f32,
    pub hp: f64,
    pub max: f64,
    pub hurt: f32,
    pub cold: f32,
    pub venom: f32,
    /// 押し戻されている勢い。
    kick: (f32, f32),
}

impl Foe {
    pub fn size(&self) -> f32 {
        match self.breed {
            Breed::Boss => 11.0,
            Breed::Rock => 5.0,
            _ => 3.4,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// 札の番号 (火か矢)。
    pub kind: usize,
    pub x: f32,
    pub y: f32,
    pub go: (f32, f32),
    pub life: f32,
    pub big: bool,
    might: f64,
    seen: [u32; 6],
}

#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub left: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Fall {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub left: f32,
    might: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Whirl {
    pub x: f32,
    pub y: f32,
    pub go: (f32, f32),
    pub left: f32,
    pub r: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Gem {
    pub x: f32,
    pub y: f32,
    pub worth: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// なぎ払い (向き, 届く距離, 一周か)。
    Slash(f32, f32, bool),
    Nova(f32),
    Strike((f32, f32)),
    Blast((f32, f32), f32, usize),
    Hit((f32, f32), f64, bool),
    Slain((f32, f32), Breed),
    Hurt,
    Gem,
    LevelUp,
    Took(usize, u32),
    Awake(usize),
    Pair(usize),
    Herald,
    Lord,
    Died { souls: f64, best: bool },
    Learned(usize),
    Ascended(u32),
    Bought(usize),
}

/// 1つの一生の記録。
#[derive(Clone, Copy, Debug, Default)]
pub struct Epitaph {
    pub secs: f32,
    pub kills: u32,
    pub souls: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Haul {
    pub secs: f64,
    pub souls: f64,
    pub lives: u32,
}

#[derive(Clone, Debug)]
pub struct State {
    pub time: f64,
    // 生まれ変わっても残る物。
    pub souls: f64,
    pub lives: u32,
    /// 見ている前で送った一生の数。新しい札はこちらで開く。
    pub lessons: u32,
    pub world: u32,
    /// 力・命・早熟。
    pub perm: [u32; 3],
    /// 今の世界で一番長く生きた秒数と、1分あたりの魂。
    pub best: f32,
    pub harvest: f64,
    pub last: Epitaph,
    // 今の一生。
    pub phase: Phase,
    pub age: f32,
    pub kills: u32,
    pub pot: f64,
    pub x: f32,
    pub y: f32,
    pub face: f32,
    pub moving: bool,
    pub hp: f64,
    pub cards: [u32; CARDS],
    pub level: u32,
    pub xp: f32,
    pub pending: u32,
    pub offer: Vec<usize>,
    pub offer_age: f32,
    pub foes: Vec<Foe>,
    pub shots: Vec<Shot>,
    pub pools: Vec<Pool>,
    pub falls: Vec<Fall>,
    pub whirls: Vec<Whirl>,
    pub gems: Vec<Gem>,
    clocks: [f32; SKILLS],
    pub spin: f32,
    spawn: f32,
    heralds: u32,
    pub lord: bool,
    /// 主の番号。残っていた節目の大物と取り違えない。
    lord_id: u32,
    /// 指が引く向き。
    pub pull: Option<(f32, f32)>,
    pub haul: Option<Haul>,
    serial: u32,
    pub cues: Vec<Cue>,
    pub rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            time: 0.0,
            souls: 0.0,
            lives: 0,
            lessons: 0,
            world: 0,
            perm: [0; 3],
            best: 0.0,
            harvest: 0.0,
            last: Epitaph::default(),
            phase: Phase::Alive,
            age: 0.0,
            kills: 0,
            pot: 0.0,
            x: 0.0,
            y: 0.0,
            face: 0.0,
            moving: false,
            hp: 1.0,
            cards: [0; CARDS],
            level: 1,
            xp: 0.0,
            pending: 0,
            offer: vec![],
            offer_age: 0.0,
            foes: vec![],
            shots: vec![],
            pools: vec![],
            falls: vec![],
            whirls: vec![],
            gems: vec![],
            clocks: [0.4; SKILLS],
            spin: 0.0,
            spawn: 0.0,
            heralds: 0,
            lord: false,
            lord_id: 0,
            pull: None,
            haul: None,
            serial: 0,
            cues: vec![],
            rng: Rng::new(seed),
        };
        s.be_born();
        s
    }

    pub fn power(&self) -> f64 {
        STRONGER.powi(self.perm[0] as i32) * (1.0 + 0.30 * self.cards[10] as f64)
    }

    pub fn max_hp(&self) -> f64 {
        30.0 * STRONGER.powi(self.perm[1] as i32)
    }

    fn haste(&self) -> f32 {
        1.0 + 0.18 * self.cards[11] as f32
    }

    pub fn wide(&self) -> f32 {
        1.0 + 0.20 * self.cards[12] as f32
    }

    pub fn known(&self, c: usize) -> bool {
        self.lessons >= DECK[c].lives
    }

    pub fn awake(&self, c: usize) -> bool {
        c < SKILLS && self.cards[c] >= TOP
    }

    pub fn paired(&self, i: usize) -> bool {
        self.cards[PAIRS[i].0] > 0 && self.cards[PAIRS[i].1] > 0
    }

    pub fn need(&self) -> f32 {
        2.0 + self.level as f32 * 1.0 + (self.level as f32 * 0.34).powi(2)
    }

    /// 早熟のおかげで、生まれた時から選べる札の数。
    pub fn talent(&self) -> u32 {
        1 + self.perm[2]
    }

    pub fn price(&self, i: usize) -> f64 {
        let (base, grow) = [(10.0, DEARER), (10.0, DEARER), (60.0, 5.0)][i];
        (base * f64::powi(grow, self.perm[i] as i32)).ceil()
    }

    pub fn buy(&mut self, i: usize) -> bool {
        let price = self.price(i);
        if self.souls < price || (i == 2 && self.perm[2] >= 12) {
            return false;
        }
        let before = self.max_hp();
        self.souls -= price;
        self.perm[i] += 1;
        self.hp += self.max_hp() - before;
        if i == 2 {
            // 早熟は、今の一生にもすぐ効く。
            self.pending += 1;
        }
        self.cues.push(Cue::Bought(i));
        true
    }

    pub fn be_born(&mut self) {
        self.phase = Phase::Alive;
        (self.age, self.kills, self.pot) = (0.0, 0, 0.0);
        (self.x, self.y) = (0.0, 0.0);
        self.cards = [0; CARDS];
        self.cards[0] = 1;
        (self.level, self.xp, self.pending) = (1, 0.0, self.talent());
        self.offer.clear();
        self.foes.clear();
        self.shots.clear();
        self.pools.clear();
        self.falls.clear();
        self.whirls.clear();
        self.gems.clear();
        self.clocks = [0.4; SKILLS];
        (self.spawn, self.heralds, self.lord) = (0.0, 0, false);
        self.hp = self.max_hp();
    }

    // ── 札 ─────────────────────────────────────────────

    fn deal(&mut self) {
        let hands = (0..SKILLS).filter(|&c| self.cards[c] > 0).count();
        let mut pool: Vec<usize> = (0..CARDS)
            .filter(|&c| self.known(c) && self.cards[c] < TOP && (c >= SKILLS || self.cards[c] > 0 || hands < HANDS))
            .collect();
        self.offer.clear();
        while self.offer.len() < 3 && !pool.is_empty() {
            // 持っている技と、そろうと何か起きる技は、少し出やすい。
            let weight = |c: usize| {
                let mate = PAIRS.iter().any(|p| (p.0 == c && self.cards[p.1] > 0) || (p.1 == c && self.cards[p.0] > 0));
                1.0 + if self.cards[c] > 0 && c < SKILLS { 0.8 } else { 0.0 } + if mate && self.cards[c] == 0 { 0.7 } else { 0.0 }
            };
            let total: f32 = pool.iter().map(|&c| weight(c)).sum();
            let mut roll = self.rng.unit() * total;
            let i = pool.iter().position(|&c| {
                roll -= weight(c);
                roll <= 0.0
            });
            self.offer.push(pool.swap_remove(i.unwrap_or(0)));
        }
        self.offer_age = 0.0;
        if self.offer.is_empty() {
            self.pending = 0;
        }
    }

    pub fn choose(&mut self, i: usize) -> bool {
        let Some(&c) = self.offer.get(i) else { return false };
        let before: Vec<bool> = (0..PAIRS.len()).map(|p| self.paired(p)).collect();
        self.cards[c] += 1;
        self.cues.push(Cue::Took(c, self.cards[c]));
        if self.awake(c) {
            self.cues.push(Cue::Awake(c));
        }
        for (p, was) in before.into_iter().enumerate() {
            if !was && self.paired(p) {
                self.cues.push(Cue::Pair(p));
            }
        }
        self.pending = self.pending.saturating_sub(1);
        self.offer.clear();
        true
    }

    /// 勇者が自分で選ぶなら、伸ばしている技を先に取る。
    pub fn favorite(&self) -> usize {
        (0..self.offer.len()).max_by_key(|&i| if self.offer[i] < SKILLS { self.cards[self.offer[i]] + 1 } else { 1 }).unwrap_or(0)
    }

    // ── 群れ ────────────────────────────────────────────

    /// 一生の終わり。主が現れてしばらくすると敵が荒ぶり、どんな一生もそこで閉じる。
    fn dusk(&self) -> f64 {
        1.12f64.powf((self.age - LORD_AT - 20.0).max(0.0) as f64)
    }

    fn vigor(&self) -> f64 {
        TOUGHER.powi(self.world as i32) * (1.0 + (self.age as f64 / 10.5).powf(1.95)) * self.dusk().sqrt()
    }

    fn bring(&mut self, breed: Breed, angle: f32) {
        let k = match breed {
            Breed::Blob => 1.0,
            Breed::Bat => 0.6,
            Breed::Ghost => 1.5,
            Breed::Rock => 5.0,
            Breed::Boss => 34.0 + 30.0 * f64::from(self.heralds.min(2)),
        };
        let hp = 3.0 * self.vigor() * k;
        self.serial += 1;
        let (x, y) = (self.x + angle.cos() * RIM, self.y + angle.sin() * RIM * 1.1);
        self.foes.push(Foe { id: self.serial, breed, x, y, hp, max: hp, hurt: 0.0, cold: 0.0, venom: 0.0, kick: (0.0, 0.0) });
    }

    fn swarm(&mut self, dt: f32) {
        let turn = std::f32::consts::TAU;
        self.spawn += dt * (2.2 + self.age * 0.085) * if self.lord { 0.5 } else { 1.0 };
        while self.spawn >= 1.0 {
            self.spawn -= 1.0;
            if self.foes.len() >= MOST {
                continue;
            }
            let roll = self.rng.unit();
            let breed = match self.age {
                a if a > 40.0 && roll < 0.10 => Breed::Rock,
                a if a > 22.0 && roll < 0.32 => Breed::Ghost,
                a if a > 9.0 && roll < 0.58 => Breed::Bat,
                _ => Breed::Blob,
            };
            let a = self.rng.unit() * turn;
            self.bring(breed, a);
        }
        // 節目には、群れが輪になって囲む。
        if let Some(&at) = HERALD_AT.get(self.heralds as usize) {
            if self.age >= at {
                self.heralds += 1;
                let a = self.rng.unit() * turn;
                self.bring(Breed::Boss, a);
                (0..14).for_each(|i| self.bring(Breed::Blob, i as f32 / 14.0 * turn));
                self.cues.push(Cue::Herald);
            }
        } else if !self.lord && self.age >= LORD_AT {
            self.lord = true;
            self.heralds = 3;
            let a = self.rng.unit() * turn;
            self.bring(Breed::Boss, a);
            let boss = self.foes.last_mut().unwrap();
            boss.hp *= 1.5;
            boss.max = boss.hp;
            self.lord_id = boss.id;
            self.cues.push(Cue::Lord);
        }
    }

    pub fn boss(&self) -> Option<&Foe> {
        let big = |f: &&Foe| f.breed == Breed::Boss;
        self.foes.iter().find(|f| self.lord && f.id == self.lord_id).or_else(|| self.foes.iter().find(big))
    }

    // ── 1歩 ────────────────────────────────────────────

    pub fn step(&mut self, dt: f32) {
        self.time += dt as f64;
        match &mut self.phase {
            Phase::Dying(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.be_born();
                }
                return;
            }
            Phase::Rising(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.be_born();
                }
                return;
            }
            Phase::Alive => {}
        }
        self.age += dt;
        if self.pending > 0 {
            if self.offer.is_empty() {
                self.deal();
            }
            self.offer_age += dt;
            // 後がつかえている時は、早めに自分で選ぶ。
            if self.offer_age > if self.pending > 2 { WAIT * 0.6 } else { WAIT } {
                let i = self.favorite();
                self.choose(i);
            }
        }
        self.swarm(dt);
        self.walk(dt);
        self.cast(dt);
        self.fly(dt);
        self.linger(dt);
        self.crowd(dt);
        self.reap();
        if self.phase == Phase::Alive && self.hp <= 0.0 {
            self.die();
        }
    }

    /// 指が引いていない間は、群れの薄い方へ逃げながら、落ちた光を拾う。
    fn walk(&mut self, dt: f32) {
        let (mut dx, mut dy) = (0.0f32, 0.0f32);
        if let Some(p) = self.pull {
            (dx, dy) = p;
        } else {
            for f in &self.foes {
                let (ex, ey) = (self.x - f.x, self.y - f.y);
                let d = ex.hypot(ey).max(1.0);
                let near = 21.0 + f.size();
                if d < near {
                    let k = (near - d) / near * if f.breed == Breed::Boss { 3.0 } else { 1.0 };
                    (dx, dy) = (dx + ex / d * k, dy + ey / d * k);
                }
            }
            if let Some(g) = self.gems.iter().min_by(|a, b| (a.x - self.x).hypot(a.y - self.y).total_cmp(&(b.x - self.x).hypot(b.y - self.y))) {
                let (ex, ey) = (g.x - self.x, g.y - self.y);
                let d = ex.hypot(ey).max(1.0);
                (dx, dy) = (dx + ex / d * 0.55, dy + ey / d * 0.55);
            }
        }
        let d = dx.hypot(dy);
        self.moving = d > 0.12;
        if self.moving {
            let k = SPEED * dt / d.max(1.0);
            (self.x, self.y) = (self.x + dx * k, self.y + dy * k);
            if dx.abs() > 0.1 {
                self.face = dx.signum();
            }
        }
    }

    fn nearest(&self, x: f32, y: f32, within: f32) -> Option<usize> {
        let far = |f: &Foe| (f.x - x).hypot(f.y - y) - f.size();
        (0..self.foes.len()).filter(|&i| self.foes[i].hp > 0.0 && far(&self.foes[i]) < within).min_by(|&a, &b| far(&self.foes[a]).total_cmp(&far(&self.foes[b])))
    }

    fn hurt(&mut self, i: usize, might: f64, push: f32) {
        let (x, y) = (self.x, self.y);
        let crit = self.rng.unit() < 0.08;
        let f = &mut self.foes[i];
        if f.hp <= 0.0 {
            return;
        }
        let might = might * if crit { 2.5 } else { 1.0 };
        f.hp -= might;
        f.hurt = 1.0;
        if push > 0.0 && f.breed != Breed::Boss {
            let d = (f.x - x).hypot(f.y - y).max(1.0);
            f.kick = ((f.x - x) / d * push, (f.y - y) / d * push);
        }
        self.cues.push(Cue::Hit((f.x, f.y), might, crit));
    }

    fn blast(&mut self, x: f32, y: f32, r: f32, might: f64, push: f32) {
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if (f.x - x).hypot(f.y - y) < r + f.size() * 0.6 {
                self.hurt(i, might, push);
            }
        }
    }

    fn cast(&mut self, dt: f32) {
        const GAP: [f32; SKILLS] = [0.85, 1.05, 0.0, 0.95, 1.25, 2.4, 0.42, 2.0, 0.0, 3.0];
        let haste = self.haste();
        for (c, gap) in GAP.into_iter().enumerate() {
            if self.cards[c] == 0 || gap == 0.0 {
                continue;
            }
            self.clocks[c] -= dt * haste;
            if self.clocks[c] > 0.0 {
                continue;
            }
            let fired = self.fire(c, 0.0);
            self.clocks[c] = if fired { gap } else { 0.1 };
            // 影は、出した技をもう一度まねる。
            let shadow = self.cards[8];
            if fired && shadow > 0 && c != 6 {
                let times = if self.awake(8) { 2 } else { u32::from(self.rng.unit() < 0.2 * shadow as f32) };
                (0..times).for_each(|k| _ = self.fire(c, 0.8 + k as f32 * 1.6));
            }
        }
    }

    /// 技を1回出す。`twist` は、影がまねる時の向きのずれ。
    fn fire(&mut self, c: usize, twist: f32) -> bool {
        let level = self.cards[c];
        let l = level as f32;
        let awake = self.awake(c);
        let grow = (0.7 + 0.3 * level as f64) * if awake { 1.8 } else { 1.0 };
        let p = self.power() * grow;
        let wide = self.wide();
        let (x, y) = (self.x, self.y);
        let turn = std::f32::consts::TAU;
        match c {
            0 => {
                let r = (15.0 + l) * wide * if awake { 1.35 } else { 1.0 };
                let Some(i) = self.nearest(x, y, r) else { return false };
                let a = (self.foes[i].y - y).atan2(self.foes[i].x - x) + twist;
                for i in 0..self.foes.len() {
                    let (ex, ey) = (self.foes[i].x - x, self.foes[i].y - y);
                    let off = (ey.atan2(ex) - a + turn * 1.5).rem_euclid(turn) - turn / 2.0;
                    if ex.hypot(ey) < r + self.foes[i].size() && (awake || off.abs() < 1.25) {
                        self.hurt(i, 2.0 * p, 26.0);
                    }
                }
                self.cues.push(Cue::Slash(a, r, awake));
            }
            1 | 3 => {
                let n = if c == 1 { 1 + level / 2 } else { 3 + level } * if awake { 2 } else { 1 };
                let aim = self.nearest(x, y, 60.0).map(|i| (self.foes[i].y - y).atan2(self.foes[i].x - x));
                let Some(aim) = aim else { return false };
                for k in 0..n {
                    let a = aim + twist + if c == 1 { (k as f32 - (n - 1) as f32 / 2.0) * 0.32 } else { k as f32 / n as f32 * turn };
                    let v = if c == 1 { 52.0 } else { 88.0 };
                    self.shots.push(Shot { kind: c, x, y, go: (a.cos() * v, a.sin() * v), life: if c == 1 { 1.1 } else { 0.75 }, big: awake, might: if c == 1 { 2.1 } else { 1.3 } * p, seen: [0; 6] });
                }
                // 流星群: 矢を放つたび、星が1つ落ちる。
                if c == 3 && self.paired(4) {
                    self.drop_star(2.4 * self.power());
                }
            }
            4 => {
                let near: Vec<usize> = (0..self.foes.len()).filter(|&i| (self.foes[i].x - x).abs() < 48.0 && (self.foes[i].y - y).abs() < 56.0).collect();
                if near.is_empty() {
                    return false;
                }
                let shock = self.paired(0);
                for _ in 0..(1 + level) * if awake { 2 } else { 1 } {
                    let i = near[self.rng.below(near.len())];
                    let k = if shock && self.foes[i].cold > 0.0 { 3.0 } else { 1.0 };
                    let at = (self.foes[i].x, self.foes[i].y);
                    self.cues.push(Cue::Strike(at));
                    self.hurt(i, 3.0 * p * k, 0.0);
                    if awake {
                        self.blast(at.0, at.1, 7.0 * wide, 1.2 * p, 0.0);
                    }
                }
            }
            5 => {
                let r = (19.0 + 2.0 * l) * wide * if awake { 1.5 } else { 1.0 };
                if self.nearest(x, y, r).is_none() {
                    return false;
                }
                self.cues.push(Cue::Nova(r));
                for i in 0..self.foes.len() {
                    if (self.foes[i].x - x).hypot(self.foes[i].y - y) < r {
                        self.foes[i].cold = if awake { 4.0 } else { 2.2 };
                        self.hurt(i, 1.5 * p, 14.0);
                    }
                }
            }
            6 => {
                let n = if awake { 3 } else { 1 };
                for k in 0..n {
                    let (ox, oy) = if k == 0 { (0.0, 0.0) } else { (self.rng.range(-22.0, 22.0), self.rng.range(-22.0, 22.0)) };
                    self.pools.push(Pool { x: x + ox, y: y + oy, r: (5.5 + l * 0.7) * wide, left: 3.2 });
                }
            }
            7 => {
                if self.foes.is_empty() {
                    return false;
                }
                (0..(1 + level / 2) * if awake { 3 } else { 1 }).for_each(|_| self.drop_star(5.0 * p));
            }
            _ => {
                let a = self.nearest(x, y, 60.0).map_or(0.0, |i| (self.foes[i].y - y).atan2(self.foes[i].x - x)) + twist;
                let n = if awake { 3 } else { 1 };
                for k in 0..n {
                    let a = a + k as f32 * 2.1;
                    self.whirls.push(Whirl { x, y, go: (a.cos() * 17.0, a.sin() * 17.0), left: 3.4, r: (8.0 + l) * wide });
                }
            }
        }
        true
    }

    fn drop_star(&mut self, might: f64) {
        let near: Vec<usize> = (0..self.foes.len()).filter(|&i| (self.foes[i].x - self.x).abs() < 46.0 && (self.foes[i].y - self.y).abs() < 54.0).collect();
        if near.is_empty() {
            return;
        }
        let i = near[self.rng.below(near.len())];
        let (x, y) = (self.foes[i].x, self.foes[i].y);
        let r = 11.0 * self.wide();
        self.falls.push(Fall { x, y, r, left: 0.55, might });
    }

    fn fly(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        for s in &mut shots {
            (s.x, s.y, s.life) = (s.x + s.go.0 * dt, s.y + s.go.1 * dt, s.life - dt);
            for i in 0..self.foes.len() {
                let f = &self.foes[i];
                if f.hp <= 0.0 || s.seen.contains(&f.id) || (f.x - s.x).hypot(f.y - s.y) > f.size() + 2.0 {
                    continue;
                }
                if s.kind == 1 {
                    let r = if s.big { 14.0 } else { 8.5 } * self.wide();
                    self.cues.push(Cue::Blast((s.x, s.y), r, 1));
                    self.blast(s.x, s.y, r, s.might, 12.0);
                    s.life = 0.0;
                } else {
                    s.seen.rotate_right(1);
                    s.seen[0] = f.id;
                    self.hurt(i, s.might, 6.0);
                }
                break;
            }
        }
        shots.retain(|s| s.life > 0.0);
        self.shots = shots;
        let mut falls = std::mem::take(&mut self.falls);
        for f in &mut falls {
            f.left -= dt;
            if f.left <= 0.0 {
                self.cues.push(Cue::Blast((f.x, f.y), f.r, 7));
                self.blast(f.x, f.y, f.r, f.might, 20.0);
            }
        }
        falls.retain(|f| f.left > 0.0);
        self.falls = falls;
    }

    /// 触れている間ずっと削る物 — 刃の輪・毒・嵐。
    fn linger(&mut self, dt: f32) {
        let p = self.power() * dt as f64;
        let ring = self.cards[2];
        if ring > 0 {
            let fast = if self.paired(3) { 2.0 } else { 1.0 };
            self.spin += dt * 3.4 * fast;
            let (n, r) = self.ring();
            let might = p * 7.0 * (0.7 + 0.3 * ring as f64) * if self.awake(2) { 1.8 } else { 1.0 } * fast as f64;
            for k in 0..n {
                let a = self.spin + k as f32 / n as f32 * std::f32::consts::TAU;
                let (bx, by) = (self.x + a.cos() * r, self.y + a.sin() * r);
                for f in &mut self.foes {
                    if (f.x - bx).hypot(f.y - by) < f.size() + 3.0 {
                        f.hp -= might;
                        f.hurt = f.hurt.max(0.5);
                    }
                }
            }
        }
        let venom = self.cards[6];
        self.pools.iter_mut().for_each(|q| q.left -= dt);
        self.pools.retain(|q| q.left > 0.0);
        if venom > 0 {
            let might = p * 1.7 * (0.7 + 0.3 * venom as f64) * if self.awake(6) { 1.8 } else { 1.0 };
            for f in &mut self.foes {
                if self.pools.iter().any(|q| (q.x - f.x).hypot(q.y - f.y) < q.r) {
                    f.hp -= might;
                    f.venom = 1.5;
                    f.hurt = f.hurt.max(0.2);
                }
            }
        }
        let storm = self.cards[9];
        let burning = if self.paired(2) { 2.2 } else { 1.0 };
        for w in &mut self.whirls {
            (w.x, w.y, w.left) = (w.x + w.go.0 * dt, w.y + w.go.1 * dt, w.left - dt);
            for f in &mut self.foes {
                let d = (f.x - w.x).hypot(f.y - w.y);
                if d < w.r * 2.2 && f.breed != Breed::Boss {
                    let k = 26.0 * dt / d.max(1.0);
                    (f.x, f.y) = (f.x + (w.x - f.x) * k, f.y + (w.y - f.y) * k);
                }
                if d < w.r + f.size() {
                    f.hp -= p * 3.4 * (0.7 + 0.3 * storm as f64) * burning * if storm >= TOP { 1.8 } else { 1.0 };
                    f.hurt = f.hurt.max(0.4);
                }
            }
        }
        self.whirls.retain(|w| w.left > 0.0);
        self.hp = (self.hp + self.max_hp() * 0.006 * self.cards[13] as f64 * dt as f64).min(self.max_hp());
    }

    /// 刃の輪の枚数と半径。
    pub fn ring(&self) -> (u32, f32) {
        let l = self.cards[2];
        (if l == 0 { 0 } else { (1 + l) * if self.awake(2) { 2 } else { 1 } }, 14.0 * self.wide())
    }

    fn crowd(&mut self, dt: f32) {
        let (hx, hy) = (self.x, self.y);
        let might = 5.2 * FIERCER.powi(self.world as i32) * (1.0 + (self.age as f64 / 26.0).powf(1.5)) * self.dusk();
        let haste = 1.0 + (self.age - LORD_AT - 20.0).max(0.0) * 0.012;
        let mut pain = 0.0;
        for i in 0..self.foes.len() {
            // 重なりすぎないよう、並びの近い相手とだけ押し合う。
            for j in [i + 1, i + 2, i + 5, i + 9] {
                if j < self.foes.len() {
                    let (dx, dy) = (self.foes[i].x - self.foes[j].x, self.foes[i].y - self.foes[j].y);
                    let d = dx.hypot(dy).max(0.1);
                    let room = (self.foes[i].size() + self.foes[j].size()) * 0.8;
                    if d < room {
                        let k = (room - d) / d * 0.12;
                        (self.foes[i].x, self.foes[i].y) = (self.foes[i].x + dx * k, self.foes[i].y + dy * k);
                        (self.foes[j].x, self.foes[j].y) = (self.foes[j].x - dx * k, self.foes[j].y - dy * k);
                    }
                }
            }
            let f = &mut self.foes[i];
            f.hurt = (f.hurt - dt * 6.0).max(0.0);
            f.cold = (f.cold - dt).max(0.0);
            f.venom = (f.venom - dt).max(0.0);
            (f.x, f.y) = (f.x + f.kick.0 * dt, f.y + f.kick.1 * dt);
            f.kick = (f.kick.0 * 0.86, f.kick.1 * 0.86);
            let (dx, dy) = (hx - f.x, hy - f.y);
            let d = dx.hypot(dy).max(0.1);
            let pace = match f.breed {
                Breed::Blob => 11.0,
                Breed::Bat => 18.5,
                Breed::Ghost => 14.0,
                Breed::Rock => 8.0,
                Breed::Boss => 12.5,
            } * if f.cold > 0.0 { 0.35 } else { 1.0 } * haste;
            if d > f.size() + 2.0 {
                (f.x, f.y) = (f.x + dx / d * pace * dt, f.y + dy / d * pace * dt);
            } else {
                pain += might
                    * match f.breed {
                        Breed::Boss => 4.0,
                        Breed::Rock => 2.2,
                        Breed::Bat => 0.7,
                        _ => 1.0,
                    };
            }
            // 遠くに置いていかれた敵は、反対側から回り込む。
            if d > RIM * 1.5 {
                (f.x, f.y) = (hx + dx / d * RIM, hy + dy / d * RIM);
            }
        }
        if pain > 0.0 {
            self.hp -= pain * dt as f64;
            self.cues.push(Cue::Hurt);
        }
        let reach = 15.0;
        let mut got = 0.0;
        for g in &mut self.gems {
            let (dx, dy) = (hx - g.x, hy - g.y);
            let d = dx.hypot(dy).max(0.1);
            if d < reach {
                (g.x, g.y) = (g.x + dx / d * 70.0 * dt, g.y + dy / d * 70.0 * dt);
            }
            if d < 3.0 {
                got += g.worth;
                g.worth = 0.0;
            }
        }
        self.gems.retain(|g| g.worth > 0.0);
        if got > 0.0 {
            self.xp += got;
            self.cues.push(Cue::Gem);
            while self.xp >= self.need() {
                self.xp -= self.need();
                self.level += 1;
                self.pending += 1;
                self.cues.push(Cue::LevelUp);
            }
        }
    }

    fn reap(&mut self) {
        let mut fallen = vec![];
        self.foes.retain(|f| {
            if f.hp <= 0.0 {
                fallen.push((f.breed, f.x, f.y, f.venom > 0.0, self.lord && f.id == self.lord_id));
            }
            f.hp > 0.0
        });
        let burst = self.paired(1);
        for (breed, x, y, sick, lord) in fallen {
            self.kills += 1;
            self.cues.push(Cue::Slain((x, y), breed));
            let worth = match breed {
                Breed::Boss => 14.0,
                Breed::Rock => 4.0,
                Breed::Ghost => 1.6,
                _ => 1.0,
            };
            self.pot += RICHER.powi(self.world as i32) * worth as f64 * 0.09 * (1.0 + self.age as f64 / 30.0);
            if self.gems.len() < 90 {
                self.gems.push(Gem { x, y, worth });
            } else if let Some(g) = self.gems.last_mut() {
                g.worth += worth;
            }
            if sick && burst {
                self.cues.push(Cue::Blast((x, y), 9.0, 6));
                self.blast(x, y, 9.0, 1.4 * self.power(), 0.0);
            }
            if lord && self.phase == Phase::Alive {
                self.ascend();
            }
        }
    }

    fn bank(&mut self) -> f64 {
        let souls = self.pot + RICHER.powi(self.world as i32) * self.age as f64 * 0.12;
        self.souls += souls;
        self.pot = 0.0;
        self.last = Epitaph { secs: self.age, kills: self.kills, souls };
        let rate = souls / (self.age as f64 + FADE as f64) * 60.0;
        self.harvest = self.harvest.max(rate);
        self.lives += 1;
        self.lessons += 1;
        for (c, card) in DECK.iter().enumerate() {
            if card.lives == self.lessons {
                self.cues.push(Cue::Learned(c));
            }
        }
        souls
    }

    fn die(&mut self) {
        let best = self.age > self.best;
        self.best = self.best.max(self.age);
        let souls = self.bank();
        self.cues.push(Cue::Died { souls, best });
        self.phase = Phase::Dying(FADE);
        (self.hp, self.pull) = (0.0, None);
        self.offer.clear();
    }

    fn ascend(&mut self) {
        self.pot *= 2.0;
        self.bank();
        self.world += 1;
        self.best = 0.0;
        self.offer.clear();
        self.foes.clear();
        self.phase = Phase::Rising(ASCEND);
        self.cues.push(Cue::Ascended(self.world));
    }

    /// 離れていた間も、勇者は生まれては倒れている。
    pub fn away(&mut self, secs: f64) {
        // 少し目を離しただけなら、今の一生を続ける。
        if secs < 120.0 {
            return;
        }
        if self.phase == Phase::Alive {
            self.souls += self.pot;
        }
        // 1度も見届けていないうちは、生まれたての実入りで見積もる。
        self.harvest = self.harvest.max(4.0 * RICHER.powi(self.world as i32));
        let span = (self.best.max(30.0) + FADE) as f64;
        let lives = (secs / span * 0.5) as u32;
        let souls = self.harvest * secs / 60.0 * 0.5;
        self.time += secs;
        self.souls += souls;
        self.lives += lives;
        self.haul = Some(Haul { secs, souls, lives });
        self.be_born();
        self.cues.clear();
    }
}
