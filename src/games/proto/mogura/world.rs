//! もぐら — 地面の生成。同じ種からは同じ地面ができる。

use super::relics;
use crate::dot_field::{mix, Rgb};
use crate::games::proto::Rng;

pub const W: i32 = 108;
pub const SURFACE: i32 = 40;
pub const DOTS_PER_METER: i32 = 4;
pub const H: i32 = SURFACE + 262 * DOTS_PER_METER;
pub const HOME: (f32, f32) = (W as f32 / 2.0, SURFACE as f32);

/// 地層の底 (m)。深い層ほど硬く、値打ちのある鉱脈が出る。
const LAYER_BOTTOM: [i32; 6] = [32, 72, 115, 165, 215, 999];
pub const HARDNESS: [f32; 6] = [1.0, 12.0, 1500.0, 12000.0, 60000.0, 100000.0];
pub const RICHES: [f64; 6] = [1.0, 4.0, 16.0, 64.0, 256.0, 1024.0];
/// 岩は回り道したほうが早い硬さにする。
const ROCK: f32 = 4.0;

/// 見つけるもの。深さ (m) の順に並ぶ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Lake,
    Fossil,
    Mushrooms,
    Crystals,
    Ruins,
    Dragon,
}

impl Sight {
    pub const ALL: [Sight; 6] = [Sight::Lake, Sight::Fossil, Sight::Mushrooms, Sight::Crystals, Sight::Ruins, Sight::Dragon];

    pub fn name(self) -> &'static str {
        match self {
            Sight::Lake => "地底の湖",
            Sight::Fossil => "大きな骨",
            Sight::Mushrooms => "光るきのこの森",
            Sight::Crystals => "水晶の洞",
            Sight::Ruins => "だれかの神殿",
            Sight::Dragon => "眠る竜",
        }
    }

    pub fn depth_m(self) -> i32 {
        [24, 56, 98, 146, 196, 246][self as usize]
    }

    pub fn color(self) -> Rgb {
        match self {
            Sight::Lake => [0.32, 0.78, 1.0],
            Sight::Fossil => [0.98, 0.92, 0.74],
            Sight::Mushrooms => [0.52, 1.0, 0.60],
            Sight::Crystals => [0.80, 0.62, 1.0],
            Sight::Ruins => [1.0, 0.80, 0.36],
            Sight::Dragon => [1.0, 0.42, 0.30],
        }
    }
}

pub fn riches_color(layer: usize) -> Rgb {
    [[1.0, 0.58, 0.22], [0.86, 0.92, 1.0], [0.25, 1.0, 0.82], [1.0, 0.40, 0.66], [0.72, 0.56, 1.0], [1.0, 0.90, 0.40]][layer]
}

/// 光る石の塊 (中心からのずれと半径)。
pub type Blobs = [(f32, f32, f32); 5];

pub struct Vein {
    pub x: f32,
    pub y: f32,
    pub layer: usize,
    pub blobs: Blobs,
    /// 道がつながった所。
    pub node: Option<usize>,
}

pub struct Gem {
    pub x: f32,
    pub y: f32,
    pub layer: usize,
    pub taken: bool,
}

/// 土の塊。中身はこするまで分からない。
pub struct Lump {
    pub x: f32,
    pub y: f32,
    /// 掘り出し物の番号。
    pub kind: usize,
    pub taken: bool,
}

pub struct World {
    pub hardness: Vec<f32>,
    pub shade: Vec<Rgb>,
    pub dug: Vec<bool>,
    /// 明かりの届き具合 (0..1)。掘った道のまわりだけが見える。
    pub lit: Vec<f32>,
    pub veins: Vec<Vein>,
    pub gems: Vec<Gem>,
    pub lumps: Vec<Lump>,
    pub sights: [(f32, f32); 6],
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 13)).wrapping_mul(0x27D4_EB2F);
    ((h ^ (h >> 16)) >> 8) as f32 / (1 << 24) as f32
}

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
    let away = ((x - HOME.0).abs() / 26.0).min(1.0);
    SURFACE as f32 + away * (3.0 * (x / 15.0).sin() + 1.6 * (x / 6.0 + 1.0).sin())
}

