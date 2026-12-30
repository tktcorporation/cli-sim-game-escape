//! 掘る — 地面の生成。同じ種からは必ず同じ地面ができるので、セーブには種と
//! 「どこを掘ったか」だけを残せばよい。

use crate::dot_field::{mix, Rgb};
use crate::games::proto::Rng;

pub const W: i32 = 168;
pub const H: i32 = SURFACE + CORE_DEPTH + 44;
/// 地表のおよその高さ (点)。
pub const SURFACE: i32 = 34;
/// 核の深さ (点)。`DOTS_PER_METER` で割ると画面に出る深さになる。
pub const CORE_DEPTH: i32 = 600;
pub const DOTS_PER_METER: i32 = 4;
pub const HOME_X: f32 = W as f32 / 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ground {
    Sky,
    Soil,
    Clay,
    Slate,
    Deep,
    /// 硬い岩。ドリルを鍛えるまでは迂回するしかない。
    Rock,
}

impl Ground {
    /// 掘る速さを割る値。
    pub fn hardness(self) -> f32 {
        match self {
            Ground::Sky | Ground::Soil => 1.0,
            Ground::Clay => 1.35,
            Ground::Slate => 1.75,
            Ground::Deep => 2.3,
            Ground::Rock => 5.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ore {
    Copper,
    Silver,
    Jade,
    Ruby,
}

impl Ore {
    pub fn value(self) -> u32 {
        match self {
            Ore::Copper => 4,
            Ore::Silver => 11,
            Ore::Jade => 28,
            Ore::Ruby => 70,
        }
    }

    pub fn color(self) -> Rgb {
        match self {
            Ore::Copper => [1.0, 0.58, 0.22],
            Ore::Silver => [0.86, 0.92, 1.0],
            Ore::Jade => [0.25, 1.0, 0.82],
            Ore::Ruby => [1.0, 0.32, 0.62],
        }
    }
}

pub struct Nugget {
    pub ore: Ore,
    pub x: f32,
    pub y: f32,
    /// 塊を作る丸 (中心からのずれと半径)。
    pub blobs: [(f32, f32, f32); 4],
    pub taken: bool,
}

pub struct World {
    pub ground: Vec<Ground>,
    pub shade: Vec<Rgb>,
    pub dug: Vec<bool>,
    pub nuggets: Vec<Nugget>,
    pub core: (f32, f32),
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 13)).wrapping_mul(0x27D4_EB2F);
    ((h ^ (h >> 16)) >> 8) as f32 / (1 << 24) as f32
}

/// 滑らかな起伏 (0..1)。`scale` 点ごとの乱数をなめらかにつなぐ。
fn noise(x: i32, y: i32, scale: i32, seed: u32) -> f32 {
    let (cx, cy) = (x.div_euclid(scale), y.div_euclid(scale));
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x.rem_euclid(scale) as f32 / scale as f32), ease(y.rem_euclid(scale) as f32 / scale as f32));
    let at = |dx, dy| hash(cx + dx, cy + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    top + (bottom - top) * ty
}

pub fn surface_at(x: f32) -> f32 {
    let away = ((x - HOME_X).abs() / 30.0).min(1.0);
    SURFACE as f32 + away * (3.0 * (x / 17.0).sin() + 2.0 * (x / 7.0 + 1.0).sin())
}

pub fn index(x: i32, y: i32) -> Option<usize> {
    ((0..W).contains(&x) && (0..H).contains(&y)).then(|| (y * W + x) as usize)
}

impl World {
    pub fn generate(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let core = (HOME_X + rng.range(-46.0, 46.0), (SURFACE + CORE_DEPTH) as f32);
        let size = (W * H) as usize;
        let (mut ground, mut shade) = (Vec::with_capacity(size), Vec::with_capacity(size));
        for y in 0..H {
            for x in 0..W {
                let depth = y as f32 - surface_at(x as f32);
                let d = depth + noise(x, y, 14, seed) * 34.0 - 17.0;
                let kind = if depth <= 0.0 {
                    Ground::Sky
                } else if depth > 60.0 && (depth > 150.0 || (x as f32 - HOME_X).abs() > 26.0) && noise(x, y, 12, seed ^ 0x51) > 0.72 {
                    Ground::Rock
                } else {
                    match d {
                        d if d < 90.0 => Ground::Soil,
                        d if d < 230.0 => Ground::Clay,
                        d if d < 410.0 => Ground::Slate,
                        _ => Ground::Deep,
                    }
                };
                let grain = 0.55 + 0.30 * noise(x, y, 5, seed ^ 0x77) + 0.30 * hash(x, y, seed ^ 0x99);
                let base = match kind {
                    Ground::Sky => [0.0; 3],
                    Ground::Soil if depth < 4.0 => [0.32, 0.66, 0.27],
                    Ground::Soil => [0.54, 0.34, 0.18],
                    Ground::Clay => [0.62, 0.30, 0.21],
                    Ground::Slate => mix([0.44, 0.28, 0.42], [0.34, 0.26, 0.44], (d - 230.0) / 180.0),
                    Ground::Deep => [0.17, 0.29, 0.44],
                    Ground::Rock => [0.27, 0.29, 0.34],
                };
                ground.push(kind);
                shade.push(base.map(|c| c * grain));
            }
        }
        let nuggets = scatter(&mut rng, core);
        Self { ground, shade, dug: vec![false; size], nuggets, core }
    }

    pub fn solid(&self, x: i32, y: i32) -> bool {
        index(x, y).is_some_and(|i| self.ground[i] != Ground::Sky && !self.dug[i])
    }

    /// 掘り手が入れる場所か。左右と底の端は壁とみなす。
    pub fn open(&self, x: i32, y: i32) -> bool {
        y < 0 || index(x, y).is_some_and(|i| self.ground[i] == Ground::Sky || self.dug[i])
    }
}

/// 鉱石を格子の升目ごとに散らす。深いほど数も質も上がり、浅い所の安い鉱石は
/// 深い所では出なくなる。
fn scatter(rng: &mut Rng, core: (f32, f32)) -> Vec<Nugget> {
    const CELL: (f32, f32) = (28.0, 24.0);
    let mut out = Vec::new();
    let rows = (CORE_DEPTH as f32 / CELL.1) as i32;
    for r in 0..rows {
        for c in 0..(W as f32 / CELL.0) as i32 {
            let t = r as f32 / rows as f32;
            if rng.unit() > 0.46 + 0.22 * t {
                continue;
            }
            let x = (c as f32 + rng.range(0.25, 0.75)) * CELL.0;
            let y = SURFACE as f32 + 16.0 + (r as f32 + rng.range(0.15, 0.85)) * CELL.1;
            if (x - core.0).hypot(y - core.1) < 20.0 {
                continue;
            }
            let roll = rng.unit() * 0.42 + t;
            let ore = match roll {
                v if v < 0.36 => Ore::Copper,
                v if v < 0.66 => Ore::Silver,
                v if v < 1.0 => Ore::Jade,
                _ => Ore::Ruby,
            };
            let mut blobs = [(0.0, 0.0, 2.6); 4];
            for b in &mut blobs[1..] {
                *b = (rng.range(-4.0, 4.0), rng.range(-2.8, 2.8), rng.range(1.4, 2.4));
            }
            out.push(Nugget { ore, x, y, blobs, taken: false });
        }
    }
    out
}
