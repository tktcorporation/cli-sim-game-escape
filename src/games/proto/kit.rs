//! 戦う試作が共有する描画の道具。色を塗り分けた絵、飛び散る粒、面の中に描く小さな数字。

use std::cell::RefCell;

use crate::dot_field::{mix, DotField, Rgb};

pub type Art = &'static [&'static str];

pub const WHITE: Rgb = [1.0, 0.98, 0.94];
pub const GOLD: Rgb = [1.0, 0.80, 0.36];
pub const BLOOD: Rgb = [1.0, 0.30, 0.26];

/// 絵の塗り分け。数字は地の色の濃淡 (9 が一番明るい)、`#` は白、
/// `s` 肌、`m` 金物、`c` 差し色、`k` 影。`.` は透ける。
#[derive(Clone, Copy)]
pub struct Paint {
    pub tone: Rgb,
    pub accent: Rgb,
    pub metal: Rgb,
    pub light: f32,
    /// 殴られた直後の白さ (0..1)。
    pub flash: f32,
}

impl Paint {
    pub fn of(tone: Rgb) -> Self {
        Self { tone, accent: [0.96, 0.84, 0.52], metal: [0.78, 0.84, 0.92], light: 1.0, flash: 0.0 }
    }

    fn pick(&self, c: u8) -> Option<Rgb> {
        let base = match c {
            b'#' => WHITE,
            b'0'..=b'9' => self.tone.map(|v| v * (c - b'0') as f32 / 9.0),
            b's' => [0.98, 0.80, 0.66],
            b'm' => self.metal,
            b'c' => self.accent,
            b'k' => [0.07, 0.06, 0.10],
            _ => return None,
        };
        Some(mix(base.map(|v| v * self.light), WHITE, self.flash))
    }
}

/// `cx` は横の中心、`foot` は足元。`scale` 倍の大きさで置く。
pub fn stamp(d: &mut DotField, art: &[&str], cx: f32, foot: f32, p: Paint, mirrored: bool, scale: i32) {
    let (w, h) = (art[0].len() as i32, art.len() as i32);
    let (left, top) = ((cx - (w * scale) as f32 / 2.0).round() as i32, foot.round() as i32 - h * scale);
    for (y, line) in art.iter().enumerate() {
        for (x, c) in line.bytes().enumerate() {
            let Some(c) = p.pick(c) else { continue };
            let x = if mirrored { w - 1 - x as i32 } else { x as i32 };
            for (dx, dy) in (0..scale * scale).map(|i| (i % scale, i / scale)) {
                d.set(left + x * scale + dx, top + y as i32 * scale + dy, c);
            }
        }
    }
}

/// 絵の形だけを1色で塗る。縁取りと、まだ見ぬ物の影に使う。
pub fn shade(d: &mut DotField, art: &[&str], cx: f32, foot: f32, c: Rgb, mirrored: bool, scale: i32) {
    let (w, h) = (art[0].len() as i32, art.len() as i32);
    let (left, top) = ((cx - (w * scale) as f32 / 2.0).round() as i32, foot.round() as i32 - h * scale);
    for (y, line) in art.iter().enumerate() {
        for (x, _) in line.bytes().enumerate().filter(|x| x.1 != b'.') {
            let x = if mirrored { w - 1 - x as i32 } else { x as i32 };
            for (dx, dy) in (0..scale * scale).map(|i| (i % scale, i / scale)) {
                d.set(left + x * scale + dx, top + y as i32 * scale + dy, c);
            }
        }
    }
}

/// 暗い縁を付けて置く。明るい景色の前でも形が読める。
pub fn stand(d: &mut DotField, art: &[&str], cx: f32, foot: f32, p: Paint, mirrored: bool, scale: i32) {
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        shade(d, art, cx + dx, foot + dy, [0.02, 0.02, 0.04], mirrored, scale);
    }
    stamp(d, art, cx, foot, p, mirrored, scale);
}

