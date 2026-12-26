//! ひろがる街 — 地面、駒、相性の景色、性質の印を点描の面へ描く。

use std::f32::consts::TAU;

use super::data::*;
use super::sprite::{self, Art, SIZE};
use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::kit::{self, hash, GOLD, WHITE};

/// 世界を写す窓。`c` は1マスの点の数、`h` は地図に使う縦の点。
#[derive(Clone, Copy, Debug, Default)]
pub struct Cam {
    pub x: f32,
    pub y: f32,
    pub c: f32,
    pub w: f32,
    pub h: f32,
}

impl Cam {
    pub fn to(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.x) * self.c + self.w / 2.0, (y - self.y) * self.c + self.h / 2.0)
    }

    pub fn from(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.w / 2.0) / self.c + self.x, (y - self.h / 2.0) / self.c + self.y)
    }

    /// マスの中心。
    pub fn cell(&self, cell: usize) -> (f32, f32) {
        self.to((cell % SIDE) as f32 + 0.5, (cell / SIDE) as f32 + 0.5)
    }

    fn sees(&self, x: f32, y: f32) -> bool {
        x > -self.c * 1.5 && y > -self.c * 1.5 && x < self.w + self.c * 1.5 && y < self.h + self.c * 1.5
    }

    /// 1マス18点を基準にした大きさ。
    pub fn unit(&self) -> f32 {
        self.c / 18.0
    }
}

pub fn visible(cam: &Cam, cell: usize) -> bool {
    let (x, y) = cam.cell(cell);
    cam.sees(x, y)
}

/// マスの見え方。
#[derive(Clone, Copy, PartialEq)]
pub enum Veil {
    Open,
    /// 買える土地。中の物は影だけ見える。
    Sale { rich: bool },
    /// まだ先の土地。
    Far,
    /// 画面が引くまで、あることすら分からない。
    Hidden,
}

fn soil(b: Biome) -> (Rgb, Rgb) {
    match b {
        Biome::Town => ([0.20, 0.30, 0.22], [0.27, 0.38, 0.26]),
        Biome::Sea => ([0.42, 0.37, 0.28], [0.52, 0.46, 0.34]),
        Biome::Mountain => ([0.34, 0.37, 0.44], [0.50, 0.55, 0.64]),
        Biome::Forest => ([0.13, 0.23, 0.22], [0.18, 0.31, 0.25]),
        Biome::Stars => ([0.20, 0.17, 0.36], [0.30, 0.24, 0.48]),
    }
}

/// 地面。`glare` は夜の深さ (0 夜 〜 1 夕暮れ)。
pub fn ground(d: &mut DotField, cam: &Cam, veil: &[Veil], sea: &dyn Fn(usize) -> bool, time: f32, glare: f32) {
    let blink = 0.5 + 0.5 * (time * 3.2).sin();
    let light = 0.80 + 0.40 * glare;
    let columns: Vec<(i32, f32, u32)> = (0..cam.w as i32)
        .map(|x| {
            let wx = cam.from(x as f32 + 0.5, 0.0).0;
            (wx.floor() as i32, wx.rem_euclid(1.0), (wx * 18.0).floor() as i32 as u32)
        })
        .collect();
    let line = 0.9 / cam.c;
    for y in 0..cam.h as usize {
        let wy = cam.from(0.0, y as f32 + 0.5).1;
        let (cy, fy, gy) = (wy.floor() as i32, wy.rem_euclid(1.0), (wy * 18.0).floor() as i32 as u32);
        if cy < 0 || cy >= SIDE as i32 {
            continue;
        }
        let row = d.row_mut(y);
        for (dot, &(cx, fx, gx)) in row.iter_mut().zip(&columns) {
            if cx < 0 || cx >= SIDE as i32 {
                continue;
            }
            let cell = cy as usize * SIDE + cx as usize;
            let v = veil[cell];
            if v == Veil::Hidden {
                continue;
            }
            let grain = noise(gx, gy);
            let wet = sea(cell);
            let mut c = if wet {
                let swell = ((gx as f32 * 0.31 + time * 1.3).sin() + (gy as f32 * 0.47 - time * 0.9 + gx as f32 * 0.12).sin()) * 0.5;
                mix([0.05, 0.17, 0.40], [0.20, 0.48, 0.76], 0.30 + 0.30 * swell + 0.25 * grain)
            } else {
                let (lo, hi) = soil(biome(cell));
                mix(lo, hi, if grain > 0.93 { 1.4 } else { grain * 0.8 })
            };
            let keep = match v {
                Veil::Open => light,
                Veil::Sale { rich } => {
                    if rich {
                        0.52 + 0.12 * blink
                    } else {
                        0.44
                    }
                }
                _ => if cam.c < 10.0 { 0.52 } else { 0.28 },
            };
            c = c.map(|k| k * keep);
            // 区画の線。土地の境だけを光らせ、マスの境は控えめに刻む。
            let edge = |near: bool, dx: i32, dy: i32| near && other_plot(cell, dx, dy);
            let border = edge(fx < line * 1.4, -1, 0) || edge(fx > 1.0 - line * 1.4, 1, 0) || edge(fy < line * 1.4, 0, -1) || edge(fy > 1.0 - line * 1.4, 0, 1);
            match v {
                Veil::Sale { rich } if border => c = mix(c, if rich { GOLD } else { [0.52, 0.56, 0.62] }, if rich { 0.5 + 0.4 * blink } else { 0.5 }),
                Veil::Open if !wet && (fx < line || fy < line) => c = c.map(|k| k * 0.84),
                _ => {}
            }
            *dot = c;
        }
    }
}

