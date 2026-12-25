//! 自販機 — 缶・人・天気・町並みの点描。遊びの状態は知らない。

use std::f32::consts::{PI, TAU};

use crate::dot_field::{mix, rgb, DotField, Rgb};

use super::goods::{Mark, Shape, Sky, FOLK, SHELF};

pub const WHITE: Rgb = [0.96, 0.95, 0.92];
pub const COIN: Rgb = [1.0, 0.78, 0.34];
pub const RED: Rgb = [1.0, 0.36, 0.30];

/// 描いてよい範囲 (左, 上, 右, 下)。町の画面では隣の場所へはみ出さないために使う。
pub type Clip = (i32, i32, i32, i32);

/// 切り抜きつきの筆。
pub struct Brush<'a> {
    pub field: &'a mut DotField,
    pub clip: Clip,
}

impl Brush<'_> {
    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        let (l, t, r, b) = self.clip;
        if x >= l && x < r && y >= t && y < b {
            self.field.set(x, y, c);
        }
    }

    pub fn veil(&mut self, x: i32, y: i32, c: Rgb, opacity: f32) {
        let (l, t, r, b) = self.clip;
        if x >= l && x < r && y >= t && y < b {
            self.field.cover(x, y, c, opacity);
        }
    }

    pub fn light(&mut self, x: i32, y: i32, c: Rgb, strength: f32) {
        let (l, t, r, b) = self.clip;
        if x >= l && x < r && y >= t && y < b {
            self.field.add(x, y, c, strength);
        }
    }

    pub fn block(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        for y in y0.round() as i32..y1.round() as i32 {
            for x in x0.round() as i32..x1.round() as i32 {
                self.dot(x, y, c);
            }
        }
    }

    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Rgb) {
        for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                if (x as f32 - cx).hypot(y as f32 - cy) <= r {
                    self.dot(x, y, c);
                }
            }
        }
    }

    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, strength: f32) {
        for y in (cy - r) as i32..=(cy + r) as i32 {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                let k = 1.0 - (x as f32 - cx).hypot(y as f32 - cy) / r;
                if k > 0.0 {
                    self.light(x, y, c, k * k * strength);
                }
            }
        }
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb) {
        let n = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0);
        for i in 0..=n as i32 {
            let t = i as f32 / n;
            self.dot((a.0 + (b.0 - a.0) * t).round() as i32, (a.1 + (b.1 - a.1) * t).round() as i32, c);
        }
    }
}

