//! いくさ絵巻 — 絵。兵・将・国の景色・必殺の見え方。

use std::f32::consts::TAU;

use super::data::{ARMY, REALMS};
use crate::dot_field::{dither, mix, DotField, Rgb};
use crate::games::proto::hirou::art::disc;
use crate::games::proto::kit::{self, hash, line, Art, Paint, GOLD, WHITE};

const FOOT: [Art; 2] = [
    &["..mmmm..", ".mmccmm.", ".mssss..", "..sksk..", ".555555.", "5577775.", "5566665s", ".555555.", ".55..55.", ".kk..kk."],
    &["..mmmm..", ".mmccmm.", ".mssss..", "..sksk..", ".555555.", "5577775.", "5566665s", ".555555.", "..5555..", "..kk.k.."],
];
const MONK: [Art; 2] = [
    &["..####..", ".######.", ".#ssss..", "..sksk..", ".#8888#.", "88888888", "8877778s", ".888888.", ".888888.", ".kk..kk."],
    &["..####..", ".######.", ".#ssss..", "..sksk..", ".#8888#.", "88888888", "8877778s", ".888888.", ".888888.", "..kk.k.."],
];
const SHADE: [Art; 2] = [
    &["...333....", "..33333...", "..3ssk3...", "cc33333...", "c.44444...", "..444444s.", "..33333...", ".33..33...", "kk....kk.."],
    &["...333....", "..33333...", "..3ssk3...", "cc33333...", ".c44444...", "..444444s.", "..33333...", "..3333....", "...kkkk..."],
];
const HORSE: [Art; 2] = [
    &[
        "......mmmm.......",
        ".....mmccmm......",
        ".....msssk.......",
        ".....555555..66..",
        "....55777755666k.",
        "....5566665666666",
        "4..44666666666.66",
        "44466666666666...",
        "4.666666666666...",
        "..666666666666...",
        "..66.66...66.66..",
        ".66...6...6...66.",
        ".k....k...k....k.",
    ],
    &[
        "......mmmm.......",
        ".....mmccmm......",
        ".....msssk.......",
        ".....555555..66..",
        "....55777755666k.",
        "....5566665666666",
        "4..44666666666.66",
        "44466666666666...",
        "4.666666666666...",
        "..666666666666...",
        "...6666...6666...",
        "....66.....66....",
        "....k.k...k.k....",
    ],
];
const CANNON: Art = &["...........mmm", ".......mmmmmmm", "...mmmmmmmmmm.", "..mmmmmmmm....", ".444mmmm......", "4444444.......", "44kk44444.....", ".4444..444....", "..44....44...."];
const ONI: [Art; 2] = [
    &[
        "..##......##..",
        "..###....###..",
        "...88888888...",
        "..8888888888..",
        "..88kk88kk88..",
        "..8#k888k#88..",
        "..8888888888..",
        "..88#8888#8...",
        ".777888888777.",
        "77788888888777",
        "77.88899888.77",
        "77.88888888.77",
        "88.cccccccc.88",
        "...ccckcckc...",
        "...cckccckc...",
        "...888..888...",
        "...777..777...",
        "..7777..7777..",
    ],
    &[
        "..##......##..",
        "..###....###..",
        "...88888888...",
        "..8888888888..",
        "..88kk88kk88..",
        "..8#k888k#88..",
        "..8888888888..",
        "..88#8888#8...",
        ".777888888777.",
        "77788888888777",
        "77.88899888.77",
        "77.88888888.77",
        "88.cccccccc.88",
        "...ccckcckc...",
        "...cckccckc...",
        "....888888....",
        "....777777....",
        "....777.7777..",
    ],
];
const ELEPHANT: Art = &[
    "......cccccccc..............",
    ".....cc######cc.............",
    ".....c.sk..sk.c.............",
    "....cccccccccccc..7777......",
    "...77777777777777788887.....",
    "..7777777777777778888887....",
    ".777777777777777788888887...",
    ".7777777777777776888888k77..",
    "777777777777777766888888777.",
    "7777777777777777.6688877777.",
    "77777777777777777..66#77.777",
    "777777777777777777...##..777",
    ".77777777777777777....##.777",
    ".77777777777777777.......77.",
    ".6666..66666.66666......777.",
    ".6666..6666...6666......77..",
    ".6666..6666...6666..........",
    ".####..####...####..........",
];