fn other_plot(cell: usize, dx: i32, dy: i32) -> bool {
    let (x, y) = ((cell % SIDE) as i32 + dx, (cell / SIDE) as i32 + dy);
    if x < 0 || y < 0 || x >= SIDE as i32 || y >= SIDE as i32 {
        return true;
    }
    plot(y as usize * SIDE + x as usize) != plot(cell)
}

fn noise(x: u32, y: u32) -> f32 {
    thread_local! {
        static GRAIN: Vec<f32> = (0..4096).map(|i| hash(i * 7 + 13)).collect();
    }
    GRAIN.with(|g| g[(((y & 63) << 6) | (x & 63)) as usize])
}

// ── 駒 ─────────────────────────────────────────────────

/// 絵を好きな大きさで置く。縮める時は点を平均して、遠目でも色が濁らないようにする。
/// `lean` は頂上の横ずれ (点)。
fn blit(d: &mut DotField, art: &Art, cx: f32, foot: f32, size: f32, lean: f32, dye: impl Fn(Rgb) -> Rgb) {
    let n = size.round().max(1.0) as i32;
    let left = (cx - n as f32 / 2.0).round();
    let top = foot.round() as i32 - n;
    let ratio = SIZE as f32 / n as f32;
    for y in 0..n {
        let shift = (lean * (1.0 - y as f32 / n as f32)).round();
        let (y0, y1) = ((y as f32 * ratio) as usize, (((y + 1) as f32 * ratio).ceil() as usize).min(SIZE));
        for x in 0..n {
            let (x0, x1) = ((x as f32 * ratio) as usize, (((x + 1) as f32 * ratio).ceil() as usize).min(SIZE));
            if n >= SIZE as i32 {
                if let Some(c) = sprite::ink(art[y0].as_bytes()[x0]) {
                    d.set(left as i32 + x + shift as i32, top + y, dye(c));
                }
                continue;
            }
            let (mut sum, mut hit, mut all) = ([0.0; 3], 0.0f32, 0.0f32);
            for line in &art[y0..y1.max(y0 + 1)] {
                for &b in &line.as_bytes()[x0..x1.max(x0 + 1)] {
                    all += 1.0;
                    if let Some(c) = sprite::ink(b) {
                        hit += 1.0;
                        sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
                    }
                }
            }
            if hit * 2.0 > all {
                d.cover(left as i32 + x + shift as i32, top + y, dye(sum.map(|v| v / hit * 1.12)), (hit / all).min(1.0));
            }
        }
    }
}

/// 岩で囲った水面。
fn pool(d: &mut DotField, cx: f32, cy: f32, c: f32, time: f32, dark: f32, spring: bool) {
    let (rx, ry) = (c * 0.45, c * 0.36);
    let cy = cy + c * 0.06;
    for y in (cy - ry - 1.0) as i32..=(cy + ry + 1.0) as i32 {
        for x in (cx - rx - 1.0) as i32..=(cx + rx + 1.0) as i32 {
            let (u, v) = ((x as f32 - cx) / rx, (y as f32 - cy) / ry);
            let r = u * u + v * v;
            if r > 1.0 {
                continue;
            }
            let rim = r > 1.0 - 5.5 / c.max(6.0);
            let ink = if rim {
                let k = if (x / 2 + y / 2) % 2 == 0 { 0.62 } else { 0.42 };
                [k, k * 1.02, k * 1.1]
            } else {
                let swell = ((x as f32 * 0.6 + time * 2.0).sin() + (y as f32 * 0.9 - time * 1.4).sin()) * 0.5;
                let deep: Rgb = if spring { [0.16, 0.50, 0.72] } else { [0.13, 0.40, 0.78] };
                mix(deep, [0.62, 0.92, 1.0], 0.22 + 0.26 * swell - 0.12 * v)
            };
            d.set(x, y, ink.map(|k| k * dark));
        }
    }
    if spring {
        // 湧き出す水の輪で、池と見分ける。
        for k in 0..3 {
            let t = (time * 0.5 + k as f32 / 3.0).fract();
            kit::ring(d, cx, cy, c * 0.26 * t, [0.8, 0.96, 1.0], 0.5 * (1.0 - t));
        }
    }
}