pub fn hash(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

// ── 缶 ───────────────────────────────────────────────

fn stamp(mark: Mark) -> [u8; 5] {
    match mark {
        Mark::Drop => [0b00100, 0b00100, 0b01110, 0b01110, 0b00100],
        Mark::Leaf => [0b00011, 0b01110, 0b01110, 0b01100, 0b10000],
        Mark::Bubbles => [0b01000, 0b00010, 0b01000, 0b00010, 0b01000],
        Mark::Bean => [0b01100, 0b11010, 0b10110, 0b01100, 0b00000],
        Mark::Bolt => [0b00110, 0b01100, 0b01110, 0b00110, 0b01000],
        Mark::Heart => [0b01010, 0b11111, 0b11111, 0b01110, 0b00100],
        Mark::Corn => [0b00100, 0b01110, 0b01010, 0b01110, 0b00100],
        Mark::Star => [0b00100, 0b11111, 0b01110, 0b01010, 0b00000],
        Mark::Knot => [0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
    }
}

/// 缶の描き方。
#[derive(Clone, Copy)]
pub struct Look {
    /// 見飽きられて色あせた度合い (0..1)。
    pub faded: f32,
    /// 全体の明るさ。売り切れや、まだ仕入れられない缶は暗い。
    pub level: f32,
    /// 形だけを見せる。
    pub shadow: bool,
}

pub const FRESH: Look = Look { faded: 0.0, level: 1.0, shadow: false };

/// 飲み物1本。(x, y) は中心で、高さは最大15点。
pub fn can(b: &mut Brush, x: f32, y: f32, item: usize, look: Look) {
    let good = &SHELF[item];
    let (cx, cy) = (x.round() as i32, y.round() as i32);
    let (top, bottom) = match good.shape {
        Shape::Bottle => (-7, 7),
        Shape::Can => (-6, 6),
        Shape::Short => (-3, 6),
    };
    let dust = [0.42, 0.42, 0.44];
    let base = mix(good.color(), dust, look.faded * 0.8);
    let bits = stamp(good.mark);
    for py in top..=bottom {
        let half = match (good.shape, py - top) {
            (Shape::Bottle, 0..=2) => 1,
            (Shape::Bottle, 3) => 3,
            (_, 0) => 3,
            _ => 4,
        };
        for px in -half..=half {
            let round = 1.12 - 0.13 * ((px + 1) as f32).abs().powf(1.25);
            let lid = match good.shape {
                Shape::Bottle => py - top <= 1,
                _ => py == top || py == bottom,
            };
            let label = (-2..=2).contains(&px) && (-1..=3).contains(&py) && bits[(py + 1) as usize] >> (2 - px) & 1 == 1;
            let c = match () {
                _ if look.shadow => [0.17, 0.18, 0.24],
                _ if lid => [0.80, 0.82, 0.86],
                _ if label => mix(WHITE, base, 0.12 + 0.4 * look.faded),
                _ => base.map(|v| (v * round * 0.92).min(1.0)),
            };
            b.dot(cx + px, cy + py, c.map(|v| v * look.level));
        }
    }
}

/// 温かい缶から立つ湯気。
pub fn steam(b: &mut Brush, x: f32, y: f32, time: f32, strength: f32) {
    for k in 0..2 {
        let t = (time * 0.7 + k as f32 * 0.5).fract();
        let sway = (t * 7.0 + k as f32 * 2.0).sin() * 1.4;
        for dy in 0..2 {
            b.light((x + sway + k as f32 * 3.0 - 1.5) as i32, (y - t * 6.0) as i32 - dy, [1.0, 0.92, 0.86], strength * (1.0 - t));
        }
    }
}

/// 欲しい物の吹き出し。
pub fn bubble(b: &mut Brush, x: f32, y: f32, item: usize) {
    let (edge, fill) = ([0.90, 0.91, 0.96], [0.20, 0.21, 0.30]);
    for py in -10i32..=10 {
        for px in -8i32..=8 {
            let r = (px as f32 / 8.4).abs().powi(3) + (py as f32 / 10.4).abs().powi(3);
            if r <= 1.0 {
                b.dot(x as i32 + px, y as i32 + py, if r > 0.66 { edge } else { fill });
            }
        }
    }
    b.block(x - 1.0, y + 11.0, x + 2.0, y + 13.0, edge);
    can(b, x, y, item, FRESH);
}

/// 町の画面で使う、指先ほどの缶。
pub fn tiny(b: &mut Brush, x: f32, y: f32, item: usize) {
    let c = SHELF[item].color();
    b.block(x - 1.0, y - 2.0, x + 2.0, y + 3.0, c);
    b.block(x - 1.0, y - 3.0, x + 2.0, y - 2.0, WHITE);
}

// ── 人 ───────────────────────────────────────────────

/// 客1人。(x, y) は足元。`stride` は歩みの位相で、立ち止まる時は 0。
pub fn person(b: &mut Brush, x: f32, y: f32, kind: usize, right: bool, stride: f32, sad: bool) {
    let coat = rgb(FOLK[kind].tone.0, FOLK[kind].tone.1, FOLK[kind].tone.2).map(|c| c * if sad { 0.62 } else { 0.92 });
    let dark = coat.map(|c| c * 0.55);
    let skin = [0.98, 0.80, 0.66].map(|c| c * if sad { 0.75 } else { 1.0 });
    let dir = if right { 1.0 } else { -1.0 };
    let hop = (stride * PI).sin().abs();
    let swing = (stride * PI).cos() * hop.signum() * if stride == 0.0 { 0.0 } else { 2.0 };
    let y = y - hop;
    let short = if kind == 1 { 2.0 } else { 0.0 };
    b.block(x - 2.0 + swing, y - 4.0, x - 0.0 + swing, y + hop, [0.16, 0.16, 0.24]);
    b.block(x + 1.0 - swing, y - 4.0, x + 3.0 - swing, y + hop, [0.16, 0.16, 0.24]);
    let (neck, hem) = (y - 14.0 + short, y - 4.0);
    for py in neck as i32..hem as i32 {
        let down = (py as f32 - neck) / (hem - neck);
        let half = 2.6 + 1.6 * down.min(0.6);
        for px in (-half) as i32..=half as i32 {
            let shade = 1.0 - 0.25 * down - if px as f32 * dir < -1.0 { 0.18 } else { 0.0 };
            b.dot(x as i32 + px, py, coat.map(|c| c * shade));
        }
    }
    let (hx, hy) = (x + dir * 0.4, neck - 3.0 + if sad { 1.0 } else { 0.0 });
    b.disc(hx, hy, 3.6, skin);
    let hair = [0.20, 0.16, 0.20];
    match kind {
        0 => (-3..=3).for_each(|k| b.dot((hx + k as f32) as i32, (hy - 3.0) as i32, [0.78, 0.78, 0.80])),
        3 => {
            b.block(hx - 4.0, hy - 4.0, hx + 5.0, hy - 1.0, [0.98, 0.80, 0.24]);
            b.block(hx - 3.0, hy - 5.0, hx + 4.0, hy - 4.0, [1.0, 0.88, 0.42]);
        }
        4 => {
            b.block(hx - 6.0, hy - 2.0, hx + 7.0, hy - 1.0, [0.86, 0.72, 0.48]);
            b.block(hx - 3.0, hy - 5.0, hx + 4.0, hy - 2.0, [0.92, 0.80, 0.56]);
        }
        _ => {
            b.block(hx - 3.0, hy - 4.0, hx + 4.0, hy - 1.0, hair);
            b.block(hx - dir * 3.0 - 1.0, hy - 2.0, hx - dir * 3.0 + 1.0, hy + 1.0, hair);
        }
    }
    b.dot((hx + dir * 2.0) as i32, hy as i32, [0.10, 0.08, 0.12]);
    match kind {
        1 => b.block(x - dir * 4.0 - 1.0, neck + 1.0, x - dir * 4.0 + 1.0, neck + 7.0, dark),
        2 => b.block(x + dir * 4.0 - 2.0, hem - 3.0, x + dir * 4.0 + 2.0, hem + 1.0, [0.34, 0.24, 0.20]),
        4 => b.block(x - dir * 5.0 - 1.0, neck, x - dir * 5.0 + 1.0, neck + 8.0, [0.46, 0.62, 0.46]),
        _ => {}
    }
}

/// 町の画面で使う、豆粒の人。
pub fn dweller(b: &mut Brush, x: f32, y: f32, kind: usize, stride: f32) {
    let c = rgb(FOLK[kind].tone.0, FOLK[kind].tone.1, FOLK[kind].tone.2);
    let hop = ((stride * PI).sin().abs() * 1.4).round();
    b.block(x - 1.0, y - 5.0 - hop, x + 2.0, y - hop, c);
    b.block(x - 1.0, y - 8.0 - hop, x + 2.0, y - 5.0 - hop, [0.98, 0.80, 0.66]);
}

// ── 空と天気 ──────────────────────────────────────────

/// 1日のうち、日が出ている長さ。
const DAYTIME: f32 = 0.66;

/// 空模様。変わり目は `turn` (0..1) で前の空から移っていく。
#[derive(Clone, Copy)]
pub struct Air {
    pub now: Sky,
    pub before: Sky,
    pub turn: f32,
}

/// 時刻 (0=夜明け, 1 でひと回り) と天気の空の色 (上, 下)。
fn heavens(t: f32, air: Air) -> (Rgb, Rgb) {
    const DAWN: (Rgb, Rgb) = ([0.10, 0.11, 0.24], [0.42, 0.28, 0.34]);
    const NIGHT: (Rgb, Rgb) = ([0.03, 0.04, 0.11], [0.09, 0.10, 0.21]);
    const KEYS: [(f32, Rgb, Rgb); 8] = [
        (0.0, DAWN.0, DAWN.1),
        (0.10, [0.16, 0.24, 0.42], [0.46, 0.40, 0.42]),
        (0.33, [0.16, 0.32, 0.52], [0.34, 0.46, 0.56]),
        (0.52, [0.17, 0.18, 0.38], [0.58, 0.32, 0.26]),
        (0.64, [0.05, 0.06, 0.15], [0.16, 0.13, 0.27]),
        (0.74, NIGHT.0, NIGHT.1),
        (0.93, NIGHT.0, NIGHT.1),
        (1.0, DAWN.0, DAWN.1),
    ];
    let t = t.clamp(0.0, 1.0);
    let i = KEYS.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(KEYS.len() - 2);
    let (a, b) = (KEYS[i], KEYS[i + 1]);
    let k = (t - a.0) / (b.0 - a.0);
    let day = daylight(t);
    let tinted = |sky: Sky, c: Rgb| {
        let (tint, much) = match sky {
            Sky::Hot => ([0.52, 0.32, 0.16], 0.20),
            Sky::Mild => ([0.0; 3], 0.0),
            Sky::Rain => ([0.13, 0.15, 0.20], 0.55),
            Sky::Cold => ([0.14, 0.24, 0.42], 0.35),
            Sky::Snow => ([0.24, 0.28, 0.38], 0.45),
        };
        mix(c, tint, much * (0.25 + 0.75 * day))
    };
    let hue = |c: Rgb| mix(tinted(air.before, c), tinted(air.now, c), air.turn);
    (hue(mix(a.1, b.1, k)), hue(mix(a.2, b.2, k)))
}

/// 昼の明るさ (夜は 0)。
pub fn daylight(t: f32) -> f32 {
    if t < DAYTIME { (t / DAYTIME * PI).sin().max(0.0) } else { 0.0 }
}

pub fn heaven(b: &mut Brush, t: f32, air: Air, time: f32, salt: u32) {
    let (l, top, r, bottom) = b.clip;
    let (up, low) = heavens(t, air);
    let day = daylight(t);
    for y in top..bottom {
        let c = mix(up, low, (y - top) as f32 / (bottom - top) as f32);
        (l..r).for_each(|x| b.field.set(x, y, c));
    }
    let (w, h) = ((r - l) as f32, (bottom - top) as f32);
    let shut = |sky: Sky| if matches!(sky, Sky::Rain | Sky::Snow) { 0.0 } else { 1.0 };
    let clear = shut(air.before) * (1.0 - air.turn) + shut(air.now) * air.turn;
    if clear <= 0.0 {
        return;
    }
    if day < 0.6 {
        for i in 0..(w * h / 230.0) as u32 {
            let k = salt.wrapping_mul(977) + i * 3;
            let twinkle = 0.26 + 0.16 * (time * 1.3 + hash(k + 2) * TAU).sin();
            b.light(l + (hash(k) * w) as i32, top + (hash(k + 1) * h * 0.7) as i32, WHITE, twinkle * clear * (1.0 - day / 0.6));
        }
    }
    // 日と月が同じ道を順に渡るので、夜も空が動いている。
    let sun = t < DAYTIME;
    let path = if sun { t / DAYTIME } else { (t - DAYTIME) / (1.0 - DAYTIME) };
    let (x, y) = (l as f32 + w * (0.10 + 0.80 * path), top as f32 + h * (0.62 - 0.46 * (path * PI).sin()));
    let up = ((path * PI).sin() * 3.0).min(1.0) * clear;
    if sun {
        let (hue, size) = if air.now == Sky::Hot { ([1.0, 0.62, 0.26], 1.5) } else { ([1.0, 0.86, 0.60], 1.0) };
        b.glow(x, y, h * 0.32 * size, hue, 0.42 * day * size * clear);
        if up > 0.3 {
            b.disc(x, y, h * 0.035 * size + 1.0, mix(hue, WHITE, 0.5));
        }
    } else {
        b.glow(x, y, h * 0.20, [0.62, 0.70, 1.0], 0.22 * up);
        if up > 0.3 {
            b.disc(x, y, h * 0.028 + 1.0, [0.80, 0.83, 0.92]);
        }
    }
}

/// 手前に降る雨と雪。
pub fn weather(b: &mut Brush, air: Air, time: f32, salt: u32) {
    fall(b, air.now, air.turn, time, salt);
    if air.turn < 1.0 {
        fall(b, air.before, 1.0 - air.turn, time, salt);
    }
}

fn fall(b: &mut Brush, sky: Sky, much: f32, time: f32, salt: u32) {
    let (l, top, r, bottom) = b.clip;
    let (w, h) = ((r - l) as f32, (bottom - top) as f32);
    for i in 0..(w * h / 160.0 * much) as u32 {
        let k = salt.wrapping_mul(613) + i * 3;
        let (x, y, p) = (hash(k) * w, hash(k + 1), hash(k + 2));
        match sky {
            Sky::Rain => {
                let fall = (y + time * (1.5 + p * 0.6)).fract() * h;
                (0..4).for_each(|d| b.light(l + x as i32 - d / 3, top + fall as i32 + d, [0.55, 0.70, 0.95], 0.34));
            }
            Sky::Snow => {
                let fall = (y + time * (0.12 + p * 0.12)).fract() * h;
                let drift = (time * 0.9 + p * TAU).sin() * 2.5;
                b.light(l + (x + drift) as i32, top + fall as i32, WHITE, 0.45 + 0.4 * p);
            }
            _ => return,
        }
    }
}

/// 予報の絵。中心から上下左右8点ほど。`sure` は当たりやすさ (0..1)。
pub fn omen(b: &mut Brush, x: f32, y: f32, sky: Sky, sure: f32, time: f32) {
    let ink = |c: Rgb| c.map(|v| v * sure);
    let sun = |b: &mut Brush, x: f32, y: f32, r: f32, c: Rgb, rays: f32| {
        b.glow(x, y, r * 2.8, c, 0.35 * sure);
        for k in 0..8 {
            let a = k as f32 * PI / 4.0 + time * 0.2;
            b.line((x + a.cos() * (r + 2.0), y + a.sin() * (r + 2.0)), (x + a.cos() * (r + rays), y + a.sin() * (r + rays)), ink(c));
        }
        b.disc(x, y, r, ink(mix(c, WHITE, 0.25)));
    };
    let cloud = |b: &mut Brush, x: f32, y: f32, c: Rgb| {
        for (dx, dy, r) in [(-4.0, 1.0, 3.0), (0.0, -1.0, 4.0), (4.5, 1.0, 2.8)] {
            b.disc(x + dx, y + dy, r, ink(c));
        }
        b.block(x - 6.0, y + 1.0, x + 7.0, y + 4.0, ink(c));
    };
    match sky {
        Sky::Hot => sun(b, x, y, 4.6, [1.0, 0.50, 0.20], 5.0),
        Sky::Mild => {
            sun(b, x + 3.0, y - 3.0, 3.2, [1.0, 0.82, 0.42], 3.4);
            cloud(b, x - 1.0, y + 2.0, [0.72, 0.76, 0.84]);
        }
        Sky::Rain => {
            cloud(b, x, y - 3.0, [0.46, 0.52, 0.64]);
            for (k, dx) in [-4.0, 0.0, 4.0].into_iter().enumerate() {
                let fall = ((time * 1.6 + k as f32 * 0.33).fract() * 3.0).round();
                b.block(x + dx, y + 2.0 + fall, x + dx + 1.0, y + 5.0 + fall, ink([0.42, 0.70, 1.0]));
            }
        }
        Sky::Cold => {
            b.glow(x, y, 13.0, [0.4, 0.7, 1.0], 0.22 * sure);
            for k in 0..3 {
                let a = k as f32 * PI / 3.0 + PI / 6.0;
                b.line((x - a.cos() * 6.5, y - a.sin() * 6.5), (x + a.cos() * 6.5, y + a.sin() * 6.5), ink([0.62, 0.86, 1.0]));
            }
        }
        Sky::Snow => {
            cloud(b, x, y - 3.0, [0.72, 0.78, 0.88]);
            for k in 0..5 {
                let fall = (time * 0.5 + hash(k) * 3.0).fract() * 6.0;
                b.dot((x - 5.0 + k as f32 * 2.6) as i32, (y + 2.0 + fall) as i32, ink(WHITE));
            }
        }
    }
}

// ── 町並み ────────────────────────────────────────────

/// 場所の遠景。範囲に合わせて伸び縮みするので、町の小窓と大きな画面で同じ絵になる。
/// 戻り値は地面の高さ。
pub fn street(b: &mut Brush, place: usize, t: f32, time: f32, ground: f32) {
    let (l, top, r, bottom) = b.clip;
    let (x0, w, h) = (l as f32, (r - l) as f32, ground - top as f32);
    let day = daylight(t);
    let at = |fx: f32| x0 + w * fx;
    let up = |fy: f32| ground - h * fy;
    let far = mix([0.075, 0.085, 0.155], [0.24, 0.31, 0.40], day);
    let mid = mix([0.105, 0.110, 0.185], [0.30, 0.34, 0.42], day);
    let lamp = mix([1.0, 0.80, 0.42], [0.50, 0.56, 0.62], day);
    let unit = (h / 40.0).max(1.0);
    let window = |b: &mut Brush, x: f32, y: f32, on: bool| {
        let c = if on { lamp } else { mid.map(|v| v * 0.72) };
        b.block(x, y, x + 2.0 * unit, y + 2.4 * unit, c);
    };
    match place {
        0 => {
            for (k, (fx, fw, fh)) in [(-0.05, 0.30, 0.52), (0.22, 0.26, 0.40), (0.66, 0.36, 0.58)].into_iter().enumerate() {
                let (a, z, roof) = (at(fx), at(fx + fw), up(fh));
                b.block(a, roof, z, ground, if k == 1 { far } else { mid });
                let slope = h * 0.10;
                for d in 0..slope as i32 {
                    let inset = (z - a) * 0.5 * (1.0 - d as f32 / slope);
                    b.block(a + inset - 1.0, roof - slope + d as f32, z - inset + 1.0, roof - slope + d as f32 + 1.0, far.map(|v| v * 0.8));
                }
                for q in 0..4 {
                    window(b, a + (z - a) * (0.18 + 0.42 * (q % 2) as f32), roof + h * (0.09 + 0.17 * (q / 2) as f32), hash(k as u32 * 9 + q) > 0.42);
                }
            }
            let pole = at(0.58);
            b.block(pole, up(0.86), pole + unit, ground, far.map(|v| v * 0.7));
            b.line((pole - 3.0 * unit, up(0.80)), (pole + 4.0 * unit, up(0.80)), far.map(|v| v * 0.7));
            for x in l..r {
                let sag = ((x as f32 - pole) / w * PI).cos();
                b.dot(x, (up(0.72) - h * 0.08 * sag) as i32, far.map(|v| v * 0.7));
            }
        }
        1 => {
            b.block(at(0.04), up(0.46), at(0.96), ground, mid);
            b.block(at(0.36), up(0.70), at(0.58), ground, mid.map(|v| v * 1.12));
            let (cx, cy) = (at(0.47), up(0.58));
            b.disc(cx, cy, h * 0.065 + 1.0, mix(WHITE, lamp, 0.4));
            b.line((cx, cy), (cx, cy - h * 0.05), [0.1; 3]);
            b.line((cx, cy), (cx + h * 0.035, cy), [0.1; 3]);
            for q in 0..18 {
                let col = q % 9;
                if !(3..6).contains(&col) {
                    window(b, at(0.08 + 0.10 * col as f32), up(0.38 - 0.18 * (q / 9) as f32), hash(q + 60) > 0.55);
                }
            }
        }
        2 => {
            let (mast, arm) = (at(0.22), up(0.88));
            for y in arm as i32..ground as i32 {
                let odd = (y / 3) % 2 == 0;
                b.block(mast - unit, y as f32, mast + unit, y as f32 + 1.0, if odd { [0.72, 0.50, 0.18] } else { [0.44, 0.32, 0.16] }.map(|v| v * (0.55 + 0.5 * day)));
            }
            b.block(at(0.02), arm, at(0.74), arm + unit, [0.72, 0.50, 0.18].map(|v| v * (0.55 + 0.5 * day)));
            let hook = at(0.60 + 0.05 * (time * 0.4).sin());
            b.line((hook, arm), (hook, up(0.62)), far.map(|v| v * 1.4));
            b.block(hook - 2.0 * unit, up(0.62), hook + 2.0 * unit, up(0.57), [0.50, 0.42, 0.34]);
            b.block(at(0.42), up(0.42), at(0.98), ground, far);
            for q in 0..5 {
                b.block(at(0.42 + 0.14 * q as f32), up(0.48), at(0.42 + 0.14 * q as f32) + unit, ground, mid);
            }
            b.block(at(0.42), up(0.22), at(0.98), up(0.22) + unit, mid);
            if (time * 1.2).fract() < 0.5 {
                b.glow(mast, arm - 1.0, 4.0 * unit, RED, 0.6);
            }
        }
        3 => {
            for (k, (fx, fw, fh)) in [(0.0, 0.22, 0.84), (0.20, 0.18, 0.62), (0.72, 0.30, 0.76)].into_iter().enumerate() {
                b.block(at(fx), up(fh), at(fx + fw), ground, far);
                for q in 0..12 {
                    window(b, at(fx + 0.03 + fw * 0.30 * (q % 3) as f32), up(fh - 0.08 - 0.13 * (q / 3) as f32), hash(k as u32 * 31 + q + 200) > 0.35);
                }
            }
            b.block(at(0.0), up(0.30), at(1.0), up(0.26), mid.map(|v| v * 1.3));
            let run = (time * 0.16).fract();
            if run < 0.55 {
                let head = x0 - w * 0.9 + w * 2.0 * run / 0.55;
                b.block(head, up(0.44), head + w * 0.9, up(0.30), [0.34, 0.46, 0.52].map(|v| v * (0.6 + 0.6 * day)));
                for q in 0..7 {
                    b.block(head + w * (0.05 + 0.12 * q as f32), up(0.41), head + w * (0.13 + 0.12 * q as f32), up(0.35), lamp);
                }
            }
            for q in 0..5 {
                b.block(at(0.08 + 0.22 * q as f32), up(0.26), at(0.08 + 0.22 * q as f32) + unit, ground, mid);
            }
        }
        4 => {
            let sea = up(0.34);
            for y in sea as i32..ground as i32 {
                let d = (y as f32 - sea) / (ground - sea);
                for x in l..r {
                    let wave = ((x as f32 * 0.35 / unit + time * 1.4 + d * 9.0).sin() * (d * 22.0 - time * 1.1).sin()).max(0.0);
                    let base = mix(mix([0.05, 0.10, 0.22], [0.14, 0.40, 0.52], day), [0.30, 0.44, 0.50], 0.35 * wave);
                    b.dot(x, y, if d > 0.72 + 0.05 * (x as f32 * 0.2 + time).sin() { mix([0.24, 0.22, 0.20], [0.62, 0.54, 0.40], day) } else { base });
                }
            }
            let (px, py) = (at(0.20), up(0.52));
            b.line((px, py), (px + 2.0 * unit, ground), [0.70, 0.66, 0.60]);
            for d in 0..(h * 0.11) as i32 {
                let half = (d as f32 / (h * 0.11)).sqrt() * w * 0.17;
                for x in (px - half) as i32..=(px + half) as i32 {
                    let stripe = ((x as f32 - px) / (w * 0.07)).floor() as i32 % 2 == 0;
                    b.dot(x, (py + d as f32) as i32, if stripe { [0.92, 0.36, 0.34] } else { WHITE }.map(|v| v * (0.45 + 0.5 * day)));
                }
            }
        }
        _ => {
            for (fx, fh, half, c) in [(0.30, 0.92, 0.46, far), (0.82, 0.74, 0.40, far.map(|v| v * 1.18))] {
                let (cx, peak) = (at(fx), up(fh));
                for y in peak as i32..ground as i32 {
                    let d = (y as f32 - peak) / (ground - peak);
                    let ridge = (y as f32 * 0.8).sin() * 0.7;
                    for x in (cx - d * w * half + ridge) as i32..=(cx + d * w * half + ridge) as i32 {
                        let snow = d < 0.26 + 0.05 * (x as f32 * 0.9 / unit).sin();
                        b.dot(x, y, if snow { mix([0.50, 0.55, 0.68], [0.86, 0.90, 0.96], day) } else { c });
                    }
                }
            }
            for q in 0..9 {
                let (x, tall) = (at(0.02 + 0.12 * q as f32), h * (0.13 + 0.06 * hash(q + 500)));
                for d in 0..tall as i32 {
                    let half = d as f32 / tall * 2.6 * unit;
                    b.block(x - half, ground - tall + d as f32, x + half + 1.0, ground - tall + d as f32 + 1.0, mix([0.05, 0.11, 0.11], [0.15, 0.30, 0.24], day));
                }
            }
        }
    }
    let road = mix([0.13, 0.13, 0.18], [0.30, 0.31, 0.35], day);
    b.block(x0, ground, r as f32, bottom as f32, road);
    b.block(x0, ground, r as f32, ground + 1.0, road.map(|v| v * 1.6));
}

/// 縁日の提灯。
pub fn lanterns(b: &mut Brush, y: f32, time: f32) {
    let (l, _, r, _) = b.clip;
    let n = ((r - l) / 12).max(3);
    for i in 0..n {
        let x = l as f32 + (r - l) as f32 * (i as f32 + 0.5) / n as f32;
        let dy = ((i as f32 / (n - 1) as f32) * PI).sin() * 3.0 + (time * 1.6 + i as f32).sin() * 0.5;
        b.glow(x, y + dy, 7.0, [1.0, 0.42, 0.20], 0.55);
        b.disc(x, y + dy, 1.9, [1.0, 0.56, 0.30]);
    }
}

/// 1枚の硬貨。
pub fn coin(b: &mut Brush, x: f32, y: f32, r: f32) {
    b.glow(x, y, r * 3.0, COIN, 0.4);
    b.disc(x, y, r, COIN);
    b.dot(x as i32, y as i32, [1.0, 0.94, 0.70]);
}

pub fn heart(b: &mut Brush, x: f32, y: f32, c: Rgb) {
    for (dy, bits) in stamp(Mark::Heart).into_iter().enumerate() {
        for dx in 0..5 {
            if bits >> dx & 1 == 1 {
                b.dot(x as i32 + dx - 2, y as i32 + dy as i32 - 2, c);
            }
        }
    }
}

/// 補充の軽トラ。(x, y) は車体の中央の足元で、`size` は1点の大きさ。
pub fn truck(b: &mut Brush, x: f32, y: f32, size: f32, lamps: bool) {
    let mut part = |x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb| b.block(x + x0 * size, y + y0 * size, x + x1 * size, y + y1 * size, c);
    part(-6.0, -7.0, 2.0, -1.0, [0.80, 0.83, 0.88]);
    part(-6.0, -5.0, 2.0, -4.0, [0.86, 0.28, 0.28]);
    part(2.0, -6.0, 6.0, -1.0, WHITE);
    part(4.0, -5.0, 6.0, -3.0, [0.30, 0.44, 0.60]);
    part(-6.0, -1.0, 6.0, 0.0, [0.26, 0.28, 0.34]);
    part(-4.0, -1.0, -2.0, 1.0, [0.06; 3]);
    part(3.0, -1.0, 5.0, 1.0, [0.06; 3]);
    if lamps {
        b.glow(x + 8.0 * size, y - 2.0 * size, 7.0 * size, [1.0, 0.90, 0.62], 0.5);
    }
}