pub fn line(d: &mut DotField, a: (f32, f32), b: (f32, f32), c: Rgb, strength: f32) {
    let n = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0) as i32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        d.add((a.0 + (b.0 - a.0) * t).round() as i32, (a.1 + (b.1 - a.1) * t).round() as i32, c, strength);
    }
}

/// 折れ曲がる稲妻。
pub fn bolt(d: &mut DotField, a: (f32, f32), b: (f32, f32), c: Rgb, strength: f32, salt: u32) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 7.0).ceil().max(1.0) as u32;
    let mut from = a;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let off = if i == n { 0.0 } else { (hash(salt * 31 + i) - 0.5) * 9.0 };
        let to = (a.0 + (b.0 - a.0) * t + off * 0.5, a.1 + (b.1 - a.1) * t + off);
        line(d, from, to, c, strength);
        d.glow(to.0, to.1, 5.0, c, 0.35 * strength);
        from = to;
    }
}

pub fn ring(d: &mut DotField, x: f32, y: f32, r: f32, c: Rgb, strength: f32) {
    let n = (r * 6.3).max(8.0) as i32;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        d.add((x + a.cos() * r).round() as i32, (y + a.sin() * r).round() as i32, c, strength);
    }
}

pub fn bar(d: &mut DotField, x: f32, y: f32, w: i32, thick: i32, fill: f32, c: Rgb) {
    let left = (x - w as f32 / 2.0).round() as i32;
    for k in 0..w {
        let on = (k as f32 + 0.5) / (w as f32) < fill;
        (0..thick).for_each(|t| d.set(left + k, y as i32 + t, if on { c } else { [0.14, 0.13, 0.17] }));
    }
}

/// 動かない下地。同じ鍵の間は前に描いた絵を使い回す。
struct Backdrop {
    key: (u32, i32, i32),
    dots: Vec<Rgb>,
}

thread_local! {
    static BACKDROP: RefCell<Backdrop> = const { RefCell::new(Backdrop { key: (u32::MAX, 0, 0), dots: vec![] }) };
}

/// 上から `rows` 行を、動かない絵で埋める。`tag` が変わるまで `paint` は1度しか呼ばれない。
pub fn backdrop(d: &mut DotField, tag: u32, rows: i32, paint: impl Fn(i32, i32) -> Rgb) {
    let (w, rows) = (d.width() as i32, rows.clamp(0, d.height() as i32));
    BACKDROP.with_borrow_mut(|b| {
        if b.key != (tag, w, rows) {
            b.key = (tag, w, rows);
            b.dots = (0..rows).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| paint(x, y)).collect();
        }
        for (y, line) in b.dots.chunks_exact(w.max(1) as usize).enumerate() {
            d.row_mut(y).copy_from_slice(line);
        }
    });
}

/// 縦横に繰り返す床。`(ox, oy)` だけずらし、1点を `s` 倍に伸ばして敷き詰める。
pub fn tiled(d: &mut DotField, tag: u32, side: i32, (ox, oy): (i32, i32), s: i32, paint: impl Fn(i32, i32) -> Rgb) {
    BACKDROP.with_borrow_mut(|b| {
        if b.key != (tag, side, -1) {
            b.key = (tag, side, -1);
            b.dots = (0..side * side).map(|i| paint(i % side, i / side)).collect();
        }
        for y in 0..d.height() {
            let from = ((y as i32 / s + oy).rem_euclid(side) * side) as usize;
            let line = &b.dots[from..from + side as usize];
            for (x, dot) in d.row_mut(y).iter_mut().enumerate() {
                *dot = line[(x as i32 / s + ox).rem_euclid(side) as usize];
            }
        }
    });
}

/// 札の色に使う明るさを4段に粗くする。
///
/// 文字セルは1つ変わるだけで画面全体が塗り直されるので、毎コマ少しずつ
/// 変えると遅い端末で絵が止まる。
pub fn coarse(v: f32) -> f32 {
    (v * 4.0).ceil() / 4.0
}

