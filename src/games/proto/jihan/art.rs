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
        Mark::Apple => [0b00110, 0b01010, 0b11111, 0b11111, 0b01110],
        Mark::Bowl => [0b01010, 0b00000, 0b11111, 0b01110, 0b01110],
        Mark::Flake => [0b10101, 0b01110, 0b11011, 0b01110, 0b10101],
        Mark::Cane => [0b00101, 0b00110, 0b10100, 0b01100, 0b00100],
        Mark::Palm => [0b11011, 0b01110, 0b10101, 0b00100, 0b00110],
        Mark::Sun => [0b10001, 0b01110, 0b01110, 0b01110, 0b10001],
        Mark::Yuzu => [0b01110, 0b11011, 0b10101, 0b11011, 0b01110],
        Mark::Comb => [0b01100, 0b10010, 0b01100, 0b10010, 0b01100],
        Mark::Flower => [0b01010, 0b11111, 0b01110, 0b11111, 0b01010],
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

impl Air {
    /// 空の晴れぐあい (雨や雪の雲で 0)。
    fn clear(self) -> f32 {
        let shut = |sky: Sky| if matches!(sky, Sky::Rain | Sky::Snow) { 0.0 } else { 1.0 };
        shut(self.before) * (1.0 - self.turn) + shut(self.now) * self.turn
    }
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
    let clear = air.clear();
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

/// 町ごとの色。同じ種類の場所でも、どの町にいるかが一目でわかるようにする。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Land {
    Home,
    North,
    South,
    Rainy,
}

impl Land {
    pub fn of(town: u32) -> Self {
        [Land::Home, Land::North, Land::South, Land::Rainy][town as usize % 4]
    }

    /// 自販機の胴の色。
    pub fn body(self) -> Rgb {
        match self {
            Land::Home => [0.82, 0.23, 0.25],
            Land::North => [0.22, 0.42, 0.78],
            Land::South => [0.98, 0.62, 0.16],
            Land::Rainy => [0.46, 0.32, 0.66],
        }
    }

    /// 遠くの建物に混ぜる色。
    fn haze(self, c: Rgb, day: f32) -> Rgb {
        match self {
            Land::Home => c,
            Land::North => mix(c, mix([0.12, 0.17, 0.30], [0.52, 0.62, 0.76], day), 0.38),
            Land::South => mix(c, mix([0.20, 0.10, 0.18], [0.80, 0.58, 0.42], day), 0.38),
            Land::Rainy => mix(c, mix([0.08, 0.13, 0.19], [0.30, 0.42, 0.46], day), 0.42),
        }
    }
}

/// 空にかかる、その町だけの景色。建物より後ろに描く。
fn above(b: &mut Brush, land: Land, day: f32, time: f32, clear: f32) {
    let (l, top, r, bottom) = b.clip;
    let h = (bottom - top) as f32;
    let night = (1.0 - day / 0.35).max(0.0) * clear;
    if land == Land::North && night > 0.0 {
        // 夜の空にゆれるオーロラ。
        for x in l..r {
            let u = x as f32 * 0.075;
            for (k, hue) in [[0.20, 0.95, 0.62], [0.45, 0.50, 1.0]].into_iter().enumerate() {
                let k = k as f32;
                let base = top as f32 + h * (0.24 + 0.10 * k) + (u * (1.0 + 0.4 * k) + time * 0.35 + k * 2.0).sin() * h * 0.05;
                let long = h * (0.15 + 0.06 * (u * 2.3 - time * 0.5).sin());
                for d in 0..long as i32 {
                    b.light(x, base as i32 - d, hue, 0.26 * night * (1.0 - d as f32 / long) * (0.6 + 0.4 * (u * 5.0 + time).sin()));
                }
            }
        }
    }
}

