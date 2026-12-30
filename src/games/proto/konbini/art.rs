//! 西へ、コンビニ — 商品、客、店、街並み、日本地図の点描。

use std::f32::consts::{PI, TAU};

use super::data::*;
use super::sprite::{self, H, W};
use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::kit::{self, hash, GOLD, WHITE};

/// 店の色。看板の帯と、のぼりに使う。
pub const BRAND: [Rgb; 3] = [[0.46, 0.30, 0.86], [1.0, 0.95, 0.86], [1.0, 0.66, 0.20]];

pub fn fill(d: &mut DotField, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
    for y in y0.round() as i32..y1.round() as i32 {
        (x0.round() as i32..x1.round() as i32).for_each(|x| d.set(x, y, c));
    }
}

/// 商品の描き方。
#[derive(Clone, Copy)]
pub enum Look {
    Plain,
    /// 棚に出ているので、置き場では薄く見せる。
    Out,
    /// まだ届いていない。形だけ。
    Shadow,
}

/// (x, y) は中心。
pub fn good(d: &mut DotField, g: Good, x: f32, y: f32, look: Look) {
    let (left, top) = ((x - W as f32 / 2.0).round() as i32, (y - H as f32 / 2.0).round() as i32);
    for (dy, line) in sprite::art(g).iter().enumerate() {
        for (dx, b) in line.bytes().enumerate() {
            let Some(c) = sprite::ink(b) else { continue };
            let (px, py) = (left + dx as i32, top + dy as i32);
            match look {
                Look::Plain => d.set(px, py, c),
                Look::Out => d.cover(px, py, c.map(|v| v * 0.42), 0.8),
                Look::Shadow => d.set(px, py, [0.20, 0.21, 0.28]),
            }
        }
    }
}

/// 下から `full` の割合だけ色づいた商品。
pub fn filling(d: &mut DotField, g: Good, x: f32, y: f32, full: f32) {
    let (left, top) = ((x - W as f32 / 2.0).round() as i32, (y - H as f32 / 2.0).round() as i32);
    for (dy, line) in sprite::art(g).iter().enumerate() {
        let on = (H - dy) as f32 <= full * H as f32;
        for (dx, b) in line.bytes().enumerate() {
            if let Some(c) = sprite::ink(b) {
                let gray = (c[0] + c[1] + c[2]) / 3.0;
                d.set(left + dx as i32, top + dy as i32, if on { c } else { [0.16, 0.18, 0.25].map(|k| k * (0.6 + 1.1 * gray)) });
            }
        }
    }
}

const BODY: [&str; 9] = ["..77777..", ".7777777.", ".7799977.", ".s77777s.", "..77777..", "..77777..", "..55.55..", "..55.55..", "..kk.kk.."];
const STEP: [&str; 9] = ["..77777..", ".7777777.", ".7799977.", ".s77777s.", "..77777..", "..77777..", ".55...55.", ".55...55.", ".kk...kk."];
const HEADS: [[&str; 6]; 4] = [
    ["..ccccc..", ".ccccccc.", ".cccssss.", ".ccskssk.", "..ssssss.", "...ssss.."],
    ["..ccccc..", ".ccccccc.", "ccccssss.", "cccskssk.", "ccssssss.", "cc.ssss.."],
    [".........", "..ccccc..", "cccccccc.", ".sssssss.", ".ssskssk.", "..sssss.."],
    ["...ccc...", "..ccccc..", ".ccsssss.", ".csskssk.", "..ssssss.", "...ssss.."],
];

/// 客。(x, foot) は足元の中心。
pub fn guest(d: &mut DotField, face: u32, x: f32, foot: f32, walked: f32, walking: bool, sad: bool) {
    let tones: [Rgb; 6] = [[0.38, 0.62, 1.0], [1.0, 0.50, 0.52], [0.44, 0.82, 0.52], [0.98, 0.76, 0.34], [0.74, 0.60, 0.98], [0.62, 0.68, 0.78]];
    let hairs: [Rgb; 4] = [[0.24, 0.17, 0.16], [0.46, 0.28, 0.16], [0.15, 0.14, 0.20], [0.70, 0.70, 0.74]];
    let mut p = kit::Paint::of(tones[(face / 7 % 6) as usize]);
    p.accent = hairs[(face / 53 % 4) as usize];
    p.light = if sad { 0.66 } else { 1.0 };
    let stride = (walked / 5.0) as i32 % 2 == 0;
    let hop = if walking { ((walked / 5.0 * PI).sin().abs()).round() } else { 0.0 };
    kit::stamp(d, if walking && stride { &STEP } else { &BODY }, x, foot - hop, p, false, 1);
    kit::stamp(d, &HEADS[(face / 211 % 4) as usize], x, foot - 9.0 - hop + if sad { 1.0 } else { 0.0 }, p, false, 1);
}