pub fn index(x: i32, y: i32) -> Option<usize> {
    ((0..W).contains(&x) && (0..H).contains(&y)).then(|| (y * W + x) as usize)
}

pub fn layer_at(y: f32) -> usize {
    let m = (y - SURFACE as f32) / DOTS_PER_METER as f32;
    LAYER_BOTTOM.iter().position(|&b| m < b as f32).unwrap_or(5)
}

fn y_of(m: f32) -> f32 {
    SURFACE as f32 + m * DOTS_PER_METER as f32
}

fn vein(rng: &mut Rng, x: f32, y: f32) -> Vein {
    let mut blobs = [(0.0, 0.0, 3.2); 5];
    for b in &mut blobs[1..] {
        *b = (rng.range(-6.0, 6.0), rng.range(-3.6, 3.6), rng.range(1.5, 2.8));
    }
    Vein { x, y, layer: layer_at(y), blobs, node: None }
}

/// 山ごとに土の色を回し、違う山に来たことがひと目で分かるようにする。
fn tint([r, g, b]: Rgb, mountain: u32) -> Rgb {
    match mountain % 3 {
        0 => [r, g, b],
        1 => [g * 0.9, b * 0.9 + 0.06, r],
        _ => [r * 0.6 + b * 0.5, g, g * 0.5 + r * 0.3],
    }
}

/// 地層ごとに2つずつ埋める。山が変わると残り半分の種類が出る。
fn lumps(rng: &mut Rng, mountain: u32, sights: &[(f32, f32); 6], clear: &impl Fn(f32, f32) -> bool) -> Vec<Lump> {
    // 名所から名所へまっすぐ掘った時の x。塊はその左右に散らし、寄り道すれば拾える所へ置く。
    let path = |y: f32| {
        let below = sights.iter().position(|s| s.1 >= y).unwrap_or(5);
        let (a, b) = (if below == 0 { HOME } else { sights[below - 1] }, sights[below]);
        a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0)
    };
    let mut out = Vec::new();
    for layer in 0..6 {
        let top = if layer == 0 { 11 } else { LAYER_BOTTOM[layer - 1] + 3 } as f32;
        let bottom = LAYER_BOTTOM[layer].min(238) as f32 - 3.0;
        for half in 0..2 {
            let (lo, hi) = (top + (bottom - top) * half as f32 / 2.0, top + (bottom - top) * (half + 1) as f32 / 2.0);
            for _ in 0..40 {
                let y = y_of(rng.range(lo, hi));
                let x = (path(y) + rng.range(-24.0, 24.0)).clamp(10.0, W as f32 - 10.0);
                if clear(x, y) {
                    let kind = layer * relics::PER_LAYER + (mountain as usize % 2) * 2 + half;
                    out.push(Lump { x, y, kind, taken: false });
                    break;
                }
            }
        }
    }
    // 最初の1つは湖へ向かう途中に置き、こする楽しさまで最初の数分で届くようにする。
    if let Some(l) = out.first_mut() {
        let y = HOME.1 + (sights[0].1 - HOME.1) * 0.52;
        (l.x, l.y) = (path(y) + rng.range(-4.0, 4.0), y);
    }
    out
}