/// 地面と手前の飾り。`ground` は道の上端。
fn below(b: &mut Brush, land: Land, day: f32, time: f32, ground: f32, unit: f32) {
    let (l, _, r, bottom) = b.clip;
    match land {
        Land::Home => {}
        Land::North => {
            // 雪の積もった道と、道ばたの雪だまり。
            let snow = mix([0.30, 0.35, 0.50], [0.82, 0.87, 0.95], day);
            for x in l..r {
                let u = x as f32 / unit;
                let bank = (1.6 + (u * 0.23).sin() + 0.7 * (u * 0.61).sin()).max(0.4) * unit;
                b.block(x as f32, ground - bank, x as f32 + 1.0, ground + 1.0, snow);
                for y in ground as i32 + 1..bottom {
                    b.dot(x, y, snow.map(|v| v * (0.72 - 0.10 * hash((x / 3 * 31 + y / 2) as u32))));
                }
            }
        }
        Land::South => {
            // 砂の道、ヤシの木、夜は蛍。
            let sand = mix([0.22, 0.17, 0.18], [0.66, 0.54, 0.38], day);
            for y in ground as i32..bottom {
                (l..r).for_each(|x| b.dot(x, y, sand.map(|v| v * (0.94 + 0.10 * hash((x / 2 * 17 + y * 5) as u32)))));
            }
            let (x, tall) = (l as f32 + 7.0 * unit, 22.0 * unit);
            let bark = mix([0.14, 0.10, 0.12], [0.44, 0.30, 0.20], day);
            let sway = (time * 0.8).sin() * 1.2 * unit;
            let lean = |k: f32| x + (k * k * 3.0) * unit + sway * k;
            for d in 0..tall as i32 {
                let k = d as f32 / tall;
                b.block(lean(k), ground - d as f32, lean(k) + 1.3 * unit, ground - d as f32 + 1.0, bark);
            }
            let leaf = mix([0.05, 0.14, 0.13], [0.18, 0.50, 0.28], day);
            for (dx, dy) in [(-7.0, 2.0), (-6.0, -2.5), (0.0, -4.5), (6.0, -2.5), (8.0, 2.0)] {
                for d in 0..(9.0 * unit) as i32 {
                    let k = d as f32 / (9.0 * unit);
                    let (px, py) = (lean(1.0) + dx * unit * k, ground - tall + (dy * k + 4.0 * k * k) * unit);
                    b.block(px, py, px + 1.0 + unit * 0.5, py + unit * (1.6 - k), leaf);
                }
            }
            for i in 0..((r - l) / 14) as u32 {
                let p = hash(i * 7 + 3) * TAU;
                let (px, py) = (l as f32 + (r - l) as f32 * hash(i * 7) + (time * 0.5 + p).sin() * 5.0, ground - (4.0 + 12.0 * hash(i * 7 + 1)) * unit + (time * 0.7 + p).cos() * 3.0);
                b.glow(px, py, 3.0, [0.80, 1.0, 0.36], 0.8 * (1.0 - day / 0.3).max(0.0) * (0.5 + 0.5 * (time * 1.7 + p).sin()));
            }
        }
        Land::Rainy => {
            // ぬれた道に町の灯りが揺れ、道ばたにあじさいが咲く。
            for y in ground as i32 + 1..bottom {
                for x in l..r {
                    let ripple = ((x as f32 * 0.33 + (y as f32 * 0.9 + time * 1.3).sin() * 1.5) * 0.7).sin();
                    if ripple > 0.55 {
                        b.light(x, y, mix([0.56, 0.44, 0.96], [0.52, 0.66, 0.74], day), 0.16);
                    }
                }
            }
            for i in 0..((r - l) as f32 / (7.0 * unit)) as u32 {
                let x = l as f32 + (i as f32 + 0.5) * 7.0 * unit;
                let hue = [[0.42, 0.46, 0.96], [0.70, 0.46, 0.92], [0.44, 0.70, 0.96]][i as usize % 3].map(|v| v * (0.42 + 0.55 * day));
                b.disc(x, ground - 0.6 * unit, 2.4 * unit, mix([0.05, 0.13, 0.12], [0.16, 0.36, 0.26], day));
                for (dx, dy) in [(-1.4, -1.8), (1.4, -1.5), (0.0, -3.0)] {
                    b.disc(x + dx * unit, ground + dy * unit, 1.1 * unit, hue);
                }
            }
        }
    }
}