/// 頭の上の吹き出し。(x, y) は中の商品の中心。
pub fn bubble(d: &mut DotField, x: f32, y: f32, g: Good, sad: bool) {
    let (edge, inside) = if sad { ([1.0, 0.50, 0.36], [0.22, 0.13, 0.15]) } else { ([0.86, 0.89, 0.98], [0.17, 0.20, 0.30]) };
    let (cx, cy) = (x.round() as i32, y.round() as i32);
    for dy in -8i32..=8 {
        for dx in -9i32..=9 {
            let r = (dx as f32 / 9.4).abs().powi(4) + (dy as f32 / 8.4).abs().powi(4);
            if r <= 1.0 {
                d.set(cx + dx, cy + dy, if r > 0.62 { edge } else { inside });
            }
        }
    }
    (0..3).for_each(|k| (0..3 - k).for_each(|i| d.set(cx - 1 + i, cy + 9 + k, edge)));
    good(d, g, x, y, Look::Plain);
}

pub fn heart(d: &mut DotField, x: f32, y: f32) {
    for (row, bits) in [0b01010u8, 0b11111, 0b11111, 0b01110, 0b00100].into_iter().enumerate() {
        (0..5).filter(|c| bits >> (4 - c) & 1 == 1).for_each(|c| d.set(x as i32 + c - 2, y as i32 + row as i32 - 2, [1.0, 0.42, 0.52]));
    }
}

/// 指。(x, y) は指先。
pub fn hand(d: &mut DotField, x: f32, y: f32) {
    const HAND: [&str; 11] = ["..kk......", ".k##k.....", ".k##k.....", ".k##kkk...", ".k##k##kk.", "kk##k##k#k", "k#########", "k########k", ".k#######k", "..k#####k.", "..kkkkkkk."];
    kit::stamp(d, &HAND, x + 2.0, y + 11.0, kit::Paint::of(WHITE), false, 1);
}

// ── 空と街並み ─────────────────────────────────────────

/// 昼 (1) から夜 (0)。2分でひと回りする。
pub fn daylight(time: f32) -> f32 {
    (0.5 + 0.9 * (time / 120.0 * TAU + 0.9).sin()).clamp(0.0, 1.0)
}

pub fn sky(d: &mut DotField, top: f32, bottom: f32, day: f32, time: f32) {
    let w = d.width() as i32;
    let dusk = (1.0 - (day - 0.5).abs() * 2.0).max(0.0);
    for y in top as i32..bottom as i32 {
        let k = (y as f32 - top) / (bottom - top).max(1.0);
        let night = mix([0.030, 0.038, 0.10], [0.085, 0.075, 0.17], k);
        let noon = mix([0.20, 0.46, 0.80], [0.52, 0.74, 0.90], k);
        let c = mix(mix(night, noon, day), [0.92, 0.46, 0.30], dusk * k * 0.7);
        d.row_mut(y as usize).iter_mut().for_each(|p| *p = c);
    }
    if day < 0.4 {
        for n in 0..18 {
            let (x, y) = ((hash(n * 3 + 1) * w as f32) as i32, top + hash(n * 3 + 2) * (bottom - top) * 0.7);
            d.add(x, y as i32, [0.9, 0.92, 1.0], (0.5 - day) * (0.6 + 0.4 * (time * 1.4 + n as f32).sin()));
        }
    }
}