impl World {
    pub fn generate(seed: u32, mountain: u32) -> Self {
        let mut rng = Rng::new(seed);
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let sights = Sight::ALL.map(|s| {
            // 左右へ振り分け、まっすぐ下へ掘るだけでは出会えないようにする。
            let way = if (s as usize).is_multiple_of(2) { side } else { -side };
            (HOME.0 + way * rng.range(14.0, 24.0), y_of(s.depth_m() as f32))
        });
        let size = (W * H) as usize;
        let (mut hardness, mut shade) = (Vec::with_capacity(size), Vec::with_capacity(size));
        for y in 0..H {
            for x in 0..W {
                let depth = y as f32 - surface_at(x as f32);
                if depth <= 0.0 {
                    hardness.push(0.0);
                    shade.push([0.0; 3]);
                    continue;
                }
                let layer = layer_at(y as f32 + noise(x, y, 14, seed) * 30.0 - 15.0);
                let rock = depth > 50.0 && noise(x, y, 11, seed ^ 0x51) > 0.74;
                hardness.push(HARDNESS[layer] * if rock { ROCK } else { 1.0 });
                let grain = 0.55 + 0.30 * noise(x, y, 5, seed ^ 0x77) + 0.30 * hash(x, y, seed ^ 0x99);
                let base = match layer {
                    _ if depth < 4.0 => [0.32, 0.66, 0.27],
                    _ if rock => mix([0.27, 0.29, 0.34], [0.20, 0.18, 0.26], layer as f32 / 5.0),
                    0 => [0.54, 0.34, 0.18],
                    1 => [0.62, 0.30, 0.21],
                    2 => [0.40, 0.28, 0.44],
                    3 => [0.17, 0.30, 0.45],
                    4 => [0.16, 0.38, 0.36],
                    _ => [0.46, 0.15, 0.14],
                };
                shade.push(tint(base, mountain).map(|c| c * grain));
            }
        }
        let clear = |x: f32, y: f32| sights.iter().all(|s| (s.0 - x).hypot(s.1 - y) > 30.0);
        let (mut veins, mut gems): (Vec<Vein>, Vec<Gem>) = (Vec::new(), Vec::new());
        // 最初の鉱脈は立て坑のすぐ脇に必ず置き、最初の1分で稼ぎ始められるようにする。
        veins.push(vein(&mut rng, HOME.0 - side * 13.0, y_of(4.5)));
        let mut top = 12.0;
        while top < 252.0 {
            for column in 0..3 {
                let x = (column as f32 + rng.range(0.22, 0.78)) * W as f32 / 3.0;
                let y = y_of(top + rng.range(0.0, 7.0));
                let layer = layer_at(y);
                if !clear(x, y) || (x - HOME.0).hypot(y - HOME.1) < 16.0 {
                    continue;
                }
                match rng.unit() {
                    r if r < 0.36 => veins.push(vein(&mut rng, x, y)),
                    r if r < 0.74 => gems.push(Gem { x, y, layer, taken: false }),
                    _ => {}
                }
            }
            top += 8.0;
        }
        let lumps = lumps(&mut Rng::new(seed ^ 0x1A3F), mountain, &sights, &clear);
        Self { hardness, shade, dug: vec![false; size], lit: vec![0.0; size], veins, gems, lumps, sights }
    }

    pub fn hardness_at(&self, x: f32, y: f32) -> f32 {
        index(x as i32, y as i32).map_or(1.0, |i| if self.dug[i] { 0.12 } else { self.hardness[i].max(0.12) })
    }

    pub fn carve(&mut self, x: f32, y: f32, r: f32) {
        self.each_near(x, y, r, |w, i, _| w.dug[i] = true);
    }

    pub fn light(&mut self, x: f32, y: f32, reach: f32) {
        self.each_near(x, y, reach, |w, i, d| {
            let v = (1.25 * (1.0 - d / reach)).min(1.0);
            w.lit[i] = w.lit[i].max(v);
        });
    }

    fn each_near(&mut self, x: f32, y: f32, r: f32, mut f: impl FnMut(&mut Self, usize, f32)) {
        let reach = r.ceil() as i32;
        for iy in -reach..=reach {
            for ix in -reach..=reach {
                let d = ((ix * ix + iy * iy) as f32).sqrt();
                if d <= r {
                    if let Some(i) = index(x as i32 + ix, y as i32 + iy) {
                        f(self, i, d);
                    }
                }
            }
        }
    }
}