/// 場所の遠景。範囲に合わせて伸び縮みするので、町の小窓と大きな画面で同じ絵になる。
pub fn street(b: &mut Brush, place: usize, land: Land, t: f32, air: Air, time: f32, ground: f32) {
    let (l, top, r, bottom) = b.clip;
    let (x0, w, h) = (l as f32, (r - l) as f32, ground - top as f32);
    let day = daylight(t);
    let at = |fx: f32| x0 + w * fx;
    let up = |fy: f32| ground - h * fy;
    let far = land.haze(mix([0.075, 0.085, 0.155], [0.24, 0.31, 0.40], day), day);
    let mid = land.haze(mix([0.105, 0.110, 0.185], [0.30, 0.34, 0.42], day), day);
    let lamp = mix([1.0, 0.80, 0.42], [0.50, 0.56, 0.62], day);
    let unit = (h / 40.0).max(1.0);
    let window = |b: &mut Brush, x: f32, y: f32, on: bool| {
        let c = if on { lamp } else { mid.map(|v| v * 0.72) };
        b.block(x, y, x + 2.0 * unit, y + 2.4 * unit, c);
    };
    above(b, land, day, time, air.clear());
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
        6 => {
            // ゲレンデと、上っていくリフト。
            let (snow, shade) = (mix([0.34, 0.39, 0.54], [0.90, 0.94, 1.0], day), mix([0.22, 0.26, 0.40], [0.66, 0.74, 0.88], day));
            for x in l..r {
                let u = (x - l) as f32 / w;
                let ridge = up(0.80 - 0.52 * u + 0.03 * (u * 17.0).sin());
                for y in ridge as i32..ground as i32 {
                    let track = ((x as f32 * 0.5 + y as f32) / unit * 0.55).sin() > 0.86;
                    b.dot(x, y, if track { shade } else { snow });
                }
            }
            let rope = |u: f32| up(0.98 - 0.50 * u);
            b.line((x0, rope(0.0)), (r as f32, rope(1.0)), far.map(|v| v * 0.8));
            for q in 0..2 {
                let u = 0.24 + 0.46 * q as f32;
                b.block(at(u), rope(u) - unit, at(u) + unit, up(0.70 - 0.52 * u), far.map(|v| v * 0.7));
            }
            for q in 0..4 {
                let u = 1.0 - (time * 0.035 + q as f32 * 0.25).fract();
                let (cx, cy) = (at(u), rope(u));
                b.block(cx, cy, cx + 1.0, cy + 3.0 * unit, far.map(|v| v * 0.8));
                b.block(cx - 1.5 * unit, cy + 3.0 * unit, cx + 1.5 * unit, cy + 4.0 * unit, [0.94, 0.36, 0.34].map(|v| v * (0.55 + 0.45 * day)));
            }
            for q in 0..5 {
                let (x, tall) = (at([0.05, 0.42, 0.60, 0.86, 0.95][q]), h * (0.18 + 0.06 * hash(q as u32 + 700)));
                for d in 0..tall as i32 {
                    let half = d as f32 / tall * 2.8 * unit;
                    let c = if d % (3.0 * unit) as i32 == 0 { snow } else { mix([0.05, 0.11, 0.13], [0.14, 0.30, 0.28], day) };
                    b.block(x - half, ground - tall + d as f32, x + half + 1.0, ground - tall + d as f32 + 1.0, c);
                }
            }
        }
        7 => {
            // 湯屋と、立ちのぼる湯けむり。
            let wood = mix([0.17, 0.11, 0.11], [0.46, 0.32, 0.24], day);
            b.block(at(0.06), up(0.44), at(0.94), ground, wood);
            for (fy, half) in [(0.62, 0.54), (0.82, 0.36)] {
                let tall = h * 0.16;
                for d in 0..tall as i32 {
                    let k = d as f32 / tall;
                    let half = w * half * (0.62 + 0.38 * k * k);
                    b.block(at(0.5) - half, up(fy) + d as f32, at(0.5) + half, up(fy) + d as f32 + 1.0, far.map(|v| v * 0.75));
                }
            }
            b.block(at(0.26), up(0.67), at(0.74), up(0.62), wood);
            for q in 0..6 {
                window(b, at(0.12 + 0.135 * q as f32), up(0.38), q != 2);
            }
            for q in 0..5 {
                let x = at(0.36 + 0.056 * q as f32);
                let flap = (time * 1.4 + q as f32).sin() * 0.5;
                b.block(x, up(0.24), x + w * 0.05, up(0.10) + flap, [0.16, 0.30, 0.62].map(|v| v * (0.7 + 0.4 * day)));
            }
            for q in 0..9 {
                let k = (time * 0.13 + hash(q + 800)).fract();
                let x = at(0.12 + 0.76 * hash(q + 820)) + (k * 5.0 + q as f32).sin() * 3.0 * unit;
                b.glow(x, up(0.70 + 0.30 * k), (3.0 + 4.0 * k) * unit, [0.80, 0.84, 0.92], 0.34 * (1.0 - k) * (0.6 + 0.4 * day));
            }
        }
        8 => {
            // 市場。縞の日よけと、山積みの果物。
            for q in 0..7 {
                let tall = 0.52 + 0.18 * hash(q + 900);
                b.block(at(0.15 * q as f32 - 0.02), up(tall), at(0.15 * q as f32 + 0.13), ground, if q % 2 == 0 { far } else { mid });
                window(b, at(0.15 * q as f32 + 0.03), up(tall - 0.08), hash(q + 910) > 0.4);
            }
            for q in 0..3 {
                let (a, z) = (at(0.02 + 0.33 * q as f32), at(0.32 + 0.33 * q as f32));
                let hue = [[0.94, 0.34, 0.30], [0.16, 0.66, 0.62], [0.96, 0.70, 0.22]][q].map(|v| v * (0.50 + 0.50 * day));
                b.block(a + unit, up(0.34), z - unit, ground, [0.12, 0.09, 0.12]);
                b.glow((a + z) / 2.0, up(0.26), 7.0 * unit, [1.0, 0.72, 0.36], 0.55 * (1.0 - 0.8 * day));
                for x in a as i32..z as i32 {
                    let stripe = ((x as f32 - a) / (2.4 * unit)) as i32 % 2 == 0;
                    let hem = ((x as f32 - a) / (2.4 * unit)).fract();
                    b.block(x as f32, up(0.42), x as f32 + 1.0, up(0.30) + (hem * PI).sin() * unit, if stripe { hue } else { WHITE.map(|v| v * (0.45 + 0.5 * day)) });
                }
                b.block(a, up(0.13), z, ground, mix([0.20, 0.13, 0.12], [0.52, 0.36, 0.24], day));
                for k in 0..6 {
                    let fruit = [[1.0, 0.60, 0.16], [0.62, 0.82, 0.24], [0.92, 0.28, 0.32], [1.0, 0.82, 0.28]][(k + q) % 4];
                    b.disc(a + (z - a) * (0.12 + 0.15 * k as f32), up(0.15) - (k % 2) as f32 * unit * 0.6, 1.1 * unit, fruit.map(|v| v * (0.62 + 0.38 * day)));
                }
            }
        }
        9 => {
            // 岬の灯台。夜は光が海をなでる。
            let sea = up(0.30);
            for y in sea as i32..ground as i32 {
                let d = (y as f32 - sea) / (ground - sea);
                for x in l..r {
                    let wave = ((x as f32 * 0.30 / unit - time * 1.2 + d * 8.0).sin() * (d * 18.0 + time).sin()).max(0.0);
                    b.dot(x, y, mix(mix([0.05, 0.11, 0.24], [0.12, 0.46, 0.60], day), [0.42, 0.62, 0.68], 0.35 * wave));
                }
            }
            let (cx, head) = (at(0.30), up(0.84));
            for y in up(0.34) as i32..ground as i32 {
                let k = (y as f32 - up(0.34)) / (ground - up(0.34));
                b.block(x0, y as f32, at(0.42 + 0.16 * k), y as f32 + 1.0, mix([0.08, 0.15, 0.13], [0.30, 0.52, 0.32], day));
            }
            for y in head as i32..up(0.30) as i32 {
                let k = (y as f32 - head) / (up(0.30) - head);
                let band = (k * 5.0) as i32 % 2 == 1;
                b.block(cx - (2.2 + 1.6 * k) * unit, y as f32, cx + (2.2 + 1.6 * k) * unit, y as f32 + 1.0, if band { [0.88, 0.30, 0.28] } else { WHITE }.map(|v| v * (0.48 + 0.5 * day)));
            }
            b.block(cx - 2.0 * unit, head - 3.0 * unit, cx + 2.0 * unit, head, [1.0, 0.90, 0.60]);
            b.block(cx - 2.8 * unit, head - 4.0 * unit, cx + 2.8 * unit, head - 3.0 * unit, [0.70, 0.24, 0.24]);
            let (lit, turn) = (1.0 - (day * 2.2).min(1.0), (time * 0.55).cos());
            if lit > 0.0 {
                b.glow(cx, head - 1.5 * unit, 9.0 * unit, [1.0, 0.92, 0.66], 0.7 * lit);
                for d in 0..(w * turn.abs()) as i32 {
                    let k = d as f32 / w;
                    for s in -((1.0 + 5.0 * k) * unit) as i32..=((1.0 + 5.0 * k) * unit) as i32 {
                        b.light((cx + d as f32 * turn.signum()) as i32, (head - 1.5 * unit) as i32 + s, [1.0, 0.92, 0.66], 0.24 * lit * (1.0 - k));
                    }
                }
            }
        }
        10 => {
            // 鳥居の奥へ続く石段と、灯籠。
            let wood = mix([0.05, 0.10, 0.11], [0.15, 0.32, 0.25], day);
            for q in 0..9 {
                let x = at(0.01 + 0.123 * q as f32);
                b.disc(x, up(0.62 + 0.22 * hash(q + 1000)), h * 0.17, if q % 2 == 0 { wood } else { wood.map(|v| v * 1.25) });
            }
            b.block(x0, up(0.62), r as f32, ground, wood.map(|v| v * 0.8));
            for q in 0..9 {
                let k = q as f32 / 9.0;
                let half = w * (0.07 + 0.13 * k);
                b.block(at(0.33) - half, up(0.52 - 0.52 * k), at(0.33) + half, up(0.52 - 0.52 * (k + 0.111)), mid.map(|v| v * (0.86 + 0.34 * (q % 2) as f32)));
            }
            let red = [0.88, 0.28, 0.20].map(|v| v * (0.55 + 0.45 * day));
            for side in [-1.0, 1.0] {
                b.block(at(0.33) + side * w * 0.21 - unit, up(0.76), at(0.33) + side * w * 0.21 + unit, ground, red);
                let x = at(0.33) + side * w * 0.29;
                b.glow(x, up(0.24), 6.0 * unit, [1.0, 0.66, 0.30], 0.75 * (1.0 - 0.85 * day));
                b.block(x - 1.5 * unit, up(0.28), x + 1.5 * unit, up(0.20), lamp);
                b.block(x - 0.5 * unit, up(0.20), x + 0.5 * unit, ground, mid);
            }
            b.block(at(0.06), up(0.68), at(0.60), up(0.64), red);
            for x in at(0.01) as i32..at(0.65) as i32 {
                let bend = ((x as f32 - at(0.33)) / (w * 0.32)).powi(2) * 2.0 * unit;
                b.block(x as f32, up(0.80) - bend, x as f32 + 1.0, up(0.75) - bend, red.map(|v| v * 0.86));
            }
        }
        11 => {
            // 港。荷を吊るクレーンと、波に揺れる船。
            let sea = up(0.26);
            for y in sea as i32..ground as i32 {
                for x in l..r {
                    let glint = ((x as f32 * 0.5 / unit + (y as f32 * 1.4 + time * 1.5).sin() * 2.0).sin() - 0.75).max(0.0);
                    b.dot(x, y, mix(mix([0.05, 0.09, 0.19], [0.20, 0.36, 0.44], day), lamp, glint * 1.6));
                }
            }
            let bob = (time * 0.9).sin() * unit * 0.6;
            let deck = up(0.34) + bob;
            for d in 0..(h * 0.14) as i32 {
                let k = d as f32 / (h * 0.14);
                b.block(at(0.04 + 0.05 * k), deck + d as f32, at(0.62 - 0.06 * k), deck + d as f32 + 1.0, if k > 0.62 { [0.62, 0.22, 0.22] } else { [0.16, 0.24, 0.36] }.map(|v| v * (0.7 + 0.6 * day)));
            }
            b.block(at(0.08), deck - h * 0.20, at(0.24), deck, WHITE.map(|v| v * (0.42 + 0.5 * day)));
            for q in 0..2 {
                window(b, at(0.10 + 0.07 * q as f32), deck - h * 0.16, true);
            }
            for q in 0..6 {
                let hue = [[0.80, 0.34, 0.28], [0.24, 0.52, 0.66], [0.82, 0.62, 0.26], [0.36, 0.58, 0.40]][(q * 5 % 7 % 4) as usize].map(|v| v * (0.45 + 0.5 * day));
                let (cx, cy) = (at(0.28 + 0.105 * (q % 3) as f32), deck - h * 0.075 * (q / 3) as f32);
                b.block(cx, cy - h * 0.07, cx + w * 0.098, cy, hue);
            }
            let leg = mix([0.26, 0.16, 0.12], [0.84, 0.46, 0.20], day);
            let (post, swing) = (at(0.80), 0.5 + 0.5 * (time * 0.22).sin());
            b.block(post, up(0.88), post + 1.4 * unit, ground, leg);
            b.block(at(0.95), up(0.88), at(0.95) + 1.4 * unit, ground, leg);
            b.block(at(0.26), up(0.90), at(1.0), up(0.87), leg);
            b.line((post, up(0.88)), (at(0.95), up(0.30)), leg);
            let hook = at(0.34 + 0.36 * swing);
            b.line((hook, up(0.87)), (hook, up(0.64)), far.map(|v| v * 1.3));
            b.block(hook - w * 0.045, up(0.64), hook + w * 0.045, up(0.57), [0.80, 0.34, 0.28].map(|v| v * (0.5 + 0.5 * day)));
            if (time * 0.8).fract() < 0.5 {
                b.glow(at(0.95), up(0.92), 4.0 * unit, RED, 0.7);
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
    below(b, land, day, time, ground, unit);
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