/// 街ごとの遠景。`base` は地平の高さで、上へ `room` 点まで伸びる。
pub fn skyline(d: &mut DotField, city: usize, base: f32, room: f32, day: f32, time: f32) {
    let w = d.width() as f32;
    let wall = mix([0.075, 0.085, 0.17], [0.30, 0.40, 0.55], day);
    let lit = |d: &mut DotField, x: f32, y: f32, salt: u32| {
        if day < 0.6 && hash(salt) > 0.45 {
            d.set(x as i32, y as i32, [0.95, 0.78, 0.42].map(|c: f32| c * (0.9 - day)));
        }
    };
    let block = |d: &mut DotField, x: f32, wide: f32, tall: f32, salt: u32| {
        let tall = tall.min(room);
        fill(d, x, base - tall, x + wide, base, wall.map(|c| c * (0.85 + 0.3 * hash(salt))));
        let (cols, rows) = ((wide / 3.0) as i32, (tall / 4.0) as i32);
        (0..cols * rows).for_each(|i| lit(d, x + 1.0 + (i % cols) as f32 * 3.0, base - tall + 2.0 + (i / cols) as f32 * 4.0, salt * 97 + i as u32));
    };
    // 低い家並みは、どの街にもある。
    (0..14).for_each(|i| block(d, i as f32 * w / 14.0, w / 14.0 + 1.0, 4.0 + 5.0 * hash(i * 7 + city as u32 * 31), i + city as u32 * 50));
    let steel = mix([0.40, 0.20, 0.22], [0.92, 0.42, 0.30], day);
    match city {
        0 => {
            for i in 0..7u32 {
                block(d, w * (0.01 + 0.13 * i as f32), 8.0 + 4.0 * hash(i + 9), 12.0 + 16.0 * hash(i * 5 + 3), i + 300);
            }
            // 赤い電波塔。
            let x = w - 9.0;
            for k in 0..(34.0f32.min(room)) as i32 {
                let half = (0.4 + (k as f32 / 34.0).powi(2) * 6.0).round() as i32;
                let y = (base - 34.0f32.min(room)) as i32 + k;
                d.set(x as i32 - half, y, steel);
                d.set(x as i32 + half, y, steel);
                if k % 6 == 0 {
                    (-half..=half).for_each(|dx| d.set(x as i32 + dx, y, WHITE.map(|c| c * (0.5 + 0.4 * day))));
                }
            }
        }
        1 => {
            // 港の観覧車。
            let (x, r) = (w - 11.0, 11.0f32.min(room * 0.45));
            let y = base - r - 4.0;
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU + time * 0.12;
                let at = (x + a.cos() * r, y + a.sin() * r);
                kit::line(d, (x, y), at, [0.5, 0.6, 0.8], 0.35);
                let c = kit::rainbow(i as f32 / 12.0);
                fill(d, at.0 - 1.0, at.1 - 1.0, at.0 + 1.0, at.1 + 1.0, c.map(|v| v * 0.9));
            }
            kit::line(d, (x, y), (x - 6.0, base), wall.map(|c| c * 2.0), 0.9);
            kit::line(d, (x, y), (x + 6.0, base), wall.map(|c| c * 2.0), 0.9);
            for y in (base - 5.0) as i32..base as i32 {
                for x in 0..(w * 0.5) as i32 {
                    let wave = (x as f32 * 0.5 + time * 1.3 + y as f32 * 2.0).sin();
                    d.set(x, y, mix([0.05, 0.12, 0.28], [0.22, 0.52, 0.80], day).map(|c| c * (1.0 + 0.3 * wave)));
                }
            }
        }
        2 => castle(d, w - 10.0, base, room, [mix([0.12, 0.26, 0.26], [0.30, 0.62, 0.56], day), mix([0.34, 0.35, 0.44], [0.94, 0.94, 0.90], day)], true),
        _ => {
            castle(d, 10.0, base, room, [mix([0.14, 0.28, 0.22], [0.36, 0.66, 0.46], day), mix([0.34, 0.35, 0.44], [0.94, 0.94, 0.90], day)], false);
            // 川沿いの灯り。
            for i in 0..5u32 {
                let (x, tall) = (w - 11.0 - 13.0 * i as f32, (13.0 + 8.0 * hash(i + 77)).min(room));
                block(d, x, 10.0, tall, i + 500);
                let c = kit::rainbow(hash(i * 13 + 5)).map(|c| c * (1.0 - 0.6 * day));
                let on = if (time * 1.5 + i as f32 * 0.7).fract() < 0.75 { 1.0 } else { 0.35 };
                fill(d, x + 2.0, base - tall + 2.0, x + 8.0, base - tall + 6.0, c.map(|v| v * on));
                d.glow(x + 5.0, base - tall + 4.0, 9.0, c, 0.3 * on * (1.0 - day));
            }
        }
    }
}

