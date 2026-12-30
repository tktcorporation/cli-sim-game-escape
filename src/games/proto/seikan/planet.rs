//! 削る相手の星。点の集まりで、外から削れて、芯まで届くと割れる。

use std::f32::consts::TAU;

use crate::dot_field::Rgb;
use crate::games::proto::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rock,
    Ice,
    Iron,
    Crystal,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Rock, Kind::Ice, Kind::Iron, Kind::Crystal];

    /// この星が流れてくるようになる、夜空の星の数。
    pub fn opens_at(self) -> u32 {
        [0, 3, 8, 16][self as usize]
    }

    /// (光線, 爆弾) の効き。岩はどちらも同じで、ほかは得意な砲がはっきり分かれる。
    pub fn weakness(self) -> (f32, f32) {
        match self {
            Kind::Rock => (1.0, 1.0),
            Kind::Ice => (1.9, 0.6),
            Kind::Iron => (0.5, 1.7),
            Kind::Crystal => (0.45, 2.4),
        }
    }

    /// 同じ大きさの岩と比べた、宝石と芯の値打ち。
    pub fn worth(self) -> f32 {
        [1.0, 1.35, 1.7, 2.2][self as usize]
    }

    /// (外の殻, 奥の殻, 宝石, 芯) の色。
    pub fn colors(self) -> [Rgb; 4] {
        match self {
            Kind::Rock => [[0.62, 0.43, 0.32], [0.38, 0.25, 0.22], [1.0, 0.76, 0.30], [1.0, 0.52, 0.24]],
            Kind::Ice => [[0.60, 0.80, 0.92], [0.26, 0.44, 0.68], [0.98, 0.56, 0.92], [0.62, 0.96, 1.0]],
            Kind::Iron => [[0.50, 0.50, 0.56], [0.30, 0.28, 0.36], [0.46, 0.96, 0.62], [1.0, 0.30, 0.26]],
            Kind::Crystal => [[0.62, 0.44, 0.88], [0.34, 0.22, 0.60], [0.52, 1.0, 0.94], [1.0, 0.94, 0.66]],
        }
    }
}

/// 星の大きさ。小さい星は数分、大きい星は何時間もかかる。
pub const RADII: [i32; 3] = [19, 26, 34];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Empty,
    Crust,
    Deep,
    Ore,
    Core,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub kind: Kind,
    pub size: usize,
    /// 固さと値打ちの段。
    pub tier: u32,
    pub seed: u32,
}

#[derive(Clone, Debug)]
pub struct Planet {
    pub of: Seed,
    pub radius: i32,
    pub dots: Vec<Dot>,
    pub hp: Vec<f32>,
    /// 点ごとの明るさのむら。
    pub grain: Vec<f32>,
    pub core: f32,
    pub core_max: f32,
}

/// 芯の、広さあたりの固さ。
pub const CORE_HARD: f32 = 26.0;
/// 大きさごとの、1点の固さ。
const TOUGH: [f32; 3] = [1.0, 8.0, 80.0];
/// 段が1つ上がるごとの、固さの伸び。
pub const HARDER: f64 = 1.25;
/// 段が1つ上がるごとの、値打ちの伸び。
pub const RICHER: f64 = 1.30;

impl Planet {
    pub fn new(of: Seed) -> Self {
        let mut rng = Rng::new(of.seed);
        let radius = RADII[of.size];
        let w = (radius * 2 + 1) as usize;
        let r = radius as f32;
        let waves: [(f32, f32, f32); 4] = std::array::from_fn(|k| (rng.range(0.015, 0.045), (k + 2) as f32, rng.range(0.0, TAU)));
        let edge = |a: f32| r * (0.93 + waves.iter().map(|&(amp, n, at)| amp * (a * n + at).sin()).sum::<f32>()).min(1.0);
        let core = core_radius(of.size);
        let mut dots = vec![Dot::Empty; w * w];
        let grain = (0..w * w).map(|_| rng.range(0.78, 1.12)).collect();
        for (i, dot) in dots.iter_mut().enumerate() {
            let (x, y) = at(i, radius);
            let d = x.hypot(y);
            *dot = match d {
                d if d <= core => Dot::Core,
                d if d <= edge(y.atan2(x)) * 0.66 => Dot::Deep,
                d if d <= edge(y.atan2(x)) => Dot::Crust,
                _ => Dot::Empty,
            };
        }
        // 宝石は塊で埋まっている。浅い所にも、芯のそばにもある。
        let n = [3, 5, 8][of.size];
        let start = rng.range(0.0, TAU);
        for k in 0..n {
            let a = start + (k as f32 + rng.range(-0.28, 0.28)) / n as f32 * TAU;
            let far = core + 2.5 + (r * 0.80 - core - 2.5) * rng.range(0.25, 1.0);
            let (x, y, wide) = (a.cos() * far, a.sin() * far, rng.range(2.0, 2.8) + of.size as f32 * 0.4);
            for (i, dot) in dots.iter_mut().enumerate() {
                let p = at(i, radius);
                let (dx, dy) = (p.0 - x, p.1 - y);
                if matches!(dot, Dot::Crust | Dot::Deep) && dx.hypot(dy) < wide * (1.0 + 0.22 * (dy.atan2(dx) * 3.0 + a).sin()) {
                    *dot = Dot::Ore;
                }
            }
        }
        let hard = HARDER.powi(of.tier as i32) as f32 * TOUGH[of.size];
        let hp = dots.iter().map(|d| hard * match d { Dot::Empty => 0.0, Dot::Crust => 1.0, Dot::Deep => 1.8, Dot::Ore => 2.2, Dot::Core => 1.0 }).collect();
        let core_max = hard * core * core * CORE_HARD;
        Self { of, radius, dots, hp, grain, core: core_max, core_max }
    }

    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        index(self.radius, x, y)
    }

    pub fn dot(&self, x: f32, y: f32) -> Dot {
        self.index(x.round() as i32, y.round() as i32).map_or(Dot::Empty, |i| self.dots[i])
    }

    pub fn solid(&self, x: f32, y: f32) -> bool {
        self.dot(x, y) != Dot::Empty
    }

    pub fn at(&self, i: usize) -> (f32, f32) {
        at(i, self.radius)
    }

    /// 残っている点の割合。
    pub fn left(&self) -> f32 {
        self.dots.iter().filter(|&&d| d != Dot::Empty).count() as f32 / (self.radius * self.radius) as f32 / 2.8
    }
}

pub fn core_radius(size: usize) -> f32 {
    [5.0, 6.4, 8.0][size]
}

fn index(radius: i32, x: i32, y: i32) -> Option<usize> {
    let w = radius * 2 + 1;
    (x.abs() <= radius && y.abs() <= radius).then_some(((y + radius) * w + x + radius) as usize)
}

fn at(i: usize, radius: i32) -> (f32, f32) {
    let w = (radius * 2 + 1) as usize;
    ((i % w) as f32 - radius as f32, (i / w) as f32 - radius as f32)
}
