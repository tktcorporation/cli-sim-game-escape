//! 花火 — ルール。空に浮かぶ玉の1つにだけ火をつけ、連鎖でいくつ咲かせるか。
//!
//! 玉は種類ごとに火の広がり方が違い、ゆっくり漂っている。判断は2つ。どの玉に
//! いつ火をつけるかと、夜のあいだに次の空へ何を仕込むか。

use std::cell::Cell;
use std::f32::consts::TAU;

use crate::games::proto::{Rng, Touch};
use crate::sound;

/// 空の広さ。画面へは縦横比を保って引き伸ばす。
pub const SKY_W: f32 = 100.0;
pub const SKY_H: f32 = 130.0;
/// 指からこの範囲にある玉を選べる。
const PICK_RADIUS: f32 = 15.0;
/// 火が移ってから開くまで。連鎖の順番が目で追える長さにする。
const FUSE_STEPS: u32 = 7;
/// 咲いた花が消えるまで (見た目)。
pub const BLOOM_STEPS: u32 = 84;
const RESULT_STEPS: u32 = 90;
const LIVES: u32 = 3;
/// この夜を咲かせきったら終わり。仕込みが溜まると何をつけても全部咲くようになり、
/// 選ぶ意味が消えるので、その手前で締める。
pub const LAST_NIGHT: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Kiku,
    Botan,
    Yanagi,
    Senrin,
    Hachi,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Kiku, Kind::Botan, Kind::Yanagi, Kind::Senrin, Kind::Hachi];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Kiku => "菊",
            Kind::Botan => "牡丹",
            Kind::Yanagi => "柳",
            Kind::Senrin => "千輪",
            Kind::Hachi => "蜂",
        }
    }

    /// 火の広がり方をひとことで。
    pub fn trait_text(self) -> &'static str {
        match self {
            Kind::Kiku => "広く開く",
            Kind::Botan => "長く残る",
            Kind::Yanagi => "下へ垂れる",
            Kind::Senrin => "後から4つ",
            Kind::Hachi => "遠くへ3筋",
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Kind::Kiku => 16.5,
            Kind::Botan => 12.5,
            Kind::Yanagi => 11.0,
            Kind::Senrin => 8.0,
            Kind::Hachi => 5.0,
        }
    }
}

/// 千輪の子が開く位置と半径 (親の半径を 1 とする)。
pub const SENRIN_OFFSET: f32 = 1.75;
pub const SENRIN_CHILD: f32 = 1.05;
pub const SENRIN_DELAY: u32 = 30;
/// 柳が垂れる長さと、蜂が飛ぶ距離 (半径を 1 とする)。
pub const YANAGI_FALL: f32 = 2.5;
pub const HACHI_REACH: f32 = 6.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flame {
    Waiting,
    /// 火が移った。残りステップで開く。
    Lit(u32),
    Spent,
}

#[derive(Clone, Debug)]
pub struct Shell {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub kind: Kind,
    /// 蜂の飛ぶ向き。玉の印として見えている。
    pub angle: f32,
    pub flame: Flame,
}

#[derive(Clone, Debug)]
pub struct Bloom {
    pub x: f32,
    pub y: f32,
    pub kind: Kind,
    pub angle: f32,
    pub r: f32,
    pub age: u32,
    /// 何番目に開いたか。
    pub order: u32,
}