/// 置いてある駒の様子。
#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// 頂上の横ずれ。惜しい相手の方へ傾く。
    pub lean: f32,
    /// 置いた直後の弾み (1 → 0)。
    pub hop: f32,
    pub asleep: bool,
    /// つままれて浮いている高さ (点)。
    pub lift: f32,
}

pub fn piece(d: &mut DotField, k: Kind, cx: f32, cy: f32, c: f32, time: f32, p: Pose) {
    let dark = if p.asleep { 0.46 } else { 1.0 };
    let squash = 1.0 + 0.22 * (p.hop * 9.0).sin() * p.hop;
    let size = c * 0.9 * squash;
    let foot = cy + c * 0.46 - p.lift;
    if p.lift > 0.0 {
        shadow(d, cx, cy + c * 0.40, c * 0.36, 0.5);
    }
    let dye = |ink: Rgb| if p.asleep { mix(ink.map(|v| v * dark), [0.16, 0.18, 0.30], 0.45) } else { ink };
    match sprite::art(k) {
        Some(art) => {
            let sway = if p.asleep { 0.0 } else { breeze(k, time, cx) };
            blit(d, art, cx, foot, size, p.lean + sway * c / 18.0, dye);
        }
        None if k == Kind::Sea => {}
        None => pool(d, cx + p.lean * 0.5, cy - p.lift, size / 0.9, time, dark, k == Kind::Spring),
    }
    if p.asleep || c < 10.0 {
        return;
    }
    let u = c / 18.0;
    for t in k.traits() {
        match t {
            Trait::Light => d.glow(cx, foot - c * 0.62, c * 1.05, [1.0, 0.76, 0.36], 0.42 + 0.03 * (time * 7.0 + cx).sin()),
            Trait::Fire => d.glow(cx, foot - c * 0.26, c * 0.62, [1.0, 0.42, 0.14], 0.36 + 0.10 * (time * 11.0 + cx).sin()),
            Trait::Sound => {
                // 打つたびに音の輪が広がる。
                let t = (time * 0.7 + hash(cx as u32 + 5)).fract();
                if t < 0.55 {
                    kit::ring(d, cx, foot - c * 0.5, c * (0.30 + 0.34 * t / 0.55), Trait::Sound.tone(), 0.42 * (1.0 - t / 0.55));
                }
            }
            Trait::Wind => {
                for k in 0..2 {
                    let t = (time * 0.6 + k as f32 * 0.5 + hash(cy as u32)).fract();
                    let (x, y) = (cx - c * 0.55 + c * 1.1 * t, foot - c * (0.72 - 0.34 * k as f32) + (t * 9.0).sin() * u * 1.4);
                    kit::line(d, (x - 4.0 * u, y), (x, y), Trait::Wind.tone(), 0.5 * (t * (1.0 - t) * 4.0));
                }
            }
            Trait::Weird => d.glow(cx + (time * 1.3).sin() * c * 0.2, foot - c * 0.7, c * 0.5, Trait::Weird.tone(), 0.22),
            _ => {}
        }
    }
}

/// 風で揺れる物だけが、わずかに揺れる。
fn breeze(k: Kind, time: f32, salt: f32) -> f32 {
    let slow = (time * 1.4 + salt * 0.05).sin();
    match k {
        Kind::Tree | Kind::Palm => slow * 0.7,
        Kind::Pinwheel | Kind::Kite | Kind::Boat => slow * 1.2,
        _ => 0.0,
    }
}

/// まだ開いていない土地の物。形だけが見える。
pub fn silhouette(d: &mut DotField, k: Kind, cx: f32, cy: f32, c: f32, rich: bool) {
    let ink = if rich { [0.03, 0.03, 0.06] } else { [0.02, 0.02, 0.04] };
    match sprite::art(k) {
        Some(art) => blit(d, art, cx, cy + c * 0.46, c * 0.9, 0.0, |_| ink),
        None if k == Kind::Sea => {}
        None => shadow(d, cx, cy + c * 0.06, c * 0.45, 0.9),
    }
}

fn shadow(d: &mut DotField, cx: f32, cy: f32, r: f32, strength: f32) {
    for y in (cy - r * 0.6) as i32..=(cy + r * 0.6) as i32 {
        for x in (cx - r) as i32..=(cx + r) as i32 {
            if ((x as f32 - cx) / r).powi(2) + ((y as f32 - cy) / (r * 0.6)).powi(2) < 1.0 {
                d.cover(x, y, [0.02, 0.02, 0.04], strength);
            }
        }
    }
}