/// 天守。屋根の端に金の飾りが乗る城もある。
fn castle(d: &mut DotField, x: f32, base: f32, room: f32, [roof, wall]: [Rgb; 2], gold: bool) {
    let k = (room / 30.0).min(1.0);
    fill(d, x - 14.0, base - 6.0 * k, x + 14.0, base, [0.30, 0.31, 0.36]);
    let mut y = base - 6.0 * k;
    for (half, tall) in [(11.0, 5.0), (8.0, 4.0), (5.0, 4.0)] {
        fill(d, x - half, y - tall * k, x + half, y, wall);
        (0..(half as i32) / 2).for_each(|i| d.set((x - half + 2.0 + i as f32 * 4.0) as i32, (y - tall * k * 0.5) as i32, [0.15, 0.16, 0.22]));
        y -= tall * k;
        for r in 0..3 {
            let reach = half + 2.0 - r as f32 * 1.4;
            fill(d, x - reach, y - r as f32 - 1.0, x + reach, y - r as f32, roof);
        }
        y -= 3.0;
    }
    if gold {
        for s in [-1.0, 1.0] {
            fill(d, x + s * 3.0 - 1.0, y - 2.0, x + s * 3.0 + 1.0, y, GOLD);
            d.glow(x + s * 3.0, y - 1.0, 5.0, GOLD, 0.5);
        }
    }
}

// ── 東海道の帯 ─────────────────────────────────────────

/// 地図の帯の下地。上が陸、下が海で、線路が東から西へ通る。
pub fn coast(d: &mut DotField, bottom: f32, time: f32) {
    let w = d.width() as i32;
    for y in 0..bottom as i32 {
        for x in 0..w {
            let shore = 11.5 + 1.8 * (x as f32 * 0.11).sin() + 1.1 * (x as f32 * 0.29 + 1.0).sin();
            let c = if (y as f32) < shore {
                [0.075, 0.125, 0.105].map(|c: f32| c * (0.9 + 0.25 * hash((x * 7 + y * 131) as u32)))
            } else {
                let wave = (x as f32 * 0.32 + time * 0.8 + y as f32 * 1.7).sin();
                [0.030, 0.065, 0.13].map(|c: f32| c * (1.0 + 0.25 * wave))
            };
            d.set(x, y, c);
        }
    }
    // 途中に見える、雪をかぶった山。
    let (x, y) = (w as f32 * 0.51, 7.0);
    for k in 0..6 {
        let c = if k < 2 { [0.92, 0.94, 1.0] } else { [0.26, 0.34, 0.52] };
        fill(d, x - 1.0 - k as f32 * 1.3, y - 5.0 + k as f32, x + 1.0 + k as f32 * 1.3, y - 4.0 + k as f32, c);
    }
}

// ── 日本地図 ────────────────────────────────────────────

const HONSHU: &[(f32, f32)] = &[
    (141.0, 41.4), (141.4, 41.4), (141.5, 40.6), (142.0, 39.6), (141.6, 38.9), (141.5, 38.3), (141.0, 38.2), (140.9, 37.5), (141.0, 36.9), (140.6, 36.3), (140.85, 35.74), (140.4, 35.2), (139.9, 34.92), (139.82, 35.3),
    (140.08, 35.58), (139.85, 35.65), (139.68, 35.42), (139.70, 35.15), (139.3, 35.30), (139.1, 35.15), (139.12, 34.9), (138.85, 34.62), (138.75, 35.05), (138.5, 35.0), (138.25, 34.6), (137.3, 34.65), (137.0, 34.6),
    (137.3, 34.8), (136.9, 34.75), (136.85, 35.05), (136.6, 34.95), (136.55, 34.65), (136.9, 34.3), (136.3, 34.1), (135.9, 33.55), (135.75, 33.45), (135.3, 33.7), (135.1, 34.2), (135.42, 34.62), (135.0, 34.65), (134.3, 34.7),
    (133.9, 34.45), (133.2, 34.3), (132.5, 34.3), (132.2, 33.9), (131.0, 33.95), (130.9, 34.3), (131.4, 34.45), (132.1, 34.9), (132.6, 35.4), (133.3, 35.55), (134.2, 35.55), (135.2, 35.75), (135.9, 35.65), (136.1, 36.1),
    (136.7, 36.9), (136.75, 37.3), (137.3, 37.5), (137.0, 37.1), (137.1, 36.8), (137.6, 37.0), (138.5, 37.35), (138.9, 37.85), (139.4, 38.2), (139.8, 38.9), (140.0, 39.6), (139.75, 39.9), (140.0, 40.3), (139.9, 40.6),
    (140.3, 41.2), (140.7, 40.9),
];
const KYUSHU: &[(f32, f32)] = &[
    (130.9, 33.95), (131.7, 33.65), (131.9, 33.1), (131.9, 32.6), (131.45, 31.9), (131.3, 31.4), (130.8, 31.05), (130.6, 31.6), (130.2, 31.3), (130.2, 32.1), (130.6, 32.6), (129.8, 32.7), (129.7, 33.3), (130.4, 33.6),
];
const SHIKOKU: &[(f32, f32)] = &[(134.6, 34.2), (134.7, 33.8), (134.2, 33.25), (133.6, 33.5), (133.0, 32.75), (132.5, 33.0), (132.1, 33.35), (132.8, 34.0), (133.6, 34.25)];
const HOKKAIDO: &[(f32, f32)] = &[
    (140.2, 41.5), (141.1, 41.8), (140.4, 42.4), (141.0, 42.35), (141.9, 42.6), (143.2, 42.0), (143.5, 42.6), (145.6, 43.3), (145.2, 44.2), (144.2, 44.0), (143.0, 44.6), (141.8, 45.45), (141.7, 44.2), (141.3, 43.3), (140.4, 43.3),
    (139.9, 42.5),
];