impl Bloom {
    /// 今、火が届いている円たち (x, y, 半径)。
    pub fn fire(&self) -> Vec<(f32, f32, f32)> {
        let grow = |age: u32, over: f32| (age as f32 / over).min(1.0);
        let t = self.age;
        match self.kind {
            Kind::Kiku if t <= 40 => vec![(self.x, self.y, self.r * grow(t, 14.0))],
            Kind::Botan if t <= BLOOM_STEPS => vec![(self.x, self.y, self.r * grow(t, 18.0))],
            Kind::Yanagi if t <= 66 => {
                vec![(self.x, self.y + self.r * YANAGI_FALL * grow(t.saturating_sub(10), 56.0).powf(1.3), self.r * grow(t, 14.0))]
            }
            Kind::Senrin => {
                let mut out = Vec::new();
                if t <= 26 {
                    out.push((self.x, self.y, self.r * grow(t, 12.0)));
                }
                if (SENRIN_DELAY..=SENRIN_DELAY + 34).contains(&t) {
                    let r = self.r * SENRIN_CHILD * grow(t - SENRIN_DELAY, 12.0);
                    out.extend(senrin_children(self.x, self.y, self.r).map(|(x, y)| (x, y, r)));
                }
                out
            }
            Kind::Hachi if t <= 44 => {
                let far = self.r * HACHI_REACH * grow(t, 40.0);
                hachi_angles(self.angle).map(|a| (self.x + a.cos() * far, self.y + a.sin() * far, self.r)).to_vec()
            }
            _ => Vec::new(),
        }
    }
}

pub fn senrin_children(x: f32, y: f32, r: f32) -> [(f32, f32); 4] {
    [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].map(|(dx, dy)| (x + dx * r * SENRIN_OFFSET, y + dy * r * SENRIN_OFFSET))
}

