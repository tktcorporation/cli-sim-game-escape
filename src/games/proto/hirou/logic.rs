//! 拾う剣 — 遊びの規則。横へ歩く1人が、拾った武器と印で勝手に戦う。
//!
//! 位置は横 0..100 (右端から敵が来る)、縦は地面からの高さ。

use super::data::*;
use crate::games::proto::Rng;

pub const HERO_X: f32 = 24.0;
const EDGE: f32 = 104.0;
/// 波と波の間に歩く秒数。
const STROLL: f32 = 1.0;
const FALLEN: f32 = 2.2;
/// 主を倒した後、次の土地へ入るまで。
const TRIUMPH: f32 = 2.6;
/// 強化1段ごとの値段と強さ。
const DEARER: f64 = 1.17;
const STRONGER: f64 = 1.11;
/// 土地が1つ進むごとの伸び。敵の体力・敵の力・かけら・拾う武器。
const TOUGHER: f64 = 11.0;
const FIERCER: f64 = 6.0;
const RICHER: f64 = 4.4;
const FINER: f64 = 2.6;
/// 兎が通りかかる間隔と、逃げ切るまで。
const HARE_WAIT: (f32, f32) = (70.0, 130.0);
pub const HARE_STAY: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Stroll(f32),
    Fight,
    Fallen(f32),
    Triumph(f32),
}

#[derive(Clone, Debug)]
pub struct Foe {
    pub id: u32,
    pub body: Body,
    pub boss: bool,
    pub hp: f64,
    pub max: f64,
    pub x: f32,
    pub y: f32,
    pub hurt: f32,
    pub slow: f32,
    venom: f64,
    pub stun: f32,
    bite: f32,
    /// 殴りかかる瞬間 (1..0)。
    pub lunge: f32,
    age: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub go: (f32, f32),
    pub might: f64,
    pub pierce: bool,
    hit: u32,
    pub life: f32,
}

/// 拾った武器や鎧。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub power: f64,
    pub rarity: usize,
}