/// 地図を写す窓。`k` は経度1度の点の数。
#[derive(Clone, Copy)]
pub struct Cam {
    pub at: (f32, f32),
    pub k: f32,
}

impl Cam {
    pub fn to(&self, d: &DotField, (lon, lat): (f32, f32)) -> (f32, f32) {
        (d.width() as f32 / 2.0 + (lon - self.at.0) * self.k, d.height() as f32 / 2.0 - (lat - self.at.1) * self.k * 1.22)
    }
}

pub fn japan(d: &mut DotField, cam: Cam, time: f32) {
    let (w, h) = (d.width() as i32, d.height() as i32);
    for y in 0..h {
        for (x, p) in d.row_mut(y as usize).iter_mut().enumerate() {
            *p = [0.028, 0.055, 0.115].map(|c: f32| c * (1.0 + 0.22 * (x as f32 * 0.21 + y as f32 * 0.5 + time * 0.7).sin()));
        }
    }
    for land in [HONSHU, KYUSHU, SHIKOKU, HOKKAIDO] {
        let pts: Vec<(f32, f32)> = land.iter().map(|&p| cam.to(d, p)).collect();
        for y in 0..h {
            let at = y as f32 + 0.5;
            let mut cuts: Vec<f32> = (0..pts.len())
                .filter_map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    ((a.1 <= at) != (b.1 <= at)).then(|| a.0 + (at - a.1) / (b.1 - a.1) * (b.0 - a.0))
                })
                .collect();
            cuts.sort_by(f32::total_cmp);
            for pair in cuts.chunks_exact(2) {
                let (l, r) = (pair[0].max(-1.0) as i32, pair[1].min(w as f32) as i32);
                for x in l..=r {
                    let rim = x == l || x == r;
                    let c = if rim { [0.26, 0.40, 0.42] } else { [0.10, 0.17, 0.15].map(|c: f32| c * (0.9 + 0.2 * hash((x * 7 + y * 131) as u32))) };
                    d.set(x, y, c);
                }
            }
        }
    }
}

/// 街に灯る店の光。店が増えるほど広がる。
pub fn lights(d: &mut DotField, (x, y): (f32, f32), stores: u32, reach: f32, time: f32, salt: u32) {
    let n = ((stores as f32).log2() * 5.0 + 3.0) as u32;
    d.glow(x, y, reach * 1.6, GOLD, 0.35);
    for i in 0..n {
        let (a, r) = (i as f32 * 2.4 + salt as f32, reach * (i as f32 / n as f32).sqrt());
        let on = 0.75 + 0.25 * (time * 2.0 + i as f32 * 1.7).sin();
        d.set((x + a.cos() * r) as i32, (y + a.sin() * r * 0.8) as i32, [1.0, 0.84, 0.46].map(|c| c * on));
    }
    fill(d, x - 1.0, y - 1.0, x + 1.0, y + 1.0, WHITE);
}

/// 列車。`dir` は進む向き。
pub fn train(d: &mut DotField, (x, y): (f32, f32), dir: (f32, f32), long: i32) {
    for k in 0..long {
        let (px, py) = (x - dir.0 * k as f32, y - dir.1 * k as f32);
        let c = if k < 2 { [0.70, 0.88, 1.0] } else { [0.95, 0.96, 1.0] };
        d.set(px as i32, py as i32, c);
        d.set(px as i32, py as i32 - 1, c);
        d.set(px as i32, py as i32 + 1, [0.24, 0.42, 0.95]);
    }
    d.glow(x, y, 7.0, [0.8, 0.9, 1.0], 0.5);
}