pub fn hachi_angles(angle: f32) -> [f32; 3] {
    [0.0, 1.0, 2.0].map(|i| angle + i * TAU / 3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// 玉を3つ足す。
    Add(Kind),
    /// その種類の広がりを増やす。
    Grow(Kind),
    /// 火をもう1つ。
    Spark,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// 火をつける玉を選んでいる。
    Aim,
    Burning,
    Result { won: bool, left: u32 },
    Draft([Offer; 3]),
    Over(u32),
}

#[derive(Clone)]
pub struct State {
    pub phase: Phase,
    pub night: u32,
    pub best: u32,
    pub record: bool,
    pub lives: u32,
    pub counts: [u32; 5],
    pub grown: [u32; 5],
    /// 1夜に使える火の数と、残り。
    pub sparks_max: u32,
    pub sparks: u32,
    pub shells: Vec<Shell>,
    pub blooms: Vec<Bloom>,
    pub chain: u32,
    pub goal: u32,
    pub picked: Option<usize>,
    /// 指の位置 (空の座標)。
    pub finger: Option<(f32, f32)>,
    pub clock: u32,
    pub first_touch: bool,
    /// 画面の点 → 空の座標への変換 (左端, 上端, 倍率) と面の大きさ。描画側が決める。
    pub view: Cell<View>,
    rng: Rng,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub left: f32,
    pub top: f32,
    pub scale: f32,
    pub w: f32,
    pub h: f32,
}

impl State {
    pub fn new(seed: u32, best: u32) -> Self {
        let view = View { left: 0.0, top: 0.0, scale: 1.0, w: SKY_W, h: SKY_H };
        let mut s = Self {
            phase: Phase::Aim,
            night: 1,
            best,
            record: false,
            lives: LIVES,
            counts: [0; 5],
            grown: [0; 5],
            sparks_max: 1,
            sparks: 1,
            shells: Vec::new(),
            blooms: Vec::new(),
            chain: 0,
            goal: 0,
            picked: None,
            finger: None,
            clock: 0,
            first_touch: true,
            view: Cell::new(view),
            rng: Rng::new(seed),
        };
        s.restart();
        s
    }

    pub fn restart(&mut self) {
        (self.night, self.lives, self.record) = (1, LIVES, false);
        self.counts = [14, 5, 5, 0, 0];
        self.grown = [0; 5];
        self.sparks_max = 1;
        self.open_night();
    }

    /// 最後の夜を咲かせきって終わったか。
    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Over(_)) && self.lives > 0
    }

    pub fn shell_count(&self) -> u32 {
        self.counts.iter().sum()
    }

    /// 夜が進むほど、空の玉のうち咲かせるべき割合が上がる。
    fn goal_for(&self) -> u32 {
        let share = 0.30 + 0.055 * (self.night - 1) as f32;
        ((self.shell_count() as f32 * share).round() as u32).clamp(3, self.shell_count())
    }

    fn open_night(&mut self) {
        self.phase = Phase::Aim;
        self.blooms.clear();
        self.chain = 0;
        self.sparks = self.sparks_max;
        self.goal = self.goal_for();
        self.picked = None;
        self.finger = None;
        self.shells.clear();
        for kind in Kind::ALL {
            for _ in 0..self.counts[kind as usize] {
                let shell = self.place(kind);
                self.shells.push(shell);
            }
        }
    }

    /// 玉同士が重ならない所を探して浮かべる。
    fn place(&mut self, kind: Kind) -> Shell {
        let mut best = (0.0, 50.0, 50.0);
        for _ in 0..7 {
            let (x, y) = (self.rng.range(7.0, SKY_W - 7.0), self.rng.range(9.0, SKY_H - 9.0));
            let gap = self.shells.iter().map(|s| (s.x - x).hypot(s.y - y)).fold(99.0, f32::min);
            if gap > best.0 {
                best = (gap, x, y);
            }
            if gap > 9.0 {
                break;
            }
        }
        let (a, speed) = (self.rng.range(0.0, TAU), self.rng.range(0.045, 0.10));
        Shell { x: best.1, y: best.2, vx: a.cos() * speed, vy: a.sin() * speed, kind, angle: self.rng.range(0.0, TAU), flame: Flame::Waiting }
    }

    /// その玉に火をつけたら火が届く所 (円の集まり)。選ぶ時の下見に使う。
    pub fn preview(&self, i: usize) -> Vec<(f32, f32, f32)> {
        let s = &self.shells[i];
        let mut b = Bloom { x: s.x, y: s.y, kind: s.kind, angle: s.angle, r: self.reach(s.kind), age: 0, order: 0 };
        let ages: &[u32] = match s.kind {
            Kind::Kiku | Kind::Botan => &[20],
            Kind::Yanagi => &[14, 30, 40, 48, 56, 66],
            Kind::Senrin => &[14, 46],
            Kind::Hachi => &[0, 5, 10, 15, 20, 25, 30, 35, 40],
        };
        ages.iter()
            .flat_map(|&age| {
                b.age = age;
                b.fire()
            })
            .collect()
    }

    pub fn reach(&self, kind: Kind) -> f32 {
        kind.radius() * (1.0 + 0.16 * self.grown[kind as usize] as f32)
    }

    // ── 操作 ──────────────────────────────────────────────

    pub fn step(&mut self, touch: Touch) {
        if self.phase == Phase::Aim {
            let v = self.view.get();
            let at = ((touch.x * v.w - v.left) / v.scale, (touch.y * v.h - v.top) / v.scale);
            if touch.pressed || touch.down {
                self.finger = Some(at);
                self.first_touch = false;
            }
            self.picked = self.finger.and_then(|p| self.nearest(p));
            if touch.released {
                if let Some(i) = self.picked {
                    self.ignite(i);
                }
                self.finger = None;
            }
        }
        self.advance();
    }

    fn nearest(&self, (x, y): (f32, f32)) -> Option<usize> {
        self.shells
            .iter()
            .enumerate()
            .filter(|(_, s)| s.flame == Flame::Waiting)
            .map(|(i, s)| ((s.x - x).hypot(s.y - y), i))
            .filter(|&(d, _)| d < PICK_RADIUS)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    pub fn ignite(&mut self, index: usize) -> bool {
        if self.phase != Phase::Aim || self.sparks == 0 || self.shells[index].flame != Flame::Waiting {
            return false;
        }
        self.sparks -= 1;
        self.shells[index].flame = Flame::Lit(FUSE_STEPS);
        self.picked = None;
        self.phase = Phase::Burning;
        sound::play(sound::SELECT);
        true
    }

    pub fn choose(&mut self, i: usize) -> bool {
        let Phase::Draft(offers) = &self.phase else { return false };
        let Some(&offer) = offers.get(i) else { return false };
        match offer {
            Offer::Add(kind) => self.counts[kind as usize] += 3,
            Offer::Grow(kind) => self.grown[kind as usize] += 1,
            Offer::Spark => self.sparks_max += 1,
        }
        self.night += 1;
        self.open_night();
        true
    }

    /// 1/60 秒進める。
    pub fn advance(&mut self) {
        self.clock += 1;
        for s in self.shells.iter_mut().filter(|s| s.flame == Flame::Waiting) {
            s.x += s.vx;
            s.y += s.vy;
            if !(5.0..=SKY_W - 5.0).contains(&s.x) {
                s.vx = s.vx.abs() * if s.x < 5.0 { 1.0 } else { -1.0 };
            }
            if !(7.0..=SKY_H - 6.0).contains(&s.y) {
                s.vy = s.vy.abs() * if s.y < 7.0 { 1.0 } else { -1.0 };
            }
        }
        for b in &mut self.blooms {
            b.age += 1;
        }
        self.blooms.retain(|b| b.age < BLOOM_STEPS + 10);
        match &mut self.phase {
            Phase::Burning => self.burn(),
            Phase::Result { left, .. } if *left > 0 => *left -= 1,
            Phase::Result { won: true, .. } if self.night == LAST_NIGHT => self.phase = Phase::Over(0),
            Phase::Result { won: true, .. } => {
                self.phase = Phase::Draft(self.draw_offers());
            }
            Phase::Result { won: false, .. } => {
                self.lives -= 1;
                if self.lives == 0 {
                    self.phase = Phase::Over(0);
                    sound::play(sound::DEFEAT);
                } else {
                    self.open_night();
                }
            }
            Phase::Over(age) => *age += 1,
            _ => {}
        }
    }

    fn burn(&mut self) {
        let fires: Vec<(f32, f32, f32)> = self.blooms.iter().flat_map(Bloom::fire).collect();
        let mut opened = Vec::new();
        for s in &mut self.shells {
            match s.flame {
                Flame::Waiting if fires.iter().any(|&(x, y, r)| (s.x - x).hypot(s.y - y) < r + 1.5) => {
                    s.flame = Flame::Lit(FUSE_STEPS);
                }
                Flame::Lit(0) => {
                    s.flame = Flame::Spent;
                    opened.push((s.x, s.y, s.kind, s.angle));
                }
                Flame::Lit(left) => s.flame = Flame::Lit(left - 1),
                _ => {}
            }
        }
        for (x, y, kind, angle) in opened {
            self.chain += 1;
            self.blooms.push(Bloom { x, y, kind, angle, r: self.reach(kind), age: 0, order: self.chain });
            sound::play(sound::BLOOM);
            if self.chain == self.goal {
                sound::play(sound::LEVEL_UP);
            }
        }
        let alive = self.shells.iter().any(|s| matches!(s.flame, Flame::Lit(_)))
            || self.blooms.iter().any(|b| b.age < SENRIN_DELAY + 34 && !(b.fire().is_empty() && b.kind != Kind::Senrin));
        if alive {
            return;
        }
        let won = self.chain >= self.goal;
        let left = self.shells.iter().any(|s| s.flame == Flame::Waiting);
        if !won && self.sparks > 0 && left {
            self.phase = Phase::Aim;
            return;
        }
        if won && self.night > self.best {
            self.record = self.best > 0;
            self.best = self.night;
        }
        self.phase = Phase::Result { won, left: RESULT_STEPS };
    }

    fn draw_offers(&mut self) -> [Offer; 3] {
        let mut out: Vec<Offer> = Vec::new();
        while out.len() < 3 {
            let kind = Kind::ALL[self.rng.below(5)];
            let offer = match self.rng.unit() {
                r if r < 0.10 && self.sparks_max < 3 && self.night >= 3 => Offer::Spark,
                r if r < 0.45 && self.counts[kind as usize] >= 3 => Offer::Grow(kind),
                _ => Offer::Add(kind),
            };
            if !out.contains(&offer) {
                out.push(offer);
            }
        }
        [out[0], out[1], out[2]]
    }
}