/// 押せる札をゆっくり明滅させる、0か1。毎秒3回だけ変わる。
pub fn blink(time: f32) -> f32 {
    ((time * 3.0) as i32 % 2) as f32
}

pub fn hash(n: u32) -> f32 {
    crate::games::proto::jihan::art::hash(n)
}

/// 0..1 を虹の色にする。
pub fn rainbow(t: f32) -> Rgb {
    [0.0, 0.333, 0.667].map(|p| 0.55 + 0.45 * ((t + p) * std::f32::consts::TAU).cos())
}

// ── 小さな数字 ─────────────────────────────────────────

fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'G' => [0b111, 0b100, 0b101, 0b101, 0b111],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'E' => [0b111, 0b100, 0b111, 0b100, 0b111],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        _ => [0; 5],
    }
}

/// 画面に飛ばす数字は、桁より勢いが伝わればよいので4文字までに縮める。
pub fn brief(n: f64) -> String {
    const UNITS: [(f64, char); 7] = [(1e21, 'Z'), (1e18, 'E'), (1e15, 'P'), (1e12, 'T'), (1e9, 'G'), (1e6, 'M'), (1e3, 'K')];
    for (size, name) in UNITS {
        if n >= size {
            let v = n / size;
            return if v < 10.0 { format!("{v:.1}{name}") } else { format!("{v:.0}{name}") };
        }
    }
    format!("{:.0}", n.max(1.0))
}

pub fn digits(d: &mut DotField, x: f32, y: f32, text: &str, c: Rgb, scale: i32) {
    let wide = text.chars().count() as i32 * 4 * scale - scale;
    let mut left = x.round() as i32 - wide / 2;
    for ch in text.chars() {
        let bits = glyph(ch);
        for (row, line) in bits.into_iter().enumerate() {
            for col in 0..3 {
                if line >> (2 - col) & 1 == 1 {
                    for (dx, dy) in (0..scale * scale).map(|i| (i % scale, i / scale)) {
                        let (px, py) = (left + col * scale + dx, y as i32 + row as i32 * scale + dy);
                        d.cover(px + 1, py + 1, [0.0; 3], 0.6);
                        d.set(px, py, c);
                    }
                }
            }
        }
        left += 4 * scale;
    }
}

// ── 粒 ─────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct Spark {
    at: (f32, f32),
    go: (f32, f32),
    fall: f32,
    age: f32,
    life: f32,
    tone: Rgb,
    size: i32,
}

#[derive(Clone)]
struct Number {
    at: (f32, f32),
    text: String,
    tone: Rgb,
    age: f32,
    scale: i32,
}

/// 飛び散る粒・数字・画面の揺れ。位置は遊びの座標 (縦は上が正) のまま持ち、描く時に面へ写す。
#[derive(Default)]
pub struct Fx {
    sparks: Vec<Spark>,
    numbers: Vec<Number>,
    rings: Vec<(f32, f32, f32, f32, Rgb)>,
    pub shake: f32,
    pub flash: f32,
    dice: u32,
}