/// 足元に並ぶ、重なった相性の数。3つで満開。
pub fn pips(d: &mut DotField, cx: f32, cy: f32, c: f32, n: u32, bloom: u32, time: f32) {
    let u = (c / 18.0).round().max(1.0);
    if c < 10.0 {
        if n >= bloom {
            d.glow(cx, cy, c * 0.8, GOLD, 0.45);
        }
        return;
    }
    if n >= bloom {
        for k in 0..6 {
            let a = time * 1.1 + k as f32 / 6.0 * TAU;
            let (x, y) = (cx + a.cos() * c * 0.47, cy + c * 0.34 + a.sin() * c * 0.15);
            d.glow(x, y, 2.6 * u, kit::rainbow(time * 0.2 + k as f32 / 6.0), 0.9);
        }
    }
    let y = (cy + c * 0.46) as i32;
    let left = cx - (n as f32 * 3.0 - 1.0) * u / 2.0;
    for k in (0..n).filter(|_| n < bloom) {
        let x = (left + k as f32 * 3.0 * u).round() as i32;
        for (dx, dy) in (0..(2 * u as i32).pow(2)).map(|i| (i % (2 * u as i32), i / (2 * u as i32))) {
            d.set(x + dx, y + dy, [1.0, 0.92, 0.70]);
        }
    }
}

// ── 小さな役者 ─────────────────────────────────────────

const PERSON: [&str; 5] = [".ss.", ".ss.", "3993", ".99.", ".kk."];
const PENGUIN: [&str; 6] = [".kk.", "k#kc", "k##k", "k##k", "k##k", ".cc."];
const WHALE: [&str; 6] = ["..9999....9", ".999999..99", "99k9999999.", "9999999999.", "########9..", ".######...."];
const BALLOON: [&str; 9] = ["..999..", ".9#939.", "9##9399", "99#9399", ".99399.", "..999..", "...m...", "..mmm..", "..ccc.."];
const SAIL: [&str; 6] = ["..#..", ".##m.", "###mm", "..k..", "99999", ".999."];
const NOTE: [&str; 5] = [".##", ".#.", ".#.", "##.", "##."];
const SHORT_SNOWMAN: [&str; 7] = [".999.", ".###.", ".#k#c", "#####", "#####", "#####", ".###."];
const MERMAID: [&str; 6] = [".cc...", ".cs...", ".ss..9", ".ss.99", "..999.", "..99.."];
const SAUCER: [&str; 5] = ["...###...", "..#mm##..", ".9999999.", "9c99c99c9", "..kkkkk.."];
const CAP: [&str; 4] = [".99.", "9#99", ".##.", ".##."];

fn stand(d: &mut DotField, art: &[&str], x: f32, y: f32, tone: Rgb, flip: bool, u: f32) {
    kit::stamp(d, art, x, y, kit::Paint::of(tone), flip, u.round().max(1.0) as i32);
}

pub fn person(d: &mut DotField, x: f32, y: f32, id: u32, hop: f32, flip: bool, u: f32) {
    let tone = kit::rainbow(hash(id * 13 + 3));
    stand(d, &PERSON, x, y - hop.abs() * 2.0 * u, tone, flip, u);
}

fn star(d: &mut DotField, x: f32, y: f32, c: Rgb, k: f32) {
    d.add(x as i32, y as i32, WHITE, k * 1.4);
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        d.add(x as i32 + dx, y as i32 + dy, c, k);
    }
    d.glow(x, y, 5.0, c, k * 0.5);
}