fn paint(kind: usize, ours: bool, rank: usize, hurt: f32, land: Rgb) -> Paint {
    let tone = if ours { ARMY[kind].tone } else { mix([0.34, 0.34, 0.44], land, 0.16) };
    let mut p = Paint::of(tone);
    // 装いは、鉄 → 銀 → 金と変わる。
    p.metal = match rank {
        0 => [0.46, 0.44, 0.48],
        1 => [0.78, 0.82, 0.88],
        2 | 3 => [0.98, 0.76, 0.32],
        _ => [1.0, 0.92, 0.66],
    };
    p.accent = if ours { mix(tone, WHITE, 0.45) } else { [0.90, 0.26, 0.24] };
    if !ours {
        p.metal = [0.26, 0.24, 0.30];
    }
    p.flash = hurt * 0.75;
    p
}

pub struct Man {
    pub kind: usize,
    pub ours: bool,
    pub rank: usize,
    pub chief: bool,
    pub moving: bool,
    pub lunge: f32,
    pub hurt: f32,
    pub id: u32,
}

/// 兵1人。足元が (x, foot)。
pub fn man(d: &mut DotField, m: &Man, x: f32, foot: f32, time: f32, land: Rgb, scale: i32) {
    let s = scale as f32;
    let dir = if m.ours { 1.0 } else { -1.0 };
    let p = paint(m.kind, m.ours, m.rank, m.hurt, land);
    let step = usize::from(m.moving && ((time * 9.0 + m.id as f32 * 0.7) as i32) % 2 == 1);
    let x = x + m.lunge * 3.0 * dir * s;
    let flip = !m.ours;
    let steel = if m.ours { mix(p.metal, WHITE, 0.4) } else { [0.62, 0.60, 0.68] };
    if m.ours && m.rank >= 4 {
        d.glow(x, foot - 5.0 * s, 8.0 * s, ARMY[m.kind].tone, 0.22);
    }
    // のぼり旗。
    if m.kind < 6 && (m.chief || (m.rank >= 2 && m.id.is_multiple_of(3))) {
        let (px, top) = (x - 5.0 * s * dir, foot - 21.0 * s);
        line(d, (px, foot - 3.0 * s), (px, top), [0.6, 0.5, 0.4], 0.9);
        for y in 0..(11.0 * s) as i32 {
            let sway = ((time * 5.0 + y as f32 * 0.4 / s + m.id as f32).sin() * 1.2 * s) as i32;
            for k in 0..(4.0 * s) as i32 {
                let c = if m.ours { ARMY[m.kind].tone } else { [0.72, 0.16, 0.18] };
                let crest = (y as f32 - 5.0 * s).hypot(k as f32 - 1.5 * s) < 1.8 * s;
                d.set((px - (k as f32 + 1.0) * dir) as i32 + sway, top as i32 + y, if crest { WHITE } else { c });
            }
        }
    }
    let hand = (x + 4.0 * s * dir, foot - 4.0 * s);
    match m.kind {
        2 => {
            let gallop = if m.moving { (time * 14.0 + m.id as f32).sin().abs() * 2.0 * s } else { 0.0 };
            kit::stand(d, HORSE[step], x, foot - gallop, p, flip, scale);
            line(d, (x, foot - 9.0 * s - gallop), (x + (13.0 + 5.0 * m.lunge) * s * dir, foot - 7.0 * s - gallop), steel, 1.0);
        }
        3 => {
            kit::stand(d, SHADE[step], x, foot - if m.moving { (time * 12.0 + m.id as f32).sin().abs() * 4.0 * s } else { 0.0 }, p, flip, scale);
            if m.lunge > 0.0 {
                line(d, (x, foot - 9.0 * s), (x + 9.0 * s * dir, foot - 1.0 * s), mix(p.tone, WHITE, 0.6), m.lunge * 1.6);
            }
        }
        5 => {
            kit::stand(d, MONK[step], x, foot, p, flip, scale);
            let (hx, hy) = (hand.0, foot - 13.0 * s + 4.0 * m.lunge * s);
            line(d, (hx, foot), (hx, hy), [0.7, 0.5, 0.3], 1.0);
            d.glow(hx, hy, 4.0 * s, GOLD, 0.5 + 0.7 * m.lunge);
        }
        6 => {
            kit::stand(d, CANNON, x - m.lunge * 5.0 * s * dir, foot, p, flip, scale);
            if m.lunge > 0.4 {
                d.glow(x + 9.0 * s * dir, foot - 8.0 * s, 9.0 * s, [1.0, 0.8, 0.4], m.lunge * 1.4);
            }
        }
        7 => {
            let hop = if m.moving { (time * 6.0 + m.id as f32).sin().abs() * s } else { 0.0 };
            kit::stand(d, ONI[step], x, foot - hop, p, flip, scale);
            let a = 1.9 - 2.3 * m.lunge;
            let (bx, by) = (x + 7.0 * s * dir, foot - 8.0 * s);
            for w in 0..(3.0 * s) as i32 {
                line(d, (bx, by + w as f32), (bx + a.cos() * 11.0 * s * dir, by - a.sin() * 11.0 * s + w as f32), [0.70, 0.62, 0.46], 1.0);
            }
        }
        8 => {
            let hop = if m.moving { (time * 4.0).sin().abs() * s } else { 0.0 };
            kit::stand(d, ELEPHANT, x, foot - hop, p, flip, scale);
        }
        9 => dragon(d, x, foot - 26.0 * s, time + m.id as f32, dir, p.tone, m.hurt, s),
        _ => {
            kit::stand(d, FOOT[step], x, foot, p, flip, scale);
            match m.kind {
                0 => line(d, (x - 4.0 * s * dir, foot - 5.0 * s), (x + (11.0 + 5.0 * m.lunge) * s * dir, foot - 6.0 * s), steel, 1.0),
                1 => {
                    for i in -5..=5 {
                        let k = i as f32 / 5.0;
                        d.set((hand.0 + (3.0 - k * k * 3.0) * s * dir) as i32, (hand.1 - 1.0 * s + k * 6.0 * s) as i32, [0.78, 0.56, 0.34]);
                    }
                }
                _ => {
                    line(d, hand, (x + 11.0 * s * dir, foot - 5.0 * s), [0.62, 0.60, 0.62], 1.0);
                    if m.lunge > 0.5 {
                        d.glow(x + 13.0 * s * dir, foot - 5.0 * s, 6.0 * s, [1.0, 0.86, 0.5], m.lunge);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn dragon(d: &mut DotField, x: f32, y: f32, time: f32, dir: f32, tone: Rgb, hurt: f32, s: f32) {
    let at = |k: f32| (x - k * 2.1 * s * dir, y + ((time * 3.0 - k * 0.32).sin() * 6.0 + k * 0.12) * s);
    for k in (0..26).rev() {
        let (px, py) = at(k as f32);
        let r = (4.4 - (k as f32 - 5.0).abs() * 0.15).max(1.0) * s;
        let c = mix(tone.map(|v| v * (0.62 + 0.38 * ((k % 3) as f32 / 2.0))), WHITE, hurt * 0.7);
        disc(d, px, py + 1.0, r + 1.0, [0.02, 0.03, 0.05]);
        disc(d, px, py, r, c);
        if k % 2 == 0 {
            line(d, (px, py - r), (px - 2.0 * s * dir, py - r - 3.0 * s), GOLD, 0.8);
        }
    }
    let (hx, hy) = at(-2.0);
    disc(d, hx, hy, 5.4 * s, mix(tone, WHITE, 0.15 + hurt * 0.6));
    disc(d, hx + 5.0 * s * dir, hy + 1.5 * s, 3.4 * s, mix(tone, WHITE, 0.25));
    d.set((hx + 2.0 * s * dir) as i32, (hy - 1.0 * s) as i32, [1.0, 0.2, 0.2]);
    d.glow(hx + 2.0 * s * dir, hy - 1.0 * s, 3.0 * s, [1.0, 0.4, 0.2], 0.8);
    for k in [-1.0, 1.0] {
        line(d, (hx - 2.0 * s * dir, hy - 4.0 * s), (hx - 9.0 * s * dir, hy - (9.0 + k) * s), GOLD, 0.9);
        line(d, (hx + 6.0 * s * dir, hy + 2.0 * s), (hx + 13.0 * s * dir, hy + (3.0 + k * 3.0 + (time * 4.0).sin() * 2.0) * s), GOLD, 0.7);
    }
}

// ── 景色 ───────────────────────────────────────────────

struct Look {
    top: Rgb,
    low: Rgb,
    far: Rgb,
    ground: Rgb,
}

const LOOKS: [Look; 10] = [
    Look { top: [0.12, 0.16, 0.34], low: [0.62, 0.42, 0.50], far: [0.34, 0.26, 0.38], ground: [0.30, 0.40, 0.26] },
    Look { top: [0.16, 0.14, 0.28], low: [0.78, 0.52, 0.28], far: [0.40, 0.28, 0.24], ground: [0.52, 0.40, 0.20] },
    Look { top: [0.03, 0.12, 0.12], low: [0.22, 0.44, 0.26], far: [0.10, 0.26, 0.16], ground: [0.18, 0.30, 0.16] },
    Look { top: [0.20, 0.07, 0.16], low: [0.96, 0.42, 0.20], far: [0.36, 0.14, 0.18], ground: [0.44, 0.26, 0.22] },
    Look { top: [0.06, 0.10, 0.20], low: [0.42, 0.54, 0.66], far: [0.50, 0.60, 0.72], ground: [0.64, 0.72, 0.80] },
    Look { top: [0.04, 0.10, 0.22], low: [0.24, 0.50, 0.62], far: [0.10, 0.26, 0.38], ground: [0.56, 0.52, 0.40] },
    Look { top: [0.10, 0.02, 0.04], low: [0.52, 0.12, 0.08], far: [0.22, 0.05, 0.07], ground: [0.30, 0.14, 0.13] },
    Look { top: [0.12, 0.11, 0.20], low: [0.46, 0.42, 0.56], far: [0.26, 0.23, 0.36], ground: [0.30, 0.29, 0.36] },
    Look { top: [0.16, 0.38, 0.62], low: [0.78, 0.86, 0.90], far: [0.86, 0.88, 0.94], ground: [0.74, 0.80, 0.88] },
    Look { top: [0.03, 0.02, 0.08], low: [0.24, 0.18, 0.36], far: [0.34, 0.28, 0.44], ground: [0.48, 0.42, 0.44] },
];

/// 国の景色。`walk` は進んだ距離、`castle` は敵将の城が見える戦か。
#[allow(clippy::too_many_arguments)]
pub fn scenery(d: &mut DotField, land: usize, walk: f32, time: f32, horizon: i32, castle: bool, s: f32) {
    let look = &LOOKS[land];
    let (w, h) = (d.width() as i32, d.height() as i32);
    let g = horizon as f32;
    // 空と戦場。立ち止まって戦う間は動かないので、使い回せる。戦場は奥ほど霞む。
    kit::backdrop(d, 200 + land as u32 + (((walk * 4.0) as u32) << 9), h, |x, y| {
        if y < horizon {
            let c = mix(look.top, look.low, (y as f32 / g).powf(1.4));
            return c.map(|v| v + (dither(x, y) - 0.5) * 0.04);
        }
        let t = (y - horizon) as f32 / (h - horizon).max(1) as f32;
        let wx = (x as f32 / s + walk * (0.6 + 0.8 * t)) as i32;
        let c = mix(look.low, look.ground, 0.35 + t).map(|v| v * (0.62 + 0.24 * t));
        if land == 3 && ((y as f32 * 0.5 + (wx as f32 * 0.05).sin() * 4.0) as i32) % 9 == 0 {
            mix(c, [1.0, 0.6, 0.36], 0.35)
        } else if hash((wx / 2 * 71 + y / 2 * 1013) as u32) < 0.05 {
            c.map(|v| v * 1.3)
        } else {
            c
        }
    });
    let (sx, sy) = (w as f32 * 0.72, g * 0.42);
    match land {
        9 => {
            for i in 0..40 {
                d.add((hash(i * 3 + 1) * w as f32) as i32, (hash(i * 3 + 2) * g * 0.8) as i32, WHITE, 0.3 + 0.4 * (time * 1.6 + i as f32).sin().abs());
            }
            d.glow(sx, sy, 38.0 * s, [1.0, 0.9, 0.6], 0.5);
            disc(d, sx, sy, 17.0 * s, [1.0, 0.95, 0.76]);
        }
        1 | 3 => {
            d.glow(sx, g * 0.66, 40.0 * s, [1.0, 0.6, 0.3], 0.7);
            disc(d, sx, g * 0.66, 13.0 * s, [1.0, 0.72, 0.40]);
        }
        6 => {
            d.glow(sx, sy, 24.0 * s, [1.0, 0.24, 0.16], 0.6);
            disc(d, sx, sy, 8.0 * s, [0.95, 0.30, 0.22]);
        }
        _ => {
            d.glow(sx, sy, 18.0 * s, [1.0, 0.94, 0.84], 0.35);
            disc(d, sx, sy, 6.0 * s, [1.0, 0.96, 0.88]);
        }
    }
    // 山なみ。
    for (layer, pace, base) in [(0u32, 0.10, 0.52), (1, 0.22, 0.30)] {
        let tone = mix(look.low, look.far, 0.55 + 0.45 * layer as f32);
        for x in 0..w {
            let wx = x as f32 / s + walk * pace;
            let mut tall = g / s * base * (0.62 + 0.38 * (wx * 0.045 + layer as f32 * 2.0 + land as f32).sin());
            tall += 3.0 * (wx * 0.17 + land as f32).sin();
            if matches!(land, 4 | 6) {
                let c = wx / 24.0;
                tall = g / s * base * (0.4 + 1.1 * (0.5 - (c - c.floor() - 0.5).abs()) * (0.6 + hash(c.floor() as i32 as u32 + layer * 31)));
            }
            let top = (g - tall * s) as i32;
            for y in top.max(0)..horizon {
                let snow = land == 4 && (y - top) < (5.0 * s) as i32;
                d.set(x, y, if snow { [0.92, 0.95, 1.0] } else { tone.map(|v| v * (0.92 + 0.16 * (y as f32 / g))) });
            }
        }
    }
    // その国だけの物。
    for i in 0..9u32 {
        let x = ((i as f32 * 23.0 + hash(i * 7 + land as u32) * 14.0 - walk * 0.5).rem_euclid(207.0) - 30.0) * s;
        match land {
            0 => {
                line(d, (x, g), (x + 2.0 * s, g - 14.0 * s), [0.30, 0.20, 0.20], 1.0);
                for k in 0..7 {
                    let (ox, oy) = ((hash(i * 13 + k) - 0.5) * 20.0 * s, hash(i * 17 + k) * 11.0 * s);
                    disc(d, x + ox, g - 14.0 * s - oy, 4.4 * s, mix([0.96, 0.56, 0.70], [1.0, 0.82, 0.88], hash(k + i)));
                }
            }
            1 => {
                for k in 0..6 {
                    let bx = x + k as f32 * 3.4 * s;
                    let sway = (time * 1.6 + bx * 0.05).sin() * 3.0 * s;
                    line(d, (bx, g + 2.0), (bx + sway, g - 15.0 * s), [0.66, 0.50, 0.26], 0.8);
                    (0..6).for_each(|j| d.add((bx + sway) as i32 + j % 2, (g - 15.0 * s) as i32 + j, [1.0, 0.92, 0.70], 0.8));
                }
            }
            2 => {
                for k in 0..3 {
                    let bx = x + k as f32 * 6.0 * s;
                    for y in 0..horizon {
                        let knot = (y + k * 5) % (11 * s as i32) == 0;
                        let c: Rgb = if knot { [0.62, 0.84, 0.44] } else { [0.26, 0.52, 0.26] };
                        (0..(2.0 * s) as i32).for_each(|q| d.set(bx as i32 + q, y, c));
                    }
                }
            }
            // 五重の塔。
            7 if i % 2 == 0 => {
                for t in 0..4 {
                    let (half, ty) = ((8.0 - t as f32 * 1.4) * s, g - (4.0 + t as f32 * 7.0) * s);
                    for q in -half as i32..=half as i32 {
                        (0..(2.0 * s) as i32).for_each(|r| d.set(x as i32 + q, ty as i32 - r, [0.50, 0.28, 0.32]));
                    }
                    for q in (-half * 0.6) as i32..=(half * 0.6) as i32 {
                        (0..(5.0 * s) as i32).for_each(|r| d.set(x as i32 + q, ty as i32 + r, [0.36, 0.32, 0.44]));
                    }
                }
            }
            _ => {}
        }
    }
    if castle {
        fort(d, w as f32 * 0.80, g + 2.0, REALMS[land].tone, s);
    }
    // 絵巻の金の雲。
    for i in 0..5u32 {
        let y = g * (0.10 + 0.17 * i as f32) + (time * 0.3 + i as f32).sin() * 1.5;
        let long = (26.0 + 30.0 * hash(i * 3 + land as u32)) * s;
        let x = (hash(i * 5 + 2) * 240.0 - walk * (0.12 + 0.04 * i as f32) + time * 1.2).rem_euclid(190.0) * s - 40.0 * s;
        for k in 0..(4.0 * s) as i32 {
            let inset = (k as f32 - 1.5 * s).abs() * 3.0;
            for q in (inset as i32)..(long - inset) as i32 {
                let c = if land == 8 { WHITE } else { [0.96, 0.78, 0.42] };
                d.cover(x as i32 + q, y as i32 + k, c, 0.34 + 0.2 * dither(x as i32 + q, y as i32 + k));
            }
        }
    }
    if land == 5 {
        for y in horizon - (7.0 * s) as i32..horizon + (4.0 * s) as i32 {
            for x in 0..w {
                let glint = ((x as f32 * 0.3 + time * 3.0).sin() + (y as f32 * 1.3).sin()) > 1.3;
                d.set(x, y, if glint { [0.62, 0.88, 0.98] } else { [0.12, 0.34, 0.48] });
            }
        }
    }
    // 舞う物。
    let (n, tone, fall, drift): (u32, Rgb, f32, f32) = match land {
        0 => (26, [1.0, 0.74, 0.84], 10.0, 12.0),
        2 => (9, [0.66, 0.94, 0.46], 8.0, 9.0),
        4 => (48, WHITE, 18.0, 9.0),
        6 => (26, [1.0, 0.52, 0.24], -16.0, 5.0),
        8 | 9 => (18, [1.0, 0.92, 0.66], -4.0, 3.0),
        _ => (0, WHITE, 0.0, 0.0),
    };
    for i in 0..n {
        let x = (hash(i * 9 + 4) * 130.0 - walk * 0.7 - time * drift).rem_euclid(116.0) * s;
        let y = (hash(i * 9 + 5) * h as f32 + time * fall * s * (0.6 + hash(i))).rem_euclid(h as f32);
        d.add(x as i32, y as i32, tone, 0.7);
        if land == 0 {
            d.add(x as i32 + 1, y as i32, tone, 0.5);
        }
    }
}

fn fort(d: &mut DotField, x: f32, foot: f32, tone: Rgb, s: f32) {
    for r in 0..(9.0 * s) as i32 {
        let half = 21.0 * s - r as f32 * 0.5;
        (-half as i32..=half as i32).for_each(|q| d.set(x as i32 + q, foot as i32 - r, if (q + r * 3).rem_euclid(7) == 0 { [0.22, 0.22, 0.26] } else { [0.38, 0.38, 0.42] }));
    }
    for t in 0..3 {
        let half = (15.0 - t as f32 * 4.0) * s;
        let base = foot - (9.0 + t as f32 * 10.0) * s;
        for r in 0..(6.0 * s) as i32 {
            (-half as i32..=half as i32).for_each(|q| d.set(x as i32 + q, base as i32 - r, if r == (3.0 * s) as i32 && q.rem_euclid(5) < 2 { [1.0, 0.80, 0.40] } else { [0.88, 0.86, 0.82] }));
        }
        for r in 0..(4.0 * s) as i32 {
            let eave = half + 4.0 * s - r as f32 * 1.6;
            (-eave as i32..=eave as i32).for_each(|q| d.set(x as i32 + q, (base - 6.0 * s) as i32 - r, mix([0.16, 0.18, 0.26], tone, 0.25)));
        }
    }
    line(d, (x, foot - 40.0 * s), (x, foot - 45.0 * s), GOLD, 1.0);
}

// ── 必殺 ───────────────────────────────────────────────

/// 必殺が画面を覆う絵。`t` は 0..1。`top` は戦場の奥の高さ。
pub fn skill(d: &mut DotField, kind: usize, ours: bool, t: f32, time: f32, top: f32, s: f32) {
    let (w, h) = (d.width() as f32, d.height() as f32);
    let tone = ARMY[kind].tone;
    let fade = (1.0 - t).min(t * 6.0).min(1.0);
    if !ours {
        // 敵将の技は、赤い斬り跡でまとめる。
        for i in 0..5 {
            let y = top + (h - top) * (0.1 + 0.18 * i as f32);
            line(d, (w * (0.62 - t * 0.9), y - 14.0 * s), (w * (0.80 - t * 0.9), y + 10.0 * s), [1.0, 0.24, 0.24], fade * 1.6);
        }
        return;
    }
    let rows = 9;
    match kind {
        0 => {
            for i in 0..rows * 2 {
                let y = top + (h - top) * (i as f32 + 0.5) / (rows * 2) as f32;
                let x = w * 0.30 + (t * 2.2).min(1.0) * w * 0.42 + hash(i) * 8.0 * s;
                line(d, (x - 26.0 * s, y), (x, y), mix(tone, WHITE, 0.4), fade * 1.2);
                d.glow(x, y, 4.0 * s, WHITE, fade * 0.8);
            }
        }
        1 => {
            for i in 0..70 {
                let q = (t * 1.7 - hash(i) * 0.7).clamp(0.0, 1.0);
                if q > 0.0 && q < 1.0 {
                    let (gx, gy) = (w * (0.36 + 0.62 * hash(i * 3 + 1)), top + (h - top) * hash(i * 3 + 2));
                    let (x, y) = (gx - (1.0 - q) * 40.0 * s, gy - (1.0 - q) * h * 0.9);
                    line(d, (x - 4.0 * s, y - 9.0 * s), (x, y), mix(tone, WHITE, 0.5), 1.1);
                }
            }
        }
        2 => {
            for i in 0..rows {
                let y = top + (h - top) * (i as f32 + 0.9) / rows as f32;
                let x = (t * 1.5 - 0.25 - 0.12 * hash(i)) * w;
                for k in 0..26 {
                    d.add((x - k as f32 * 1.6 * s) as i32, (y - 2.0 * s) as i32, [1.0, 0.86, 0.6], 0.7 * (1.0 - k as f32 / 26.0));
                }
                kit::shade(d, HORSE[(time * 14.0 + i as f32) as usize % 2], x, y, mix(tone, WHITE, 0.45), false, s as i32);
            }
        }
        3 => {
            for i in 0..16 {
                let y = top + (h - top) * hash(i * 7);
                let x = w * (0.35 + 0.65 * hash(i * 7 + 1));
                line(d, (x - 13.0 * s * fade, y + 9.0 * s * fade), (x + 13.0 * s * fade, y - 9.0 * s * fade), mix(tone, WHITE, 0.3), fade * 1.4);
            }
        }
        4 => {
            for i in 0..rows * 2 {
                let y = top + (h - top) * (i as f32 + 0.4) / (rows * 2) as f32;
                if (t * 9.0 + hash(i) * 3.0) as i32 % 3 == 0 {
                    line(d, (w * 0.32, y), (w, y + (hash(i + 5) - 0.5) * 9.0), [1.0, 0.96, 0.76], fade * 1.3);
                    d.glow(w * 0.32, y, 6.0 * s, [1.0, 0.8, 0.4], fade);
                }
            }
        }
        5 => {
            for i in 0..3 {
                kit::ring(d, w * 0.25, h * 0.68, (t + i as f32 * 0.22) * 70.0 * s, GOLD, fade * 1.3);
            }
        }
        6 => {
            for i in 0..8 {
                let q = (t * 1.6 - i as f32 * 0.08).clamp(0.0, 1.0);
                let (x, y) = (w * (0.42 + 0.55 * hash(i * 5)), top + (h - top) * hash(i * 5 + 1));
                if q < 0.5 {
                    disc(d, x - (0.5 - q) * 90.0 * s, y - (0.5 - q) * h * 1.3, 2.4 * s, [0.2, 0.2, 0.24]);
                } else if q < 1.0 {
                    d.glow(x, y, (q - 0.4) * 44.0 * s, [1.0, 0.6, 0.24], 1.8 * (1.0 - q));
                }
            }
        }
        7 => {
            let x = w * 0.66;
            let y = top + (h - top) * 0.55;
            let a = 2.6 - 2.9 * (t * 3.0).min(1.0);
            for k in 0..(9.0 * s) as i32 {
                line(d, (x - 40.0 * s, y - k as f32), (x - 40.0 * s + a.cos() * 46.0 * s, y - a.sin() * 60.0 * s - k as f32), [1.0, 0.62, 0.5], fade);
            }
            if t > 0.33 {
                kit::ring(d, x, y, (t - 0.33) * 80.0 * s, WHITE, fade * 1.6);
            }
        }
        8 => {
            for i in 0..4 {
                let r = (t * 1.4 - i as f32 * 0.13).max(0.0) * 100.0 * s;
                for k in 0..120 {
                    let a = k as f32 / 120.0 * TAU;
                    d.add((w * 0.4 + a.cos() * r) as i32, (h * 0.75 + a.sin() * r * 0.35) as i32, [0.96, 0.84, 0.62], fade * 1.4);
                }
            }
        }
        _ => {
            for i in 0..90 {
                let x = w * hash(i * 3) * 0.7 + w * 0.3;
                let lit = (t * 1.8 - (x / w - 0.3)).clamp(0.0, 1.0) * fade;
                let y = top + (h - top) * hash(i * 3 + 1);
                let tall = 26.0 * s * hash(i + (time * 20.0) as u32) * lit;
                line(d, (x, y), (x + 2.0, y - tall), mix([1.0, 0.36, 0.12], [1.0, 0.9, 0.5], hash(i)), lit * 1.3);
                d.glow(x, y, 7.0 * s, [1.0, 0.44, 0.14], 0.5 * lit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_is_a_clean_rectangle() {
        for art in [FOOT[0], FOOT[1], MONK[0], MONK[1], SHADE[0], SHADE[1], HORSE[0], HORSE[1], CANNON, ONI[0], ONI[1], ELEPHANT] {
            assert!(art.iter().all(|l| l.len() == art[0].len()), "{art:#?}");
        }
    }
}