/// 画面へ知らせる出来事。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Swing(Kind),
    Hit { at: (f32, f32), might: f64, good: f64, big: bool },
    Slain { at: (f32, f32), body: Body, boss: bool },
    Spark(Mark, (f32, f32), f32),
    Zap((f32, f32), (f32, f32)),
    Hurt(f64),
    /// 武器か鎧 (None) が良くなった。倍率と珍しさ。
    Better(Option<Kind>, f64, usize),
    NewArm(Kind),
    NewMark(Mark),
    MarkUp(Mark, u32),
    Socket(usize),
    BossCame,
    BossSlain(u32),
    Fell,
    Hare,
    HareCaught,
    Tapped((f32, f32)),
    Trained(usize, u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Haul {
    pub secs: f64,
    pub dust: f64,
    pub found: u32,
}

#[derive(Clone, Debug)]
pub struct State {
    pub time: f64,
    pub region: u32,
    pub wave: u32,
    pub phase: Phase,
    pub dust: f64,
    /// 攻め・守り・運。
    pub level: [u32; 3],
    pub arms: [Option<Arm>; KINDS],
    pub mail: Arm,
    pub held: Kind,
    pub marks: [u32; MARKS],
    pub worn: Vec<Mark>,
    pub hp: f64,
    pub foes: Vec<Foe>,
    pub shots: Vec<Shot>,
    /// 燃える地面 (横, 残り)。
    pub fires: Vec<(f32, f32)>,
    /// 竜巻と、落ちてくる星 (横, 残り)。
    pub twister: Option<f32>,
    pub star: Option<(f32, f32)>,
    /// 次に主へ挑むか。
    pub eager: bool,
    /// 前に主に負けた時の攻め。これを大きく超えたら自分から挑み直す。
    pub beaten: f64,
    pub hare: Option<f32>,
    next_hare: f32,
    pub swing: f32,
    pub since: f32,
    pub combo: u32,
    pub spree: f32,
    clocks: [f32; 2],
    tap_wait: f32,
    pub kills: u32,
    /// この土地で倒れた回数と、勝負がつかず長引いた回数の和。
    pub falls: u32,
    pub steps: f32,
    pub haul: Option<Haul>,
    found: u32,
    /// 1体も倒せずに戦っている秒数。
    drag: f32,
    serial: u32,
    pub cues: Vec<Cue>,
    pub rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            time: 0.0,
            region: 0,
            wave: 1,
            phase: Phase::Stroll(0.4),
            dust: 0.0,
            level: [0; 3],
            arms: [None; KINDS],
            mail: Arm { power: 1.0, rarity: 0 },
            held: Kind::Sword,
            marks: [0; MARKS],
            worn: vec![],
            hp: 0.0,
            foes: vec![],
            shots: vec![],
            fires: vec![],
            twister: None,
            star: None,
            eager: true,
            beaten: 0.0,
            hare: None,
            next_hare: 45.0,
            swing: 0.0,
            since: 9.0,
            combo: 0,
            spree: 0.0,
            clocks: [2.0, 3.0],
            tap_wait: 0.0,
            kills: 0,
            falls: 0,
            steps: 0.0,
            haul: None,
            found: 0,
            drag: 0.0,
            serial: 0,
            cues: vec![],
            rng: Rng::new(seed),
        };
        s.arms[0] = Some(Arm { power: 1.0, rarity: 0 });
        s.hp = s.max_hp();
        s
    }

    pub fn arm(&self) -> Arm {
        self.arms[self.held as usize].unwrap_or(Arm { power: 1.0, rarity: 0 })
    }

    fn trained(&self, i: usize) -> f64 {
        STRONGER.powi(self.level[i] as i32)
    }

    /// 1発の強さ。
    pub fn attack(&self) -> f64 {
        4.0 * self.arm().power * self.trained(0)
    }

    pub fn max_hp(&self) -> f64 {
        50.0 * self.mail.power * self.trained(1)
    }

    pub fn has(&self, m: Mark) -> u32 {
        if self.worn.contains(&m) { self.marks[m as usize] } else { 0 }
    }

    pub fn sockets(&self) -> usize {
        sockets(self.region)
    }

    /// 技が一段派手になる、良い武器か。
    pub fn masterly(&self) -> bool {
        self.arm().rarity >= 3
    }

    pub fn boss(&self) -> Option<&Foe> {
        self.foes.iter().find(|f| f.boss)
    }

    // ── 育てる ──────────────────────────────────────────

    /// 1度に上げる段と値段。安いうちは、持ち金の半分までまとめて上がる。
    pub fn offer(&self, i: usize) -> (u32, f64) {
        let grow = if i == 2 { 2.4 } else { DEARER };
        let base = if i == 2 { 60.0 } else { 6.0 };
        let price = |n: u32| base * f64::powi(grow, (self.level[i] + n) as i32);
        let (mut n, mut sum) = (1, price(0));
        while i != 2 && n < 100 && sum + price(n) <= self.dust * 0.5 {
            sum += price(n);
            n += 1;
        }
        (n, sum.ceil())
    }

    pub fn train(&mut self, i: usize) -> bool {
        let (n, price) = self.offer(i);
        if self.dust < price {
            return false;
        }
        let before = self.max_hp();
        self.dust -= price;
        self.level[i] += n;
        self.hp += self.max_hp() - before;
        self.cues.push(Cue::Trained(i, n));
        true
    }

    pub fn hold(&mut self, k: Kind) -> bool {
        let ok = self.arms[k as usize].is_some() && self.held != k;
        if ok {
            self.held = k;
            self.swing = 0.1;
            self.combo = 0;
        }
        ok
    }

    /// 印を付け外しする。いっぱいの時は、一番古い印と入れ替わる。
    pub fn wear(&mut self, m: Mark) -> bool {
        if self.marks[m as usize] == 0 {
            return false;
        }
        if let Some(i) = self.worn.iter().position(|&w| w == m) {
            self.worn.remove(i);
        } else {
            if self.worn.len() >= self.sockets() {
                self.worn.remove(0);
            }
            self.worn.push(m);
        }
        true
    }

    pub fn challenge(&mut self) -> bool {
        if self.boss().is_some() || self.eager {
            return false;
        }
        self.eager = true;
        // 波の途中なら、目の前の敵を片付けたら挑む。
        self.wave = WAVES;
        true
    }

    // ── 敵 ────────────────────────────────────────────

    /// 倒れるたびに、その土地の敵の癖が分かってくる。どんな武器でも行き止まりにはならない。
    pub fn weary(&self) -> f64 {
        0.94f64.powi(self.falls.min(24) as i32)
    }

    fn foe_hp(&self, body: Body) -> f64 {
        let k = match body {
            Body::Swarm => 0.45,
            Body::Walk => 1.0,
            Body::Fly => 0.75,
            Body::Shell => 1.2,
            Body::Big => 5.0,
        };
        9.0 * TOUGHER.powi(self.region as i32) * 1.09f64.powi(self.wave as i32) * k * self.weary()
    }

    fn foe_might(&self) -> f64 {
        3.2 * FIERCER.powi(self.region as i32) * 1.05f64.powi(self.wave as i32) * self.weary()
    }

    fn worth(&self) -> f64 {
        RICHER.powi(self.region as i32) * 1.06f64.powi(self.wave as i32) * (1.0 + 0.5 * self.has(Mark::Gold) as f64)
    }

    fn send(&mut self, body: Body, boss: bool, x: f32) {
        let hp = if boss { self.foe_hp(Body::Walk) * (7.0 + 7.5 * self.region.min(2) as f64) } else { self.foe_hp(body) };
        let y = if body == Body::Fly { self.rng.range(18.0, 34.0) } else { 0.0 };
        self.serial += 1;
        self.foes.push(Foe { id: self.serial, body, boss, hp, max: hp, x, y, hurt: 0.0, slow: 0.0, venom: 0.0, stun: 0.0, bite: 0.6, lunge: 0.0, age: 0.0 });
    }

    fn muster(&mut self) {
        let land = land_of(self.region);
        if self.wave == WAVES && self.eager {
            self.send(land.boss, true, EDGE + 6.0);
            self.cues.push(Cue::BossCame);
            return;
        }
        let body = land.foes[self.rng.below(land.foes.len())];
        let n = match body {
            Body::Swarm => 9,
            Body::Walk => 5,
            Body::Fly => 5,
            Body::Shell => 4,
            Body::Big => 1,
        } + (self.wave / 4) as usize;
        for i in 0..n {
            let gap = if body == Body::Swarm { 5.0 } else { 10.0 };
            let x = EDGE + i as f32 * gap + self.rng.range(0.0, 4.0);
            self.send(body, false, x);
        }
    }

    // ── 戦い ───────────────────────────────────────────

    /// 1発当てる。`i` は敵の番号。
    fn strike(&mut self, i: usize, might: f64, direct: bool) {
        let kind = self.held;
        let frost = self.has(Mark::Frost);
        let venom = self.has(Mark::Venom);
        let crit = direct && self.rng.unit() < 0.10;
        let f = &mut self.foes[i];
        if f.hp <= 0.0 {
            return;
        }
        let good = if direct { kind.against(f.body) } else { 1.0 };
        let might = might * good * if crit { 2.5 } else { 1.0 };
        if might <= 0.0 {
            return;
        }
        f.hp -= might;
        f.hurt = 1.0;
        if frost > 0 {
            f.slow = 1.5;
        }
        if venom > 0 && direct {
            f.venom = 0.010 * venom as f64 * if f.boss { 0.35 } else { 1.0 };
        }
        if direct && kind == Kind::Hammer && !f.boss {
            f.stun = 0.5;
            f.x += 4.0;
        }
        let at = (f.x, f.y + if f.boss { 16.0 } else { 7.0 });
        self.cues.push(Cue::Hit { at, might, good, big: crit });
    }

    fn near(&self, reach: f32, most: usize, low: bool) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.foes.len()).filter(|&i| self.foes[i].hp > 0.0 && self.foes[i].x < HERO_X + reach && self.foes[i].x > HERO_X - 14.0 && !(low && self.foes[i].y > 12.0)).collect();
        v.sort_by(|&a, &b| self.foes[a].x.total_cmp(&self.foes[b].x));
        v.truncate(most);
        v
    }

    fn blast(&mut self, x: f32, y: f32, reach: f32, might: f64) {
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if (f.x - x).hypot((f.y - y) * 0.6) < reach && f.x < EDGE {
                self.strike(i, might, false);
            }
        }
    }

    /// 手に持った武器で1回振る。影の印は、これを小さな力で繰り返す。
    fn swing_once(&mut self, share: f64) {
        let (_, weight, reach) = self.held.swing();
        let might = self.attack() * weight * share;
        let fine = self.masterly();
        match self.held {
            Kind::Sword => {
                // 3回目は大きく払う。良い剣は刃の波が飛ぶ。
                let wide = self.combo.is_multiple_of(3);
                let (r, n) = if wide { (reach + 10.0, 8) } else { (reach, 2) };
                self.near(r, n, false).into_iter().for_each(|i| self.strike(i, might * if wide { 1.3 } else { 1.0 }, true));
                if fine && wide {
                    self.shots.push(Shot { x: HERO_X + 10.0, y: 8.0, go: (95.0, 0.0), might: might * 0.8, pierce: true, hit: 0, life: 0.9 });
                }
            }
            Kind::Spear => {
                let r = if fine { reach + 36.0 } else { reach };
                self.near(r, 20, true).into_iter().for_each(|i| self.strike(i, might, true));
            }
            Kind::Hammer => {
                let r = if fine { reach + 26.0 } else { reach };
                self.near(r, 20, true).into_iter().for_each(|i| self.strike(i, might, true));
            }
            Kind::Twin => {
                let n = if fine { 3 } else { 1 };
                self.near(reach, n, false).into_iter().for_each(|i| self.strike(i, might, true));
            }
            Kind::Bow => {
                // 空の敵から先に狙う。
                let mut v = self.near(reach, 20, false);
                v.sort_by_key(|&i| self.foes[i].y < 12.0);
                let n = if fine { 3 } else { 1 };
                for k in 0..n {
                    let Some(&i) = v.get(k % v.len().max(1)) else { break };
                    let (dx, dy) = (self.foes[i].x - HERO_X, self.foes[i].y + 5.0 - 9.0);
                    let far = dx.hypot(dy).max(1.0);
                    self.shots.push(Shot { x: HERO_X + 4.0, y: 9.0, go: (dx / far * 170.0, dy / far * 170.0), might, pierce: fine, hit: 0, life: 0.8 });
                }
            }
            Kind::Staff => {
                let n = if fine { 9 } else { 4 };
                let mut from = (HERO_X + 5.0, 14.0);
                let mut might = might;
                for i in self.near(reach, n, false) {
                    let to = (self.foes[i].x, self.foes[i].y + 6.0);
                    self.cues.push(Cue::Zap(from, to));
                    self.strike(i, might, true);
                    (from, might) = (to, might * 0.88);
                }
            }
        }
    }

    fn hero(&mut self, dt: f32) {
        self.since += dt;
        let haste = 1.0 + self.has(Mark::Haste).min(6) as f32 * 0.25 * self.spree;
        self.spree = (self.spree - dt * 0.12).max(0.0);
        self.swing -= dt * haste;
        let (gap, _, reach) = self.held.swing();
        let reach = if self.masterly() && matches!(self.held, Kind::Spear | Kind::Hammer) { reach + 26.0 } else { reach };
        if self.swing <= 0.0 && !self.near(reach, 1, self.held == Kind::Hammer).is_empty() {
            self.swing = gap;
            self.since = 0.0;
            self.combo += 1;
            self.cues.push(Cue::Swing(self.held));
            self.swing_once(1.0);
            let shadow = self.has(Mark::Shadow);
            if shadow > 0 {
                self.swing_once(0.30 + 0.12 * shadow as f64);
            }
            let bolts = self.has(Mark::Bolt);
            // 手数の多い武器ほど早くたまる。
            if bolts > 0 && self.combo.is_multiple_of(6) {
                for _ in 0..2 + bolts {
                    let v = self.near(80.0, 30, false);
                    if v.is_empty() {
                        break;
                    }
                    let i = v[self.rng.below(v.len())];
                    let at = (self.foes[i].x, self.foes[i].y + 6.0);
                    self.cues.push(Cue::Zap((at.0 + 6.0, 74.0), at));
                    self.strike(i, self.attack() * (1.6 + 0.4 * bolts as f64), false);
                }
            }
        }
        let might = self.attack();
        let blade = self.has(Mark::Blade);
        if blade > 0 {
            for i in 0..self.foes.len() {
                let f = &mut self.foes[i];
                if (f.x - HERO_X).abs() < 20.0 && f.y < 36.0 && f.hp > 0.0 {
                    f.hp -= might * (0.7 + 0.35 * blade as f64) * dt as f64;
                    f.hurt = f.hurt.max(0.35);
                }
            }
        }
        let star = self.has(Mark::Star);
        if star > 0 {
            self.clocks[0] -= dt;
            if self.clocks[0] <= 0.0 && self.star.is_none() {
                let v = self.near(80.0, 30, false);
                if !v.is_empty() {
                    let x = self.foes[v[v.len() / 2]].x;
                    self.star = Some((x, 0.55));
                    self.clocks[0] = 4.0;
                }
            }
        }
        // 落ち始めた星は、印を外しても最後まで落ちる。
        if let Some((x, left)) = &mut self.star {
            *left -= dt;
            if *left <= 0.0 {
                let x = *x;
                self.star = None;
                self.cues.push(Cue::Spark(Mark::Star, (x, 4.0), 24.0));
                self.blast(x, 6.0, 24.0, might * (3.5 + 1.5 * star as f64));
            }
        }
        let storm = self.has(Mark::Storm);
        if storm > 0 {
            self.clocks[1] -= dt;
            if self.clocks[1] <= 0.0 && self.twister.is_none() {
                (self.twister, self.clocks[1]) = (Some(HERO_X + 6.0), 5.5);
            }
        }
        if let Some(x) = &mut self.twister {
            *x += 34.0 * dt;
            let x = *x;
            for f in &mut self.foes {
                if (f.x - x).abs() < 9.0 && f.hp > 0.0 {
                    f.hp -= might * (3.0 + storm as f64) * dt as f64;
                    f.hurt = f.hurt.max(0.5);
                    if !f.boss {
                        f.x += 16.0 * dt;
                    }
                }
            }
            if x > EDGE {
                self.twister = None;
            }
        }
        let flame = self.has(Mark::Flame);
        self.fires.iter_mut().for_each(|f| f.1 -= dt);
        self.fires.retain(|f| f.1 > 0.0);
        if flame > 0 {
            for f in &mut self.foes {
                if f.y < 14.0 && f.hp > 0.0 && self.fires.iter().any(|z| (z.0 - f.x).abs() < 7.0) {
                    f.hp -= might * (0.8 + 0.4 * flame as f64) * dt as f64;
                    f.hurt = f.hurt.max(0.25);
                }
            }
        }
    }

    fn fly_shots(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        for s in &mut shots {
            (s.x, s.y, s.life) = (s.x + s.go.0 * dt, s.y + s.go.1 * dt, s.life - dt);
            for i in 0..self.foes.len() {
                let f = &self.foes[i];
                let size = if f.boss { 14.0 } else { 6.0 };
                if f.hp > 0.0 && f.id > s.hit && (f.x - s.x).abs() < size * 0.8 && (f.y + size - s.y).abs() < size + 3.0 {
                    s.hit = f.id;
                    self.strike(i, s.might, true);
                    if !s.pierce {
                        s.life = 0.0;
                        break;
                    }
                }
            }
        }
        shots.retain(|s| s.life > 0.0 && s.x < EDGE + 4.0);
        self.shots = shots;
    }

    fn foes_act(&mut self, dt: f32) {
        let might = self.foe_might();
        let mut pain = 0.0;
        for f in &mut self.foes {
            f.age += dt;
            f.hurt = (f.hurt - dt * 6.0).max(0.0);
            f.lunge = (f.lunge - dt * 4.0).max(0.0);
            f.slow = (f.slow - dt).max(0.0);
            f.stun = (f.stun - dt).max(0.0);
            f.hp -= f.max * f.venom * dt as f64;
            if f.stun > 0.0 {
                continue;
            }
            let pace = match f.body {
                _ if f.boss => 13.0,
                Body::Swarm => 26.0,
                Body::Walk => 18.0,
                Body::Fly => 22.0,
                Body::Shell => 14.0,
                Body::Big => 11.0,
            } * if f.slow > 0.0 { 0.45 } else { 1.0 };
            let stop = HERO_X + if f.boss { 20.0 } else { 9.0 };
            if f.body == Body::Fly && f.x < HERO_X + 34.0 {
                f.y = (f.y - 14.0 * dt).max(8.0);
            }
            if f.x > stop {
                f.x -= pace * dt;
            } else {
                f.bite -= dt * if f.slow > 0.0 { 0.6 } else { 1.0 };
                if f.bite <= 0.0 {
                    f.bite = if f.boss { 1.1 } else { 1.0 };
                    f.lunge = 1.0;
                    pain += might
                        * match f.body {
                            _ if f.boss => 3.6,
                            Body::Swarm => 0.4,
                            Body::Walk => 1.0,
                            Body::Fly => 0.8,
                            Body::Shell => 1.1,
                            Body::Big => 3.0,
                        };
                }
            }
        }
        if pain > 0.0 {
            self.hp -= pain;
            self.cues.push(Cue::Hurt(pain));
        }
    }

    /// 倒れた敵を片付け、拾い物をする。
    fn reap(&mut self) {
        let mut fallen = vec![];
        self.foes.retain(|f| {
            if f.hp <= 0.0 {
                fallen.push((f.body, f.boss, (f.x, f.y)));
            }
            f.hp > 0.0
        });
        for (body, boss, at) in fallen {
            self.cues.push(Cue::Slain { at, body, boss });
            self.kills += 1;
            self.drag = 0.0;
            self.spree = (self.spree + 0.06).min(1.0);
            let share = match body {
                _ if boss => 30.0,
                Body::Swarm => 0.5,
                Body::Big => 5.0,
                _ => 1.0,
            };
            self.dust += self.worth() * share;
            let blood = self.has(Mark::Blood);
            if blood > 0 {
                self.hp = (self.hp + self.max_hp() * 0.012 * blood as f64 * share.min(3.0)).min(self.max_hp());
            }
            let burst = self.has(Mark::Burst);
            if burst > 0 && !boss {
                self.cues.push(Cue::Spark(Mark::Burst, (at.0, at.1 + 5.0), 14.0));
                self.blast(at.0, at.1, 13.0 + burst as f32, self.attack() * (0.9 + 0.35 * burst as f64));
            }
            if self.has(Mark::Flame) > 0 && self.fires.len() < 9 {
                self.fires.push((at.0, 4.0));
            }
            if boss {
                self.conquer();
            } else if self.rng.unit() < if body == Body::Swarm { 0.05 } else { 0.11 } {
                self.drop_arm(0);
            }
        }
    }

    fn rarity(&mut self, least: usize) -> usize {
        let luck = 1.0 + self.level[2] as f32 * 0.25;
        let r = self.rng.unit() / luck;
        let rolled = match r {
            r if r < 0.0012 => 4,
            r if r < 0.012 => 3,
            r if r < 0.07 => 2,
            r if r < 0.28 => 1,
            _ => 0,
        };
        rolled.max(least)
    }

    /// 武器か鎧を1つ拾う。今より良い時だけ持ち替わる。
    fn drop_arm(&mut self, least: usize) {
        let rarity = self.rarity(least);
        let power = FINER.powi(self.region as i32) * 1.05f64.powi(self.wave as i32) * RARITY[rarity].1 * self.rng.range(0.85, 1.2) as f64;
        let found = Arm { power, rarity };
        if self.rng.unit() < 0.25 {
            if power > self.mail.power {
                let grew = power / self.mail.power;
                self.mail = found;
                self.found += 1;
                self.cues.push(Cue::Better(None, grew, rarity));
            }
            return;
        }
        let known: Vec<Kind> = Kind::ALL.into_iter().filter(|&k| self.arms[k as usize].is_some()).collect();
        // 手に持っている種類は出やすい。気に入った武器を伸ばせるように。
        let kind = if self.rng.unit() < 0.35 { self.held } else { known[self.rng.below(known.len())] };
        let now = self.arms[kind as usize].map_or(0.0, |a| a.power);
        if power > now {
            self.arms[kind as usize] = Some(found);
            self.found += 1;
            self.cues.push(Cue::Better(Some(kind), power / now, rarity));
        }
    }

    fn learn_arm(&mut self, k: Kind) {
        if self.arms[k as usize].is_none() {
            let power = self.arm().power * 1.1;
            self.arms[k as usize] = Some(Arm { power, rarity: 1 });
            self.cues.push(Cue::NewArm(k));
        }
    }

    fn learn_mark(&mut self, m: Mark) {
        let level = &mut self.marks[m as usize];
        *level += 1;
        if *level == 1 {
            self.cues.push(Cue::NewMark(m));
            if self.worn.len() < self.sockets() {
                self.worn.push(m);
            }
        } else {
            self.cues.push(Cue::MarkUp(m, *level));
        }
    }

    /// 主を倒した。次の土地と、新しい戦い方が開く。
    fn conquer(&mut self) {
        let land = land_of(self.region);
        let first_round = self.region < LANDS.len() as u32;
        self.cues.push(Cue::BossSlain(self.region));
        // 主の武器は、手に持っている種類で、はっきり強い。
        let power = FINER.powi(self.region as i32) * 1.05f64.powi(WAVES as i32) * RARITY[2].1 * 1.25;
        let kind = self.held;
        let now = self.arm().power;
        if power > now {
            self.arms[kind as usize] = Some(Arm { power, rarity: 2.max(self.arm().rarity.min(3)) });
            self.cues.push(Cue::Better(Some(kind), power / now, 2));
        }
        let before = self.sockets();
        self.region += 1;
        if self.sockets() > before {
            self.cues.push(Cue::Socket(self.sockets()));
        }
        if let Some(k) = land.kind.filter(|_| first_round) {
            self.learn_arm(k);
        }
        let mark = if first_round { land.mark } else { Mark::ALL[self.rng.below(MARKS)] };
        self.learn_mark(mark);
        self.wave = 1;
        self.eager = true;
        self.beaten = 0.0;
        self.falls = 0;
        self.phase = Phase::Triumph(TRIUMPH);
        self.foes.clear();
        self.shots.clear();
        self.fires.clear();
        (self.twister, self.star, self.hare, self.drag) = (None, None, None, 0.0);
        self.hp = self.max_hp();
    }

    /// 途中の波で手に入る武器と印。
    fn wayside(&mut self) {
        match (self.region, self.wave) {
            (0, 2) => self.learn_arm(Kind::Spear),
            (0, 4) if self.marks[Mark::Burst as usize] == 0 => self.learn_mark(Mark::Burst),
            (1, 5) if self.marks[Mark::Blood as usize] == 0 => self.learn_mark(Mark::Blood),
            (2, 5) if self.marks[Mark::Venom as usize] == 0 => self.learn_mark(Mark::Venom),
            (3, 5) if self.marks[Mark::Gold as usize] == 0 => self.learn_mark(Mark::Gold),
            _ => {}
        }
    }

    /// 眺めている間の1歩。`watching` が偽なら主には挑まない。
    pub fn step(&mut self, dt: f32, watching: bool) {
        self.time += dt as f64;
        self.tap_wait = (self.tap_wait - dt).max(0.0);
        match &mut self.phase {
            Phase::Stroll(left) => {
                *left -= dt;
                let done = *left <= 0.0;
                self.steps += dt;
                self.hp = (self.hp + self.max_hp() * 0.05 * dt as f64).min(self.max_hp());
                if done {
                    self.phase = Phase::Fight;
                    self.muster();
                }
            }
            Phase::Fallen(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.phase = Phase::Stroll(STROLL);
                    self.hp = self.max_hp();
                    self.wave = if self.wave > 5 { 5 } else { self.wave.saturating_sub(2).max(1) };
                }
                return;
            }
            Phase::Triumph(left) => {
                *left -= dt;
                self.steps += dt * 1.6;
                if *left <= 0.0 {
                    self.phase = Phase::Stroll(0.3);
                }
                return;
            }
            Phase::Fight => {}
        }
        // 守りだけが勝って勝負がつかない時は、相手が疲れていく。
        self.drag += dt;
        // 主は元から硬いので、長めに待つ。
        if self.drag > if self.boss().is_some() { 40.0 } else { 12.0 } {
            self.drag = 0.0;
            self.falls += 1;
            self.foes.iter_mut().for_each(|f| f.hp *= 0.7);
        }
        self.hero(dt);
        self.fly_shots(dt);
        self.foes_act(dt);
        self.reap();
        if self.phase == Phase::Fight && self.hp <= 0.0 {
            self.fall();
            return;
        }
        if self.phase == Phase::Fight && self.foes.is_empty() {
            self.wayside();
            if self.wave < WAVES {
                self.wave += 1;
            } else {
                // 主が待っている間は、手前の波を回る。
                self.wave = if self.eager && watching { WAVES } else { 5 };
            }
            if !self.eager && self.attack() > self.beaten * 1.35 {
                self.eager = true;
            }
            self.phase = Phase::Stroll(STROLL);
        }
        self.hare_runs(dt, watching);
    }

    fn fall(&mut self) {
        if self.boss().is_some() {
            self.beaten = self.attack();
            self.eager = false;
        }
        self.falls += 1;
        self.cues.push(Cue::Fell);
        self.foes.clear();
        self.shots.clear();
        self.fires.clear();
        (self.twister, self.star, self.hp) = (None, None, 0.0);
        self.drag = 0.0;
        self.phase = Phase::Fallen(FALLEN);
    }

    fn hare_runs(&mut self, dt: f32, watching: bool) {
        match &mut self.hare {
            Some(age) => {
                *age += dt;
                if *age > HARE_STAY {
                    self.hare = None;
                }
            }
            None if watching => {
                self.next_hare -= dt;
                if self.next_hare <= 0.0 {
                    self.hare = Some(0.0);
                    self.next_hare = self.rng.range(HARE_WAIT.0, HARE_WAIT.1);
                    self.cues.push(Cue::Hare);
                }
            }
            None => {}
        }
    }

    /// 兎の今の横の位置。
    pub fn hare_x(&self) -> Option<f32> {
        self.hare.map(|age| 106.0 - age / HARE_STAY * 116.0)
    }

    /// 触れた所へ1発投げる。兎に当たれば、良い物を落とす。
    pub fn tap(&mut self, x: f32, y: f32) {
        if self.hare_x().is_some_and(|h| (h - x).abs() < 12.0 && y < 30.0) {
            self.hare = None;
            self.cues.push(Cue::HareCaught);
            self.dust += self.worth() * 25.0;
            (0..2).for_each(|_| self.drop_arm(2));
            return;
        }
        if self.tap_wait > 0.0 {
            return;
        }
        self.tap_wait = 0.16;
        self.cues.push(Cue::Tapped((x, y)));
        let might = self.attack() * 0.9;
        self.blast(x, (y - 5.0).max(0.0), 11.0, might);
    }

    /// 離れていた間。手前の波を少しだけ本当に戦い、そこから先を見積もる。
    pub fn away(&mut self, secs: f64) {
        const SAMPLE: f64 = 90.0;
        const DT: f32 = 1.0 / 20.0;
        if secs < 5.0 {
            return;
        }
        let (dust, kills) = (self.dust, self.kills);
        self.found = 0;
        let eager = std::mem::replace(&mut self.eager, false);
        let beaten = std::mem::replace(&mut self.beaten, f64::MAX);
        if self.boss().is_some() {
            self.foes.clear();
            self.phase = Phase::Stroll(STROLL);
            self.wave = 5;
        }
        self.hare = None;
        let span = secs.min(SAMPLE);
        (0..(span / DT as f64) as u32).for_each(|_| self.step(DT, false));
        // 長い留守なのに1体も倒せない土地では、倒せるまで少しずつ慣れていく。
        for _ in 0..6 {
            if self.kills > kills || secs < SAMPLE * 4.0 {
                break;
            }
            self.falls += 4;
            (0..(span / DT as f64) as u32).for_each(|_| self.step(DT, false));
        }
        let rest = secs / span - 1.0;
        self.time += secs - span;
        self.dust += (self.dust - dust) * rest;
        let slain = (self.kills - kills) as f64 * rest;
        // 拾い物は、多すぎる数を振っても良い物は知れているので打ち切る。
        (0..(slain * 0.08).min(3_000.0) as u32).for_each(|_| self.drop_arm(0));
        self.kills = self.kills.saturating_add(slain as u32);
        (self.eager, self.beaten) = (eager, beaten);
        if !self.eager && self.attack() > self.beaten * 1.35 {
            self.eager = true;
        }
        self.cues.clear();
        self.haul = Some(Haul { secs, dust: self.dust - dust, found: self.found });
    }
}