/// 相性が起こす景色。`a` と `b` は隣り合う2マスの中心、`c` は1マスの大きさ。
pub fn scene(d: &mut DotField, law: usize, a: (f32, f32), b: (f32, f32), c: f32, time: f32, salt: u32) {
    let u = c / 18.0;
    let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    if c < 10.0 {
        let tone = mix(LAWS[law].pair.0.tone(), LAWS[law].pair.1.tone(), 0.5);
        let beat = (time * 1.6 + hash(salt) * TAU).sin();
        d.glow(m.0, m.1, c * 0.55, tone, 0.30 + 0.16 * beat);
        return;
    }
    // 0..1 を巡る、粒ごとにずれた時計と、2マスの中の位置。
    let clock = |k: u32, pace: f32| (time * pace + hash(salt * 31 + k)).fract();
    let spot = |k: u32, wide: f32| (m.0 + (hash(salt * 17 + k * 5) - 0.5) * c * wide, m.1 + (hash(salt * 23 + k * 7) - 0.5) * c * wide);
    match law {
        0 => (0..9).for_each(|k| {
            let t = clock(k, 0.7);
            let (x, y) = spot(k + (time * 0.7 + hash(salt * 31 + k)) as u32 * 9, 1.6);
            star(d, x, y, if k % 2 == 0 { Trait::Light.tone() } else { Trait::Water.tone() }, (t * TAU / 2.0).sin() * 1.1);
        }),
        1 => (0..8).for_each(|k| {
            let (x, y) = spot(k, 1.3);
            let w = time * (0.5 + hash(k) * 0.5) + k as f32;
            let on = (0.5 + 0.5 * (time * 1.8 + k as f32 * 1.7).sin()).powi(2);
            d.glow(x + (w * 1.3).sin() * c * 0.3, y + (w * 1.7).cos() * c * 0.25, 3.6 * u, [0.76, 1.0, 0.40], 0.25 + 1.3 * on);
        }),
        2 => {
            for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
                let tone = kit::rainbow(time * 0.25 + k as f32 * 0.4);
                let foot = m.0 + side * c * 0.3 + (time * 1.4 + side).sin() * c * 0.2;
                (0..(c * 0.9) as i32).for_each(|y| {
                    let half = y as f32 * 0.16;
                    (-half as i32..=half as i32).for_each(|x| d.add(foot as i32 + x, (m.1 - c * 0.5) as i32 + y, tone, 0.22));
                });
            }
            (0..3).for_each(|k| person(d, m.0 + (k as f32 - 1.0) * 6.0 * u, m.1 + c * 0.42, salt + k, (time * 6.0 + k as f32 * 1.1).sin(), k % 2 == 0, u));
        }
        3 => (0..14).for_each(|k| {
            let (x, y) = spot(k, 1.7);
            let tone = [[1.0, 0.56, 0.74], [1.0, 0.88, 0.44], [1.0, 0.98, 0.96], [0.80, 0.60, 1.0]][k as usize % 4];
            let (x, y) = ((x + (time * 1.6 + k as f32).sin() * 0.7) as i32, y as i32);
            let n = u.round().max(1.0) as i32;
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                (0..n * n).for_each(|i| d.set(x + dx * n + i % n, y + dy * n + i / n, tone));
            }
            (0..n * n).for_each(|i| d.set(x + i % n, y + i / n, [1.0, 0.72, 0.24]));
        }),
        4 | 14 => {
            (0..9).for_each(|k| {
                let t = clock(k, 0.32);
                let (x, _) = spot(k, 1.0);
                let (x, y) = (x + (t * 5.0 + k as f32).sin() * 2.0 * u, m.1 + c * 0.25 - t * c * 0.95);
                puff(d, x, y, (2.0 + 3.6 * t) * u, [0.92, 0.95, 1.0], 0.34 * (1.0 - t));
            });
            if law == 14 {
                (0..12).for_each(|k| {
                    let t = clock(k + 40, 0.30);
                    let (x, _) = spot(k + 9, 1.8);
                    d.add((x + (time + k as f32).sin() * 3.0) as i32, (m.1 - c * 0.7 + t * c * 1.3) as i32, WHITE, 1.0 - t * 0.5);
                });
                person(d, m.0, m.1 + c * 0.36, salt, 0.0, false, u);
            }
        }
        5 => (0..16).for_each(|k| {
            let t = clock(k, 0.26);
            let (_, y) = spot(k, 1.3);
            let (x, y) = (m.0 - c + t * c * 2.0, y + (t * 9.0 + k as f32).sin() * 3.0 * u + t * 4.0 * u);
            let tone = if k % 3 == 0 { [1.0, 0.90, 0.94] } else { [1.0, 0.62, 0.76] };
            d.add(x as i32, y as i32, tone, 1.2 * (t * (1.0 - t) * 4.0).min(1.0));
            d.add(x as i32 + 1, y as i32, tone, 0.8 * (t * (1.0 - t) * 4.0).min(1.0));
        }),
        6 => (0..4).for_each(|k| {
            let t = clock(k, 0.24);
            let (x, y) = (m.0 - c * 0.8 + t * c * 1.6, m.1 - c * 0.1 + (t * 7.0 + k as f32 * 2.0).sin() * c * 0.28);
            let fade = (t * (1.0 - t) * 4.0).min(1.0);
            stand(d, &NOTE, x, y, WHITE.map(|v| v * fade), false, u);
            kit::line(d, (x - 9.0 * u, y - u), (x - 3.0 * u, y), Trait::Wind.tone(), 0.35 * fade);
        }),
        7 => {
            let t = clock(0, 0.10);
            let (x, y) = (m.0 + (t * TAU).sin() * c * 0.3, m.1 + c * 0.25 - (t * TAU / 2.0).sin() * c * 0.9);
            stand(d, &BALLOON, x, y, kit::rainbow(hash(salt)), false, u);
            d.glow(x, y - 2.0 * u, 5.0 * u, Trait::Fire.tone(), 0.5 + 0.3 * (time * 9.0).sin());
        }
        8 => {
            let (p, q) = ((m.0 - c * 0.7, m.1 - c * 0.42), (m.0 + c * 0.7, m.1 - c * 0.42));
            for k in 0..=6 {
                let t = k as f32 / 6.0;
                let (x, y) = (p.0 + (q.0 - p.0) * t, p.1 + (t * (1.0 - t) * 4.0) * 5.0 * u + (time * 2.0 + t * 4.0).sin() * 0.7);
                let tone = [[1.0, 0.36, 0.28], [1.0, 0.86, 0.40], [1.0, 0.56, 0.80]][k % 3];
                d.glow(x, y, 4.4 * u, tone, 1.3);
            }
            (0..4).for_each(|k| person(d, m.0 + (k as f32 - 1.5) * 6.0 * u, m.1 + c * 0.44, salt + k * 3, (time * 5.0 + k as f32).sin(), false, u));
        }
        9 => (0..22).for_each(|k| {
            let x = m.0 - c * 0.9 + k as f32 / 22.0 * c * 1.8;
            for row in 0..2 {
                let y = m.1 + (row as f32 - 0.3) * c * 0.34 + (k as f32 * 0.5 - time * 2.4 + row as f32).sin() * 2.2 * u;
                d.glow(x, y, 2.6 * u, [0.30, 0.86, 1.0], 0.5 + 0.5 * (k as f32 * 0.9 + time * 3.0).sin());
            }
        }),
        10 => (0..2).for_each(|k| {
            let t = clock(k, 0.09 + 0.03 * k as f32);
            let x = m.0 + (t * TAU).sin() * c * 0.75;
            stand(d, &SAIL, x, m.1 + (k as f32 * 0.36 + 0.02) * c, kit::rainbow(hash(salt + k)), (t * TAU).cos() < 0.0, u);
        }),
        11 => {
            let t = clock(0, 0.13);
            let up = (t * TAU / 2.0).sin();
            let y = m.1 + c * 0.42 - up * 4.0 * u;
            stand(d, &WHALE, m.0, y, [0.36, 0.56, 0.92], false, u);
            if t > 0.25 && t < 0.75 {
                (0..10).for_each(|k| {
                    let s = clock(k + 3, 1.1);
                    let a = (k as f32 / 9.0 - 0.5) * 1.6;
                    d.add((m.0 - 3.0 * u + a * s * 8.0 * u) as i32, (y - 6.0 * u - (s * (1.4 - s)) * 18.0 * u) as i32, [0.80, 0.94, 1.0], 1.2 * (1.0 - s));
                });
            }
        }
        12 => (0..(c * 2.0) as i32).for_each(|x| {
            let wx = x as f32 / c;
            let top = m.1 - c * 0.95 + (wx * 3.4 + time * 0.8).sin() * 4.0 * u;
            let tone = mix([0.24, 1.0, 0.64], [0.66, 0.44, 1.0], 0.5 + 0.5 * (wx * 2.6 - time * 0.5).sin());
            let side = (wx * (2.0 - wx)).clamp(0.0, 1.0);
            (0..(c * 0.8) as i32).for_each(|y| {
                let k = 1.0 - y as f32 / (c * 0.8);
                d.add((m.0 - c) as i32 + x, top as i32 + y, tone, 0.34 * k * k * side * (0.7 + 0.3 * (x as f32 * 0.9 + time * 2.0).sin()));
            });
        }),
        13 => {
            for y in -(c * 0.20) as i32..=(c * 0.20) as i32 {
                for x in -(c * 0.55) as i32..=(c * 0.55) as i32 {
                    if (x as f32 / (c * 0.55)).powi(2) + (y as f32 / (c * 0.20)).powi(2) < 1.0 {
                        d.cover(m.0 as i32 + x, (m.1 + c * 0.32) as i32 + y, [0.80, 0.93, 1.0], 0.66);
                    }
                }
            }
            (0..2).for_each(|k| {
                let a = time * 1.5 + k as f32 * TAU / 2.0;
                person(d, m.0 + a.cos() * c * 0.36, m.1 + c * 0.36 + a.sin() * c * 0.09, salt + k, 0.0, a.sin() > 0.0, u);
            });
        }
        15 => (0..6).for_each(|k| {
            let (x, y) = spot(k, 1.4);
            let tone = if k % 2 == 0 { [0.40, 0.96, 0.92] } else { [0.76, 0.52, 1.0] };
            d.glow(x, y - 2.0 * u, 6.0 * u, tone, 0.46 + 0.26 * (time * 1.7 + k as f32).sin());
            stand(d, &CAP, x, y, tone, false, u);
        }),
        16 => (0..3).for_each(|k| {
            let hop = (time * 5.0 + k as f32 * 2.0).sin();
            let x = m.0 + (k as f32 - 1.0) * 8.0 * u;
            stand(d, &PERSON, x, m.1 + c * 0.42 - hop.abs() * 2.0 * u, [[0.86, 0.56, 0.32], [0.72, 0.76, 0.84], [0.62, 0.90, 0.50]][k], false, u);
            let t = clock(k as u32, 0.5);
            stand(d, &NOTE, x, m.1 + c * 0.1 - t * 9.0 * u, Trait::Sound.tone().map(|v| v * (1.0 - t)), false, u);
        }),
        17 => (0..10).for_each(|k| {
            let t = clock(k, 0.5);
            let (x, _) = spot(k, 0.8);
            d.glow(x + (t * 6.0).sin() * 2.0 * u, m.1 + c * 0.3 - t * c * 0.9, (1.6 + 2.0 * t) * u, if k % 3 == 0 { [0.82, 0.46, 1.0] } else { [0.46, 1.0, 0.44] }, 1.1 * (1.0 - t));
        }),
        18 => (0..4).for_each(|k| {
            let t = (time * 0.12 + k as f32 * 0.09 + hash(salt)).fract();
            let x = m.0 + (t * TAU).sin() * c * 0.8;
            stand(d, &PENGUIN, x + (time * 8.0 + k as f32).sin() * 0.8, m.1 + c * 0.44, WHITE, (t * TAU).cos() < 0.0, u);
        }),
        19 => {
            let t = clock(0, 0.08);
            let hop = (time * 5.0).sin().abs();
            stand(d, &SHORT_SNOWMAN, m.0 + (t * TAU).sin() * c * 0.7, m.1 + c * 0.42 - hop * 4.0 * u, [0.94, 0.34, 0.30], (t * TAU).cos() < 0.0, u);
        }
        20 => {
            stand(d, &MERMAID, m.0, m.1 + c * 0.36 + (time * 1.6).sin() * u, [0.30, 0.86, 0.74], false, u);
            (0..5).for_each(|k| {
                let t = clock(k, 0.8);
                let (x, y) = spot(k, 1.0);
                star(d, x, y, [0.52, 0.96, 0.88], (t * TAU / 2.0).sin() * 0.7);
            });
        }
        21 => (0..46).for_each(|k| {
            // 斜めに流れる、星の帯。
            let t = clock(k, 0.05);
            let (x, y) = (m.0 - c + t * c * 2.0, m.1 + c * 0.35 - t * c * 0.7 + (hash(k * 3) - 0.5) * c * 0.42);
            let tone = if k % 4 == 0 { Trait::Star.tone() } else { [0.72, 0.86, 1.0] };
            d.add(x as i32, y as i32, tone, (0.6 + 0.6 * (time * 3.0 + k as f32).sin()) * (t * (1.0 - t) * 4.0).min(1.0));
        }),
        22 => (0..9).for_each(|k| {
            // 風に揺れる短冊。
            let x = m.0 + (k as f32 - 4.0) * 4.0 * u;
            let y = m.1 - c * 0.35 + (k as f32 * 1.9).sin().abs() * 6.0 * u;
            let sway = (time * 1.7 + k as f32 * 0.8).sin() * 1.4 * u;
            let tone = kit::rainbow(k as f32 / 9.0);
            (0..(6.0 * u) as i32).for_each(|dy| {
                let bend = sway * dy as f32 / (6.0 * u);
                (0..(2.0 * u) as i32).for_each(|dx| d.set((x + bend) as i32 + dx, y as i32 + dy, tone));
            });
        }),
        23 => (0..3).for_each(|k| {
            let t = clock(k, 0.35);
            let (sx, _) = spot(k + (time * 0.35 + hash(salt * 31 + k)) as u32 * 5, 1.4);
            let (x, y) = (sx + c * 0.7 - t * c * 1.2, m.1 - c * 0.7 + t * c * 1.1);
            let fade = (1.0 - t) * (t * 8.0).min(1.0);
            kit::line(d, (x + 9.0 * u, y - 8.0 * u), (x, y), Trait::Star.tone(), 0.8 * fade);
            d.glow(x, y, 4.0 * u, WHITE, 1.4 * fade);
        }),
        24 | 25 => (0..8).for_each(|k| {
            let t = clock(k, 0.22);
            let (x, _) = spot(k + 3, 1.7);
            let y = if law == 24 { m.1 + c * 0.2 + (t * TAU).sin() * 4.0 * u } else { m.1 - c * 0.7 + t * c * 1.2 };
            let tone = if law == 24 { [0.50, 0.70, 1.0] } else { [0.86, 0.96, 1.0] };
            star(d, x, y, tone, (t * TAU / 2.0).sin() * 1.1);
        }),
        _ => {
            // 光の柱で人をさらいに来る円盤。
            let x = m.0 + (time * 0.7).sin() * c * 0.5;
            let y = m.1 - c * 0.5 + (time * 1.9).sin() * 1.5 * u;
            (0..(c * 0.8) as i32).for_each(|dy| {
                let half = 1.5 * u + dy as f32 * 0.22;
                (-half as i32..=half as i32).for_each(|dx| d.add(x as i32 + dx, y as i32 + dy, [0.52, 1.0, 0.66], 0.26));
            });
            stand(d, &SAUCER, x, y + 2.0 * u, [0.80, 0.70, 1.0], false, u);
        }
    }
}