impl Fx {
    /// これ以上は重なって見分けがつかない。
    const MOST: (usize, usize) = (420, 26);

    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(1);
        hash(self.dice)
    }

    pub fn burst(&mut self, at: (f32, f32), tone: Rgb, n: u32, speed: f32) {
        for _ in 0..n {
            if self.sparks.len() >= Self::MOST.0 {
                return;
            }
            let a = self.roll() * std::f32::consts::TAU;
            let v = speed * (0.3 + 0.7 * self.roll());
            let life = 0.3 + 0.5 * self.roll();
            let size = if self.roll() < 0.35 { 2 } else { 1 };
            self.sparks.push(Spark { at, go: (a.cos() * v, a.sin() * v + speed * 0.4), fall: speed * 1.6, age: 0.0, life, tone, size });
        }
    }

    pub fn puff(&mut self, at: (f32, f32), go: (f32, f32), tone: Rgb, life: f32) {
        if self.sparks.len() < Self::MOST.0 {
            self.sparks.push(Spark { at, go, fall: 0.0, age: 0.0, life, tone, size: 1 });
        }
    }

    pub fn ring(&mut self, at: (f32, f32), reach: f32, tone: Rgb) {
        if self.rings.len() < 24 {
            self.rings.push((at.0, at.1, reach, 0.0, tone));
        }
    }

    pub fn number(&mut self, at: (f32, f32), n: f64, tone: Rgb, scale: i32) {
        self.say(at, brief(n), tone, scale);
    }

    /// 数字に印を付けて飛ばす。
    pub fn say(&mut self, at: (f32, f32), text: String, tone: Rgb, scale: i32) {
        if self.numbers.len() >= Self::MOST.1 {
            self.numbers.remove(0);
        }
        let at = (at.0 + (self.roll() - 0.5) * 8.0, at.1 + self.roll() * 14.0);
        self.numbers.push(Number { at, text, tone, age: 0.0, scale });
    }

    pub fn step(&mut self, dt: f32) {
        for s in &mut self.sparks {
            s.age += dt;
            s.at = (s.at.0 + s.go.0 * dt, s.at.1 + s.go.1 * dt);
            s.go.1 -= s.fall * dt;
        }
        self.sparks.retain(|s| s.age < s.life);
        self.numbers.iter_mut().for_each(|n| n.age += dt);
        self.numbers.retain(|n| n.age < 0.75);
        self.rings.iter_mut().for_each(|r| r.3 += dt / 0.4);
        self.rings.retain(|r| r.3 < 1.0);
        self.shake = (self.shake - dt * 3.0).max(0.0);
        self.flash = (self.flash - dt * 3.5).max(0.0);
    }

    pub fn jolt(&self, time: f32) -> (f32, f32) {
        let k = self.shake * self.shake * 5.0;
        ((time * 71.0).sin() * k, (time * 53.0).cos() * k * 0.6)
    }

    pub fn draw(&self, d: &mut DotField, to: impl Fn((f32, f32)) -> (f32, f32)) {
        for r in &self.rings {
            let (x, y) = to((r.0, r.1));
            ring(d, x, y, r.2 * (1.0 - (1.0 - r.3).powi(3)), r.4, 1.3 * (1.0 - r.3));
        }
        for s in &self.sparks {
            let (x, y) = to(s.at);
            let k = 1.4 * (1.0 - s.age / s.life);
            for (dx, dy) in (0..s.size * s.size).map(|i| (i % s.size, i / s.size)) {
                d.add(x as i32 + dx, y as i32 + dy, s.tone, k);
            }
        }
        for n in &self.numbers {
            let (x, y) = to(n.at);
            let up = 14.0 * (1.0 - (1.0 - n.age / 0.75).powi(2));
            let fade = ((0.75 - n.age) / 0.25).min(1.0);
            digits(d, x, y - up, &n.text, n.tone.map(|c| c * fade), n.scale);
        }
        if self.flash > 0.0 {
            for y in 0..d.height() as i32 {
                (0..d.width() as i32).for_each(|x| d.add(x, y, WHITE, self.flash * 0.35));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flying_numbers_stay_short() {
        for (n, want) in [(0.2, "1"), (999.0, "999"), (1_234.0, "1.2K"), (56_789.0, "57K"), (3.2e12, "3.2T"), (4.0e22, "40Z")] {
            assert_eq!(brief(n), want);
        }
    }

    #[test]
    fn a_crowded_screen_keeps_the_grains_within_reason() {
        let mut fx = Fx::default();
        (0..200).for_each(|_| fx.burst((0.0, 0.0), GOLD, 40, 30.0));
        (0..99).for_each(|_| fx.number((0.0, 0.0), 5.0, GOLD, 1));
        assert!(fx.sparks.len() <= Fx::MOST.0 && fx.numbers.len() <= Fx::MOST.1);
        (0..90).for_each(|_| fx.step(1.0 / 60.0));
        assert!(fx.sparks.is_empty() && fx.numbers.is_empty());
    }
}
