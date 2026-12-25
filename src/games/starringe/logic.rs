//! 星環 — 状態と規則。
//!
//! 環を回る砲台が、真ん中の星を外から削る。芯を割ると、次に選んでおいた星が
//! すぐ流れてくるので、画面は止まらない。決めるのは「どこを狙うか」「次にどの星を
//! 引き寄せるか」「光線と爆弾をどう混ぜるか」の3つ。

use std::cell::Cell;
use std::f32::consts::TAU;

use crate::dot_field::Rgb;
use crate::games::kit::{Rng, Touch};
use crate::sound;

use super::planet::{Dot, Kind, Planet, Seed, RICHER};
use super::sky::{Sky, Star};

pub const STEP: f32 = 1.0 / 60.0;
/// 環の半径 (点)。
pub const RING: f32 = 44.0;
pub const SOCKETS: usize = 8;
/// 星と環が一緒に回る速さ (ラジアン/秒)。揃えて回し、砲ごとに同じ所を掘り続けさせる。
/// ずらすと星は外から均等に痩せ、どこを狙っても同じになる。
const SPIN: f64 = 0.13;

/// 狙った側へ寄った砲どうしの間隔と、環の上を滑る速さ (ラジアン)。
const FAN: f32 = 0.24;
const SLIDE: f32 = 1.8;

/// 光線を撃つ間隔 (ステップ)。
const BEAM_EVERY: u32 = 4;
/// 光線1門が1秒に与える傷。
const BEAM: f32 = 13.0;
/// 爆弾が1発で与える傷 (爆心の1点あたり) と、撃つ間隔、届く広さ。
const BLAST: f32 = 0.95;
const FUSE: f32 = 1.5;
const BLAST_R: f32 = 4.6;
const SHELL_SPEED: f32 = 52.0;
/// 芯に当たった爆弾は、芯の点の数だけ傷を与える。塊なので効きを抑える。
const ON_CORE: f32 = 0.42;

/// 芯の報酬のうち、割れる前に少しずつ入る割合。
const TRICKLE: f64 = 0.6;
const POWER: f64 = 1.25;
/// 星が割れてから、次の星が真ん中に着くまで。
pub const ARRIVE: f32 = 1.3;
/// 狙った所を掘り終えた砲が、宝石の続きを探す広さ。
const FOLLOW: f32 = 6.0;
/// 段の上限。点の固さが f32 に収まる範囲に置く。
pub const MAX_TIER: u32 = 300;
/// 留守を1度に計算する刻みの上限の数。
const AWAY_STEPS: f64 = 16_000.0;
pub const MAX_AWAY: f64 = 14.0 * 24.0 * 3_600.0;
/// 留守の結果として数え上げる短さの下限 (秒)。
const HAUL_FROM: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gun {
    Beam,
    Bomb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buy {
    Beam,
    Bomb,
    Power,
}

/// 押し始めた場所。離すまで、その場所の操作だけを受ける。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    Sky,
    Planet,
    Strip,
}

#[derive(Clone, Debug)]
pub struct Shell {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    life: f32,
}

#[derive(Clone, Debug)]
pub struct Chip {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub color: Rgb,
    /// 環へ吸い込まれる欠片。割れた殻は散るだけ。
    pub drawn: bool,
}

/// 留守の成果。
#[derive(Clone, Debug)]
pub struct Haul {
    pub secs: f64,
    pub coins: f64,
    /// 割った星の数。
    pub stars: u64,
    pub age: u32,
}

pub struct State {
    pub clock: u32,
    pub time: f64,
    pub coins: f64,
    pub planet: Planet,
    /// 次に流れてくる星の候補。大きさごとに1つ。
    pub next: [Planet; 3],
    /// 次に引き寄せる候補。
    pub picked: usize,
    pub guns: Vec<Gun>,
    pub power: u32,
    pub stars: Sky,
    /// 狙う点 (星と一緒に回る座標)。無ければ芯。
    pub aim: Option<(f32, f32)>,
    pub arrive: f32,
    /// 真ん中の星が流れてきた、候補の場所。
    pub came: usize,
    grip: Grip,
    pub shells: Vec<Shell>,
    pub chips: Vec<Chip>,
    /// 光線が今当たっている点 (画面と一緒の座標)。
    pub sparks: Vec<Option<(f32, f32)>>,
    fuses: Vec<f32>,
    /// 砲の今の場所 (星と一緒に回る角度)。
    posts: Vec<f32>,
    pub quake: f32,
    pub flash: f32,
    pub haul: Option<Haul>,
    /// 爆発の光 (画面と一緒の座標、残り)。
    pub booms: Vec<(f32, f32, f32)>,
    /// 1度でもどこかを狙ったか。
    pub aimed: bool,
    /// 上に出す所持金。文字を書き換えるたびに画面全体が塗り直されるので、毎秒2回だけ追いつく。
    pub shown: f64,
    /// 直近の稼ぎ (1秒あたり)。
    pub rate: f64,
    earned: f64,
    rng: Rng,
    /// 面の広さ (点)。描画が書き、狙いの位置を戻すのに使う。
    pub view: Cell<(f32, f32)>,
    quiet: bool,
}