fn puff(d: &mut DotField, cx: f32, cy: f32, r: f32, c: Rgb, k: f32) {
    let n = r.ceil() as i32;
    for y in -n..=n {
        for x in -n..=n {
            let t = ((x * x + y * y) as f32).sqrt() / r;
            if t < 1.0 {
                d.cover(cx as i32 + x, cy as i32 + y, c, k * (1.0 - t * t));
            }
        }
    }
}

// ── 性質の印 ───────────────────────────────────────────

/// 相性の一部始終を描かない所に置く、2色の結び目。
pub fn knot(d: &mut DotField, law: usize, a: (f32, f32), b: (f32, f32), c: f32, time: f32, salt: u32) {
    let u = c / 18.0;
    let (x, y) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (p, q) = LAWS[law].pair;
    let t = time * 1.8 + hash(salt) * TAU;
    let (dx, dy) = (t.cos() * 2.6 * u, t.sin() * 2.6 * u);
    d.glow(x + dx, y + dy, 3.2 * u, p.tone(), 0.9);
    d.glow(x - dx, y - dy, 3.2 * u, q.tone(), 0.9);
}

const MARKS: [[u16; 7]; TRAITS] = [
    [0b0001000, 0b0101010, 0b0011100, 0b1110111, 0b0011100, 0b0101010, 0b0001000],
    [0b0001000, 0b0001000, 0b0011100, 0b0111110, 0b0110110, 0b0111010, 0b0011100],
    [0b0000011, 0b0011110, 0b0110110, 0b1101110, 0b1011100, 0b0111000, 0b1000000],
    [0b0001100, 0b0010010, 0b1111100, 0b0000000, 0b1111110, 0b0000001, 0b0000110],
    [0b0011111, 0b0010001, 0b0010001, 0b0010001, 0b0110011, 0b1110111, 0b1100110],
    [0b0001000, 0b0011000, 0b0011010, 0b0111110, 0b1110111, 0b1100011, 0b0111110],
    [0b0000000, 0b0110000, 0b1001001, 0b0000110, 0b0110000, 0b1001001, 0b0000110],
    [0b0001000, 0b1001001, 0b0101010, 0b0011100, 0b0101010, 0b1001001, 0b0001000],
    [0b0011100, 0b0100010, 0b1001001, 0b1010101, 0b1001101, 0b1000001, 0b0111110],
    [0b0001000, 0b0001000, 0b0011100, 0b1111111, 0b0111110, 0b0110110, 0b1100011],
];