/// 面の下に取る、次の星の候補を並べる帯の高さ (点)。低い画面ではその割合まで縮める。
const STRIP: f32 = 42.0;
const STRIP_SHARE: f32 = 0.32;

impl State {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let first = Planet::new(Seed { kind: Kind::Rock, size: 0, tier: 0, seed: rng.roll() });
        let next = std::array::from_fn(|size| Planet::new(Seed { kind: Kind::Rock, size, tier: 0, seed: rng.roll() }));
        Self::with(first, next, vec![Gun::Beam], rng)
    }

    pub fn with(planet: Planet, next: [Planet; 3], guns: Vec<Gun>, rng: Rng) -> Self {
        Self {
            clock: 0,
            time: 0.0,
            coins: 0.0,
            planet,
            next,
            picked: 0,
            guns,
            power: 0,
            stars: Sky::default(),
            aim: None,
            arrive: 0.0,
            came: 0,
            grip: Grip::Sky,
            shells: vec![],
            chips: vec![],
            sparks: vec![None; SOCKETS],
            fuses: (0..SOCKETS).map(|i| i as f32 * FUSE / SOCKETS as f32).collect(),
            posts: (0..SOCKETS).map(|i| i as f32 * TAU / SOCKETS as f32).collect(),
            quake: 0.0,
            flash: 0.0,
            haul: None,
            booms: vec![],
            aimed: false,
            shown: 0.0,
            rate: 0.0,
            earned: 0.0,
            rng,
            view: Cell::new((99.0, 160.0)),
            quiet: false,
        }
    }

    // ── 値 ───────────────────────────────────────────────

    /// 次に流れてくる星の段。夜空がにぎわうほど固く、値打ちが上がる。
    pub fn tier(&self) -> u32 {
        ((1.2 * (self.stars.glory() as f32).powf(0.6)) as u32).min(MAX_TIER)
    }

    pub fn shine(&self) -> f64 {
        1.0 + 0.04 * self.stars.glory() as f64
    }

    pub fn force(&self) -> f32 {
        POWER.powi(self.power as i32) as f32
    }

    pub fn count(&self, gun: Gun) -> usize {
        self.guns.iter().filter(|&&g| g == gun).count()
    }

    pub fn full(&self) -> bool {
        self.guns.len() >= SOCKETS
    }

    /// 値段。環が埋まった後の砲は、もう片方との入れ替えなのでただ。
    pub fn cost(&self, buy: Buy) -> Option<f64> {
        match buy {
            Buy::Power => Some((70.0 * 1.75f64.powi(self.power as i32)).floor()),
            _ if self.full() => {
                let other = if buy == Buy::Beam { Gun::Bomb } else { Gun::Beam };
                (self.count(other) > 0).then_some(0.0)
            }
            _ => Some((30.0 * 3.0f64.powi(self.guns.len() as i32 - 1)).floor()),
        }
    }

    /// 次の種類の星が流れてくるようになる、夜空の星の数。
    pub fn next_kind(&self) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| self.stars.len() < k.opens_at() as u64)
    }

    fn value(&self, of: &Seed) -> f64 {
        RICHER.powi(of.tier as i32) * [1.0, 11.0, 240.0][of.size] * of.kind.worth() as f64 * self.shine()
    }

    /// 芯を割った時の報酬。
    pub fn prize(&self, of: &Seed) -> f64 {
        [180.0, 330.0, 620.0][of.size] * self.value(of)
    }

    /// 今の砲で、この星の芯が割れるまでのおよその秒数。
    pub fn eta(&self, p: &Planet) -> f64 {
        let (beam, bomb) = p.of.kind.weakness();
        let hard = p.of.hard();
        let crust = (p.radius as f32 - super::planet::core_radius(p.of.size)) * hard;
        let per_beam = BEAM * beam * self.force();
        let per_bomb = BLAST * bomb * self.force() / FUSE;
        let (beams, bombs) = (self.count(Gun::Beam) as f32, self.count(Gun::Bomb) as f32);
        // 殻に道を開ける時間と、芯を削る時間。
        // 爆弾は、飛ぶ間と、もう何も無い所まで届く爆風のぶんだけ見かけより遅い。
        let reach = crust * 9.0 / (per_beam * beams + per_bomb * bombs * 7.0);
        let core = p.core as f32 / (per_beam * beams + per_bomb * bombs * 20.5 * ON_CORE);
        (reach + core) as f64
    }

    // ── 向き ─────────────────────────────────────────────

    pub fn spin(&self) -> f32 {
        (self.time * SPIN % std::f64::consts::TAU) as f32
    }

    /// 砲台の位置 (画面と一緒の座標、星の中心が原点)。
    pub fn gun_at(&self, k: usize) -> (f32, f32) {
        let a = self.spin() + self.posts[k];
        (a.cos() * RING, a.sin() * RING)
    }

    /// 砲が着く場所 (星と一緒に回る角度)。芯を撃つ間は環に等しく散り、
    /// どこかを狙うと、そちら側へ寄り集まる。
    fn post(&self, k: usize) -> f32 {
        let n = self.guns.len() as f32;
        match self.aim {
            Some((x, y)) if x.hypot(y) > 3.0 => y.atan2(x) + (k as f32 - (n - 1.0) / 2.0) * FAN,
            _ => k as f32 * TAU / n,
        }
    }

    /// 砲を持ち場へ滑らせる。
    fn slide(&mut self, secs: f32) {
        for k in 0..self.guns.len() {
            let gap = (self.post(k) - self.posts[k] + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
            self.posts[k] += gap.clamp(-SLIDE * secs, SLIDE * secs);
        }
    }

    /// 画面の座標を、星と一緒に回る座標へ。
    pub fn to_planet(&self, (x, y): (f32, f32)) -> (f32, f32) {
        turn((x, y), -self.spin())
    }

    pub fn to_screen(&self, p: (f32, f32)) -> (f32, f32) {
        turn(p, self.spin())
    }

    /// 環ごとの縮み。面が狭い時だけ、環が収まるまで縮める。
    pub fn zoom(&self) -> f32 {
        let (cx, cy) = self.center();
        (cx.min(cy) / (RING + 1.0)).min(1.0)
    }

    pub fn strip(&self) -> f32 {
        STRIP.min(self.view.get().1 * STRIP_SHARE)
    }

    /// 候補の星の、低い画面での縮み。
    pub fn squeeze(&self) -> f32 {
        self.strip() / STRIP
    }

    /// 星の中心 (面の座標)。
    pub fn center(&self) -> (f32, f32) {
        let (w, h) = self.view.get();
        (w / 2.0, (h - self.strip()) / 2.0)
    }

    /// 候補の星の中心 (面の座標)。
    pub fn slot(&self, k: usize) -> (f32, f32) {
        let (w, h) = self.view.get();
        let wide = w.min(150.0);
        ((w - wide) / 2.0 + wide * [0.15, 0.44, 0.79][k], h - self.strip() / 2.0 - 3.0 * self.squeeze())
    }

    // ── 進める ───────────────────────────────────────────

    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        self.time += STEP as f64;
        self.touch(touch);
        if self.arrive > 0.0 {
            self.sparks.fill(None);
            self.arrive = (self.arrive - STEP).max(0.0);
        } else {
            self.fire(STEP);
        }
        self.fly();
        self.drift();
        self.quake = (self.quake - STEP * 1.6).max(0.0);
        self.flash = (self.flash - STEP * 1.4).max(0.0);
        self.booms.iter_mut().for_each(|b| b.2 -= STEP * 4.0);
        self.booms.retain(|b| b.2 > 0.0);
        if self.clock.is_multiple_of(30) {
            self.shown = self.coins;
        }
        if self.clock.is_multiple_of(60) {
            self.rate = self.rate * 0.85 + self.earned * 0.15;
            self.earned = 0.0;
        }
        if let Some(h) = &mut self.haul {
            h.age += 1;
            if h.age > 420 || (touch.pressed && h.age > 40) {
                self.haul = None;
            }
        }
    }

    fn touch(&mut self, touch: Touch) {
        if !touch.down && !touch.pressed {
            return;
        }
        let (w, h) = self.view.get();
        let at = (touch.x * w, touch.y * h);
        let (cx, cy) = self.center();
        let z = self.zoom();
        let (x, y) = ((at.0 - cx) / z, (at.1 - cy) / z);
        let (far, edge) = (x.hypot(y), self.planet.radius as f32);
        if touch.pressed {
            self.grip = if at.1 > h - self.strip() {
                Grip::Strip
            } else if far <= edge + 3.0 {
                Grip::Planet
            } else {
                Grip::Sky
            };
            match self.grip {
                Grip::Strip => {
                    let near = |k: &usize| (self.slot(*k).0 - at.0).abs();
                    self.pick((0..3).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0));
                }
                // 星の外を押したら、狙いを外して芯へ戻す。
                Grip::Sky => {
                    self.aim = None;
                    sound::play(sound::CLICK);
                }
                Grip::Planet => sound::play(sound::CLICK),
            }
        }
        if self.grip == Grip::Planet && self.arrive <= 0.0 {
            let k = (edge * 0.96 / far.max(0.1)).min(1.0);
            self.aim = Some(self.snap(self.to_planet((x * k, y * k))));
            self.aimed = true;
        }
    }

    /// 狙いを点の真ん中へ寄せる。角を狙うと光線がすり抜けて、いつまでも掘り終わらない。
    /// 欠けた所を押したら、一番近い残りを狙う。
    fn snap(&self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.planet.solid(x, y) {
            return (x.round(), y.round());
        }
        let near = |p: &(f32, f32)| (p.0 - x).hypot(p.1 - y);
        let left = (0..self.planet.dots.len()).filter(|&i| self.planet.dots[i] != Dot::Empty).map(|i| self.planet.at(i));
        left.min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or((0.0, 0.0))
    }

    pub fn pick(&mut self, k: usize) {
        self.picked = k;
        sound::play(sound::SELECT);
    }

    /// 全部の砲を `secs` 秒ぶん撃つ。
    fn fire(&mut self, secs: f32) {
        self.retarget();
        self.slide(secs);
        let to = self.to_screen(self.aim.unwrap_or((0.0, 0.0)));
        for k in 0..self.guns.len() {
            // 光線の行き先を調べるのは一番重いので、砲ごとに順番に、まとめて撃つ。
            let turns = if secs > STEP * 1.5 { 1 } else { BEAM_EVERY };
            let beam = self.guns[k] == Gun::Beam;
            if beam && !(self.clock + k as u32).is_multiple_of(turns) {
                continue;
            }
            let from = self.gun_at(k);
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let d = dx.hypot(dy).max(0.01);
            let dir = (dx / d, dy / d);
            match self.guns[k] {
                Gun::Beam => {
                    let harm = BEAM * self.force() * secs * turns as f32 / 3.0;
                    for side in [0.0, 1.0, -1.0] {
                        let start = (from.0 - dir.1 * side, from.1 + dir.0 * side);
                        let hit = self.burn(start, dir, harm);
                        if side == 0.0 {
                            self.sparks[k] = hit;
                        }
                        // 割れた勢いで、着いたばかりの次の星まで削らない。
                        if self.arrive > 0.0 {
                            return;
                        }
                    }
                }
                Gun::Bomb => {
                    self.fuses[k] -= secs;
                    let shots = (-self.fuses[k] / FUSE).floor() + 1.0;
                    if self.fuses[k] <= 0.0 {
                        self.fuses[k] += shots * FUSE;
                        if secs > STEP * 1.5 {
                            // 粗い刻みでは、溜まった弾を2発にまとめる。
                            let salvo = shots.min(2.0);
                            (0..salvo as u32).for_each(|_| self.lob(from, dir, shots / salvo));
                        } else {
                            self.shells.push(Shell { x: from.0, y: from.1, vx: dir.0 * SHELL_SPEED, vy: dir.1 * SHELL_SPEED, life: 2.4 });
                        }
                    }
                }
            }
            if self.arrive > 0.0 {
                return;
            }
        }
    }

    /// 狙った所を掘り終えたら、近くに残る宝石へ。無ければ芯へ戻る。
    fn retarget(&mut self) {
        let Some((x, y)) = self.aim else { return };
        if self.planet.solid(x, y) {
            return;
        }
        let gems = (0..self.planet.dots.len()).filter(|&i| self.planet.dots[i] == Dot::Ore).map(|i| self.planet.at(i));
        self.aim = gems.map(|p| ((p.0 - x).hypot(p.1 - y), p)).filter(|&(d, _)| d <= FOLLOW).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p)| p);
    }

    /// 光線。当たった点を焼き切り、余った力はその奥へ通る。
    fn burn(&mut self, from: (f32, f32), dir: (f32, f32), mut harm: f32) -> Option<(f32, f32)> {
        let (p, d) = (self.to_planet(from), self.to_planet(dir));
        let effect = self.planet.of.kind.weakness().0;
        let mut first = None;
        // 環から星の縁までは何も無いので飛ばす。
        let reach = self.planet.radius as f32 + 2.0;
        for s in (RING - reach) as i32..(RING + reach) as i32 {
            let (x, y) = (p.0 + d.0 * s as f32, p.1 + d.1 * s as f32);
            let Some(i) = self.planet.index(x.round() as i32, y.round() as i32) else { continue };
            if self.planet.dots[i] == Dot::Empty {
                continue;
            }
            first = first.or(Some((from.0 + dir.0 * s as f32, from.1 + dir.1 * s as f32)));
            if self.planet.dots[i] == Dot::Core {
                self.hurt_core(harm * effect);
                break;
            }
            let need = self.planet.hp[i] / effect;
            if harm < need {
                self.planet.hp[i] -= harm * effect;
                break;
            }
            harm -= need;
            self.chip(i, dir);
        }
        first
    }

    /// 留守の爆弾。飛ぶ間を省いて、当たる所で破裂させる。
    fn lob(&mut self, from: (f32, f32), dir: (f32, f32), shots: f32) {
        // 1発目で割れた時の残りは、流れてくる途中の次の星へ当てない。
        if self.arrive > 0.0 {
            return;
        }
        for s in 0..(RING * 2.0) as i32 {
            let at = (from.0 + dir.0 * s as f32, from.1 + dir.1 * s as f32);
            let p = self.to_planet(at);
            if self.planet.solid(p.0, p.1) {
                self.blast(p, shots);
                return;
            }
        }
    }

    fn fly(&mut self) {
        let mut k = 0;
        while k < self.shells.len() {
            let s = &mut self.shells[k];
            (s.x, s.y, s.life) = (s.x + s.vx * STEP, s.y + s.vy * STEP, s.life - STEP);
            let (at, spent) = ((s.x, s.y), s.life <= 0.0);
            let p = self.to_planet(at);
            if self.arrive <= 0.0 && self.planet.solid(p.0, p.1) {
                self.shells.swap_remove(k);
                self.booms.push((at.0, at.1, 1.0));
                self.blast(p, 1.0);
                self.quake = self.quake.max(0.12);
                if !self.quiet && self.clock.is_multiple_of(3) {
                    sound::play(sound::DRILL);
                }
            } else if spent {
                self.shells.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }

    fn blast(&mut self, (x, y): (f32, f32), shots: f32) {
        let harm = shots * BLAST * self.force() * self.planet.of.kind.weakness().1;
        let r = BLAST_R.ceil() as i32;
        let (cx, cy) = (x.round() as i32, y.round() as i32);
        let mut on_core = 0.0;
        for dy in -r..=r {
            for dx in -r..=r {
                let d = (dx as f32).hypot(dy as f32);
                let Some(i) = self.planet.index(cx + dx, cy + dy).filter(|_| d <= BLAST_R) else { continue };
                let here = harm * (1.0 - d / BLAST_R * 0.5);
                match self.planet.dots[i] {
                    Dot::Empty => {}
                    Dot::Core => on_core += here * ON_CORE,
                    _ if self.planet.hp[i] <= here => {
                        let away = (dx as f32 + x, dy as f32 + y);
                        let far = away.0.hypot(away.1).max(0.1);
                        self.chip(i, self.to_screen((-away.0 / far, -away.1 / far)));
                    }
                    _ => self.planet.hp[i] -= here,
                }
            }
        }
        if on_core > 0.0 {
            self.hurt_core(on_core);
        }
    }

    fn earn(&mut self, coins: f64) {
        self.coins += coins;
        self.earned += coins;
    }

    /// 1点を欠く。欠片は来た方へ跳ねて、環へ吸い込まれる。
    fn chip(&mut self, i: usize, dir: (f32, f32)) {
        let ore = self.planet.dots[i] == Dot::Ore;
        let worth = if ore { 9.0 } else { 0.12 };
        self.earn(worth * self.value(&self.planet.of));
        let color = self.planet.of.kind.colors()[if ore { 2 } else { 0 }];
        let at = self.to_screen(self.planet.at(i));
        self.planet.dots[i] = Dot::Empty;
        if self.quiet || self.chips.len() > 180 {
            return;
        }
        if ore && self.clock.is_multiple_of(2) {
            sound::play(sound::EMBER);
        }
        let speed = self.rng.range(8.0, 22.0);
        let bend = self.rng.range(-0.9, 0.9);
        let (dx, dy) = turn((-dir.0, -dir.1), bend);
        self.chips.push(Chip { x: at.0, y: at.1, vx: dx * speed, vy: dy * speed, life: 1.0, color, drawn: true });
    }

    fn hurt_core(&mut self, harm: f32) {
        if self.arrive > 0.0 {
            return;
        }
        let harm = harm as f64;
        // 報酬の一部は、芯を削っている間に少しずつ入る。割れるまで数字が止まっていると、
        // 最初の星で何も起きていないように見える。
        let bite = harm.min(self.planet.core) / self.planet.core_max;
        self.earn(self.prize(&self.planet.of) * TRICKLE * bite);
        self.planet.core -= harm;
        if self.planet.core <= 0.0 {
            self.shatter();
        }
    }

    /// 芯が割れた。残りの殻は散り、選んでおいた星がすぐ流れてくる。
    fn shatter(&mut self) {
        let of = self.planet.of;
        let prize = self.prize(&of) * (1.0 - TRICKLE);
        self.earn(prize);
        if !self.quiet {
            let colors = of.kind.colors();
            for i in 0..self.planet.dots.len() {
                let dot = self.planet.dots[i];
                if dot == Dot::Empty || !self.rng.below([1, 2, 4][of.size]).eq(&0) {
                    continue;
                }
                let (x, y) = self.to_screen(self.planet.at(i));
                let far = x.hypot(y).max(1.0);
                let speed = self.rng.range(14.0, 60.0);
                let color = colors[match dot { Dot::Crust | Dot::Empty => 0, Dot::Deep => 1, Dot::Ore => 2, Dot::Core => 3 }];
                self.chips.push(Chip { x, y, vx: x / far * speed, vy: y / far * speed, life: self.rng.range(0.7, 1.5), color, drawn: dot == Dot::Core || dot == Dot::Ore });
            }
            (self.quake, self.flash) = (1.0, 1.0);
            sound::play(sound::VICTORY);
        }
        self.stars.add(Star { kind: of.kind, size: of.size });
        self.shells.clear();
        self.aim = None;
        (self.arrive, self.came) = (ARRIVE, self.picked);
        let fresh = self.draw(self.picked);
        self.planet = std::mem::replace(&mut self.next[self.picked], fresh);
        // 待っている候補も、夜空がにぎわうのに合わせて固く、豊かになる。
        let tier = self.tier();
        for p in self.next.iter_mut().filter(|p| p.of.tier != tier) {
            *p = Planet::new(Seed { tier, ..p.of });
        }
    }

    /// 候補を1つ引く。選ばなかった候補は、選ばれるまで待っている。
    fn draw(&mut self, size: usize) -> Planet {
        let open: Vec<Kind> = Kind::ALL.into_iter().filter(|k| self.stars.len() >= k.opens_at() as u64).collect();
        // 開いたばかりの種類は、すぐに会える。
        let newest = *open.last().unwrap_or(&Kind::Rock);
        let seen = self.stars.has(newest) || self.next.iter().any(|p| p.of.kind == newest);
        let kind = if seen { open[self.rng.below(open.len())] } else { newest };
        Planet::new(Seed { kind, size, tier: self.tier(), seed: self.rng.roll() })
    }

    fn drift(&mut self) {
        for c in &mut self.chips {
            if c.drawn {
                // 環の一番近い所へ引かれる。
                let far = c.x.hypot(c.y).max(0.1);
                let pull = (RING - far) * 3.4;
                c.vx = c.vx * 0.965 + c.x / far * pull * STEP * 3.0;
                c.vy = c.vy * 0.965 + c.y / far * pull * STEP * 3.0;
            }
            (c.x, c.y) = (c.x + c.vx * STEP, c.y + c.vy * STEP);
            c.life -= STEP * if c.drawn { 0.75 } else { 0.9 };
        }
        self.chips.retain(|c| c.life > 0.0 && (!c.drawn || c.x.hypot(c.y) < RING - 0.6 || c.life > 1.0));
    }

    /// `secs` 秒の留守。見ている時と同じ砲と同じ星を、粗い刻みで進める。
    pub fn away(&mut self, secs: f64) {
        let secs = secs.clamp(0.0, MAX_AWAY);
        let (coins, stars) = (self.coins, self.stars.len());
        let dt = (secs / AWAY_STEPS).max(0.25);
        self.quiet = true;
        self.shells.clear();
        let mut left = secs;
        while left > 0.0 {
            // 次の星が流れてくる間は撃てない。その長さだけを切り出して、刻みの残りを無駄にしない。
            let waiting = self.arrive > 0.0;
            let now = if waiting { (self.arrive as f64).min(left) } else { dt.min(left) };
            left -= now;
            self.time += now;
            if waiting {
                self.arrive = if left > 0.0 { 0.0 } else { self.arrive - now as f32 };
            } else {
                self.fire(now as f32);
            }
        }
        self.quiet = false;
        self.sparks.fill(None);
        self.rate = (self.coins - coins) / secs.max(1.0);
        self.earned = self.rate;
        if secs >= HAUL_FROM {
            self.haul = Some(Haul { secs, coins: self.coins - coins, stars: self.stars.len() - stars, age: 0 });
        }
    }

    // ── 決める ────────────────────────────────────────────

    pub fn buy(&mut self, what: Buy) -> bool {
        let Some(cost) = self.cost(what).filter(|&c| c <= self.coins) else { return false };
        let gun = if what == Buy::Beam { Gun::Beam } else { Gun::Bomb };
        match what {
            Buy::Power => self.power += 1,
            _ if self.full() => {
                let Some(k) = self.guns.iter().position(|&g| g != gun) else { return false };
                self.guns[k] = gun;
                self.sparks[k] = None;
            }
            _ => self.guns.push(gun),
        }
        self.coins -= cost;
        self.shown = self.coins;
        true
    }
}

pub fn turn((x, y): (f32, f32), a: f32) -> (f32, f32) {
    let (s, c) = a.sin_cos();
    (x * c - y * s, x * s + y * c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut State, secs: f32) {
        for _ in 0..(secs * 60.0) as u32 {
            s.step(Touch::default());
        }
    }

    #[test]
    fn the_first_planet_breaks_within_two_minutes_and_the_next_one_follows_at_once() {
        let mut s = State::new(3);
        let mut secs = 0;
        while s.stars.is_empty() {
            run(&mut s, 1.0);
            secs += 1;
            assert!(secs < 120, "最初の星が割れない");
        }
        assert!(secs > 25, "{secs}秒では、割れる手応えが無い");
        run(&mut s, 3.0);
        assert!(s.sparks.iter().any(|x| x.is_some()), "次の星をもう撃っている");
    }

    /// 狙い方をまだ知らない人でも、30秒ほどで最初の買い物ができる。
    #[test]
    fn the_first_purchase_comes_quickly_even_without_aiming() {
        for seed in 0..8 {
            let mut s = State::new(seed);
            run(&mut s, 35.0);
            assert!(s.cost(Buy::Bomb).is_some_and(|c| c <= s.coins), "種{seed}: 35秒で{:.0}", s.coins);
        }
    }

    #[test]
    fn leaving_does_what_watching_would_have() {
        let (mut seen, mut gone) = (State::new(5), State::new(5));
        for s in [&mut seen, &mut gone] {
            s.guns = vec![Gun::Beam, Gun::Bomb, Gun::Bomb];
        }
        run(&mut seen, 1_200.0);
        gone.away(1_200.0);
        let k = seen.coins / gone.coins;
        assert!((0.8..1.25).contains(&k), "眺めた{:.0} / 留守{:.0}", seen.coins, gone.coins);
        assert!(seen.stars.len().abs_diff(gone.stars.len()) <= 2, "{} / {}", seen.stars.len(), gone.stars.len());
    }

    #[test]
    fn aiming_at_a_vein_follows_it_and_then_returns_to_the_core() {
        let mut s = State::new(3);
        let vein = (0..s.planet.dots.len()).find(|&i| s.planet.dots[i] == Dot::Ore).unwrap();
        s.aim = Some(s.planet.at(vein));
        let before = s.planet.dots.iter().filter(|&&d| d == Dot::Ore).count();
        let mut n = 0;
        while s.aim.is_some() && n < 60 * 180 {
            s.step(Touch::default());
            n += 1;
        }
        assert!(s.aim.is_none() && s.stars.is_empty(), "星が割れる前に、芯へ戻る");
        assert!(s.planet.dots.iter().filter(|&&d| d == Dot::Ore).count() < before);
    }

    #[test]
    fn a_press_keeps_doing_what_it_started_as_until_the_finger_lifts() {
        let mut s = State::new(3);
        let (w, h) = s.view.get();
        let press = |x: f32, y: f32, pressed: bool| Touch { x: x / w, y: y / h, down: true, pressed, released: false };
        let (c, slot) = (s.center(), s.slot(2));
        s.step(press(c.0 + 9.0, c.1, true));
        let aim = s.aim;
        assert!(aim.is_some());
        s.step(press(slot.0, slot.1, true));
        s.step(press(c.0 - 9.0, c.1, false));
        assert_eq!((s.picked, s.aim), (2, aim), "候補を選んだ指が滑っても、狙いは動かない");
        s.step(press(c.0 + 9.0, c.1, true));
        s.step(press(slot.0, slot.1, false));
        assert!(s.picked == 2 && s.aim.is_some(), "狙ったまま星の外へ出ても、縁を狙い続ける");
        s.step(press(1.0, 1.0, true));
        assert!(s.aim.is_none());
    }

    #[test]
    fn pressing_a_hole_aims_at_the_nearest_thing_left() {
        let mut s = State::new(3);
        for i in 0..s.planet.dots.len() {
            if s.planet.at(i).0 > 7.0 {
                s.planet.dots[i] = Dot::Empty;
            }
        }
        let ((w, h), c) = (s.view.get(), s.center());
        s.step(Touch { x: (c.0 + 15.0) / w, y: c.1 / h, down: true, pressed: true, released: false });
        assert!(s.aim.is_some_and(|a| s.planet.solid(a.0, a.1) && a.0 > 5.0), "{:?}", s.aim);
    }

    #[test]
    fn a_planet_arrives_whole() {
        for seed in 0..12 {
            let mut s = State::new(seed);
            (s.guns, s.power) = (vec![Gun::Beam; 8], 25);
            while s.stars.is_empty() {
                s.step(Touch::default());
            }
            assert_eq!(s.planet.dots, Planet::new(s.planet.of).dots);
        }
    }

    #[test]
    fn a_full_ring_trades_one_gun_for_the_other_for_free() {
        let mut s = State::new(3);
        s.coins = 1e12;
        while !s.full() {
            assert!(s.buy(Buy::Beam));
        }
        assert_eq!(s.cost(Buy::Beam), None);
        run(&mut s, 0.5);
        let coins = s.coins;
        assert!(s.buy(Buy::Bomb));
        assert_eq!((s.count(Gun::Beam), s.count(Gun::Bomb), s.coins), (SOCKETS - 1, 1, coins));
        assert!(s.guns.iter().zip(&s.sparks).all(|(g, x)| *g == Gun::Beam || x.is_none()));
    }
    /// 光線1発の傷が芯のごく一部でも、眺めている間に芯が減る。
    #[test]
    fn a_huge_core_still_wears_down_while_watching() {
        let mut s = State::new(3);
        (s.guns, s.power) = (vec![Gun::Beam; 8], 61);
        s.planet = Planet::new(Seed { kind: Kind::Rock, size: 2, tier: 80, seed: 9 });
        // 殻は先に掘り終えておく。
        s.planet.dots.iter_mut().filter(|d| **d != Dot::Core).for_each(|d| *d = Dot::Empty);
        let share = |s: &State| 1.0 - s.planet.core / s.planet.core_max;
        run(&mut s, 600.0);
        let seen = share(&s);
        s.away(600.0);
        let gone = share(&s) - seen;
        assert!(seen > 0.0 && (0.8..1.25).contains(&(seen / gone)), "眺めた{seen:e} / 留守{gone:e}");
    }

    #[test]
    fn a_long_absence_never_digs_the_planet_that_is_still_arriving() {
        for seed in 0..12 {
            let mut s = State::new(seed);
            (s.guns, s.power) = (vec![Gun::Bomb; 8], 12);
            while s.stars.is_empty() {
                s.fire(3.0);
            }
            assert_eq!(s.planet.dots, Planet::new(s.planet.of).dots);
        }
    }

    #[test]
    fn every_aim_is_dug_out_sooner_or_later() {
        let mut s = State::new(3);
        for k in 0..60 {
            s.planet = Planet::new(Seed { kind: Kind::Rock, size: 0, tier: 0, seed: k + 1 });
            s.planet.core = f64::MAX;
            let (a, r) = (k as f32 * 2.4, 6.0 + (k % 12) as f32);
            let at = s.snap((a.cos() * r, a.sin() * r));
            s.aim = Some(at);
            let mut n = 0;
            while s.planet.solid(at.0, at.1) {
                s.step(Touch::default());
                n += 1;
                assert!(n < 60 * 120, "{at:?} を掘り終えない");
            }
        }
    }

    /// 候補の下に出す長さは、選ぶ手がかりになるくらい当たる。
    #[test]
    fn the_estimate_is_close_for_either_gun() {
        for (guns, power) in [(vec![Gun::Beam; 2], 2), (vec![Gun::Bomb; 2], 2), (vec![Gun::Beam, Gun::Beam, Gun::Bomb, Gun::Bomb], 4)] {
            for size in 0..2 {
                let mut ratio: Vec<f64> = (0..5).map(|k| {
                    let mut s = State::new(40 + k);
                    (s.guns, s.power) = (guns.clone(), power + size as u32 * 9);
                    s.planet = Planet::new(Seed { kind: Kind::Rock, size, tier: 0, seed: 70 + k });
                    let told = s.eta(&s.planet);
                    while s.stars.is_empty() {
                        s.step(Touch::default());
                    }
                    s.time / told
                }).collect();
                ratio.sort_by(f64::total_cmp);
                eprintln!("{guns:?} 大きさ{size}: 実際は見積もりの{:.2}倍", ratio[2]);
                assert!((0.8..1.25).contains(&ratio[2]), "{guns:?} 大きさ{size}: {ratio:?}");
            }
        }
    }
}