/// 性質の印。左上の点を渡す。
pub fn mark(d: &mut DotField, t: Trait, x: i32, y: i32, tone: Rgb, scale: i32) {
    for (row, bits) in MARKS[t as usize].into_iter().enumerate() {
        for col in 0..7 {
            if bits >> (6 - col) & 1 == 1 {
                (0..scale * scale).for_each(|i| d.set(x + col * scale + i % scale, y + row as i32 * scale + i / scale, tone));
            }
        }
    }
}

const PUZZLE: [u16; 7] = [0b0111100, 0b1100110, 0b0000110, 0b0011100, 0b0011000, 0b0000000, 0b0011000];

fn bits(d: &mut DotField, shape: [u16; 7], x: i32, y: i32, tone: Rgb, scale: i32) {
    for (row, b) in shape.into_iter().enumerate() {
        for col in (0..7).filter(|c| b >> (6 - c) & 1 == 1) {
            (0..scale * scale).for_each(|i| d.set(x + col * scale + i % scale, y + row as i32 * scale + i / scale, tone));
        }
    }
}

pub fn riddle(d: &mut DotField, x: i32, y: i32, scale: i32) {
    bits(d, PUZZLE, x, y, [0.92, 0.92, 0.96], scale);
}

pub fn flower(d: &mut DotField, x: i32, y: i32, scale: i32) {
    let bloom: [&[u8; 5]; 5] = [b".ppp.", b"ppopp", b"pooop", b"ppopp", b".ppp."];
    for (dy, row) in bloom.iter().enumerate() {
        for (dx, &c) in row.iter().enumerate().filter(|(_, &c)| c != b'.') {
            let tone = if c == b'p' { [1.0, 0.62, 0.80] } else { GOLD };
            (0..scale * scale).for_each(|i| d.set(x + dx as i32 * scale + i % scale, y + dy as i32 * scale + i / scale, tone));
        }
    }
}

/// 角の丸い札。
pub fn plate(d: &mut DotField, x: i32, y: i32, w: i32, h: i32, c: Rgb, opacity: f32) {
    for dy in 0..h {
        let cut = i32::from(dy == 0 || dy == h - 1);
        (cut..w - cut).for_each(|dx| d.cover(x + dx, y + dy, c, opacity));
    }
}

/// 最初の一手を示す手。
pub fn hand(d: &mut DotField, x: f32, y: f32, u: f32) {
    const HAND: [&str; 8] = ["..kk....", ".k##k...", ".k##k...", ".k##kkk.", ".k##k#kk", "kk######", "k#######", ".k#####k"];
    stand(d, &HAND, x + 2.0 * u, y + 8.0 * u.round().max(1.0), WHITE, false, u);
}
