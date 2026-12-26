//! 拾う剣 — 絵。主人公・武器・魔物・土地の景色。

use std::f32::consts::{PI, TAU};

use super::data::{Body, Kind, RARITY};
use crate::dot_field::{dither, mix, DotField, Rgb};
use crate::games::proto::kit::{self, hash, line, Art, Paint, WHITE};

const HERO: [Art; 2] = [
    &[
        "....55555.....",
        "...5777775....",
        "..577788775...",
        "..5777sssss...",
        "..5777sksks...",
        "..577ssssss...",
        "...57ssss.....",
        "..cccccccc....",
        ".4c555555c....",
        ".445666655....",
        ".4456666655...",
        ".4456666655...",
        "..cccmmccc....",
        "..45555555....",
        "..455.555.....",
        "..44...44.....",
        ".kkk..kkk.....",
    ],
    &[
        "....55555.....",
        "...5777775....",
        "..577788775...",
        "..5777sssss...",
        "..5777sksks...",
        "..577ssssss...",
        "...57ssss.....",
        "..cccccccc....",
        ".4c555555c....",
        "4445666655....",
        "44456666655...",
        ".4456666655...",
        "..cccmmccc....",
        "..45555555....",
        "...455.55.....",
        "...44.44......",
        "...kk.kkk.....",
    ],
];

const SWARM: Art = &["...777...", ".7788877.", "778888877", "78k88k887", "788888887", "677777776", ".6.6.6.6."];

const WALK: Art = &[
    "....77777....",
    "..778888877..",
    ".78##888##87.",
    "7888888888887",
    "7777777777777",
    "...sssssss...",
    "...sksssks...",
    "...sssssss...",
    "..555555555..",
    ".55.55555.55.",
    ".5..55555..5.",
    "....55.55....",
    "...444.444...",
];

const BAT: [Art; 2] = [
    &[
        "6......4.4......6",
        "66....44444....66",
        "676..4777774..676",
        "6776.47k7k74.6776",
        "67776777777767776",
        "6.6776777776776.6",
        "....67.777.76....",
        ".......#.#.......",
    ],
    &[
        ".......4.4.......",
        "......44444......",
        ".....4777774.....",
        "..66.47k7k74.66..",
        ".677777777777776.",
        "677767777777.7776",
        "676...7.7.7...676",
        "66.....#.#.....66",
    ],
];

const SHELL: Art = &[
    "....6666666......",
    "..66889998866....",
    ".6888899988886...",
    ".6888#99#88886...",
    "68888899988888666",
    "6888889998888867k",
    "68888899988886666",
    "4444444444444444.",
    ".44.44...44.44...",
    ".4..4.....4..4...",
];

const BIG: Art = &[
    ".......66666.......",
    "......6777776......",
    ".....677777776.....",
    ".....67k777k76.....",
    ".....677777776.....",
    ".....67#777#76.....",
    "...6666777776666...",
    "..6777766666677776.",
    ".677777777777777776",
    ".677677777777767776",
    "6777677777777776776",
    "6777678888887776776",
    "6777678888887776776",
    "6776.6888888776.676",
    "6776.6777777776.676",
    "777..cccccccccc.777",
    "777..555555555..777",
    ".....5555.5555.....",
    ".....666...666.....",
    ".....666...666.....",
    "....6666...6666....",
];

const CROWN: Art = &["#..#..#", "c#.#.#c", "ccccccc"];

fn body(b: Body, time: f32) -> Art {
    match b {
        Body::Swarm => SWARM,
        Body::Walk => WALK,
        Body::Fly => BAT[(time * 7.0) as usize % 2],
        Body::Shell => SHELL,
        Body::Big => BIG,
    }
}

/// 足元が (x, foot) に来るように魔物を描く。
#[allow(clippy::too_many_arguments)]
pub fn foe(d: &mut DotField, b: Body, tone: Rgb, x: f32, foot: f32, time: f32, hurt: f32, cold: bool, scale: i32, crowned: bool) {
    let art = body(b, time);
    let mut p = Paint::of(if cold { mix(tone, [0.5, 0.85, 1.0], 0.38) } else { tone });
    p.flash = hurt * 0.8;
    let hop = match b {
        Body::Swarm => (time * 9.0).sin().abs() * 3.0,
        Body::Walk | Body::Shell => (time * 7.0).sin().abs(),
        _ => 0.0,
    } * scale as f32;
    kit::stand(d, art, x, foot - hop, p, false, scale);
    if crowned {
        kit::stand(d, CROWN, x, foot - hop - (art.len() as i32 * scale) as f32 + 1.0, Paint::of(kit::GOLD), false, scale);
    }
}

pub fn foe_height(b: Body) -> f32 {
    body(b, 0.0).len() as f32
}

pub struct Hero {
    pub kind: Kind,
    pub rarity: usize,
    pub mail: usize,
    /// 振ってからの割合 (0..1)。1で構えに戻る。
    pub swing: f32,
    pub walking: bool,
    pub time: f32,
    pub hurt: f32,
    pub down: bool,
}

/// 鎧の珍しさごとの、外套と差し色。
const CLOAK: [(Rgb, Rgb); 5] = [
    ([0.72, 0.62, 0.50], [0.86, 0.42, 0.32]),
    ([0.42, 0.74, 0.48], [0.98, 0.86, 0.50]),
    ([0.38, 0.58, 0.98], [0.94, 0.96, 1.0]),
    ([0.66, 0.38, 0.92], [1.0, 0.78, 0.34]),
    ([1.0, 0.88, 0.60], [1.0, 0.38, 0.30]),
];

pub fn hero(d: &mut DotField, x: f32, foot: f32, h: &Hero, scale: i32) {
    let s = scale as f32;
    let (cloth, accent) = CLOAK[h.mail];
    let mut p = Paint::of(cloth);
    (p.accent, p.flash) = (accent, h.hurt * 0.7);
    let step = h.walking && (h.time * 7.0) as i32 % 2 == 1;
    let bob = if h.walking { f32::from(step) } else { ((h.time * 3.0).sin() * 0.6).round() };
    if h.down {
        for (i, c) in [(-7, 0.6), (-3, 0.8), (1, 0.9), (5, 0.7)] {
            d.glow(x + i as f32 * s, foot - 2.0 * s, 4.0 * s, cloth, c);
        }
        weapon(d, h.kind, h.rarity, (x + 6.0 * s, foot - 1.0), 0.1, s, h.time);
        return;
    }
    if h.mail >= 3 {
        d.glow(x, foot - 9.0 * s, 15.0 * s, cloth, 0.28);
    }
    kit::stand(d, HERO[usize::from(step)], x, foot - bob * s, p, false, scale);
    let hand = (x + 3.5 * s, foot - (7.0 + bob) * s);
    let t = h.swing;
    // 構えの角度。振る時は振りかぶってから一気に下ろす。
    let ease = 1.0 - (1.0 - t).powi(3);
    let rest = match h.kind {
        Kind::Staff | Kind::Hammer => 1.35,
        Kind::Spear => 0.12,
        Kind::Bow => 0.0,
        _ => 0.9,
    };
    let (angle, thrust) = match h.kind {
        Kind::Spear => (0.05, 16.0 * (1.0 - t).powi(2)),
        Kind::Bow => (0.0, 0.0),
        Kind::Staff => (1.35 - 0.8 * (1.0 - t).powi(2), 0.0),
        Kind::Hammer => (2.4 - 2.6 * ease.min(1.0), 0.0),
        _ => (2.0 - 2.7 * ease, 0.0),
    };
    let angle = if t >= 1.0 { rest } else { angle };
    let hand = (hand.0 + thrust * s, hand.1);
    weapon(d, h.kind, h.rarity, hand, angle, s, h.time);
    if h.kind == Kind::Twin {
        let other = if t >= 1.0 { 0.4 } else { -0.7 + 2.7 * ease };
        weapon(d, h.kind, h.rarity, (hand.0 - 1.0 * s, hand.1 + 2.0 * s), other, s, h.time);
    }
    if t < 1.0 {
        trail(d, h, hand, s);
    }
}

fn thick(d: &mut DotField, a: (f32, f32), b: (f32, f32), c: Rgb, s: f32) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1)).ceil().max(1.0) as i32;
    let w = s.round() as i32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let (x, y) = ((a.0 + (b.0 - a.0) * t).round() as i32, (a.1 + (b.1 - a.1) * t).round() as i32);
        for (dx, dy) in [(0, 0), (w, 0), (0, w)] {
            d.set(x + dx, y + dy, c);
        }
    }
}

/// 手に持つ武器。珍しいほど長く、光る。
fn weapon(d: &mut DotField, k: Kind, rarity: usize, hand: (f32, f32), angle: f32, s: f32, time: f32) {
    let tone = RARITY[rarity].2;
    let at = |r: f32, side: f32| (hand.0 + (angle.cos() * r - angle.sin() * side) * s, hand.1 - (angle.sin() * r + angle.cos() * side) * s);
    let grown = 1.0 + rarity as f32 * 0.12;
    let steel = mix([0.86, 0.90, 0.96], tone, if rarity == 0 { 0.0 } else { 0.55 });
    let wood = [0.52, 0.36, 0.24];
    let mut tip = at(12.0 * grown, 0.0);
    match k {
        Kind::Sword => {
            thick(d, at(-2.0, 0.0), at(2.0, 0.0), wood, s);
            thick(d, at(2.0, -2.0), at(2.0, 2.0), tone, s);
            thick(d, at(3.0, 0.0), tip, steel, s);
        }
        Kind::Spear => {
            tip = at(16.0 * grown, 0.0);
            thick(d, at(-9.0, 0.0), at(12.0, 0.0), wood, 1.0);
            thick(d, at(11.0, 0.0), tip, steel, s);
        }
        Kind::Bow => {
            tip = at(4.0, 0.0);
            for i in -8..8 {
                let f = |i: i32| at(4.0 - (i as f32 / 8.0).powi(2) * 4.0, i as f32 * grown);
                thick(d, f(i), f(i + 1), mix(wood, tone, 0.6), 1.0);
            }
            line(d, at(0.0, -8.0 * grown), at(0.0, 8.0 * grown), WHITE, 0.6);
        }
        Kind::Hammer => {
            tip = at(12.0 * grown, 0.0);
            thick(d, at(-2.0, 0.0), tip, wood, s);
            for r in 0..6 {
                thick(d, at(9.0 * grown + r as f32, -4.0 * grown), at(9.0 * grown + r as f32, 4.0 * grown), steel, 1.0);
            }
        }
        Kind::Twin => {
            tip = at(8.0 * grown, 0.0);
            thick(d, at(-1.0, 0.0), at(1.0, 0.0), wood, s);
            thick(d, at(1.0, 0.0), tip, steel, 1.0);
        }
        Kind::Staff => {
            thick(d, at(-6.0, 0.0), tip, wood, 1.0);
            d.glow(tip.0, tip.1, (4.0 + rarity as f32) * s, mix(tone, [0.6, 0.8, 1.0], 0.5), 0.9 + 0.3 * (time * 5.0).sin());
        }
    }
    if rarity > 0 {
        d.glow(tip.0, tip.1, (3.0 + 2.2 * rarity as f32) * s, tone, 0.18 + 0.10 * rarity as f32);
    }
}

/// 振りの残像。
fn trail(d: &mut DotField, h: &Hero, hand: (f32, f32), s: f32) {
    let tone = mix(RARITY[h.rarity].2, WHITE, 0.35);
    let fade = (1.0 - h.swing).powi(2) * 1.4;
    let long = 1.0 + h.rarity as f32 * 0.18;
    match h.kind {
        Kind::Sword | Kind::Twin => {
            let r = if h.kind == Kind::Sword { 19.0 } else { 13.0 } * long * s;
            for i in 0..36 {
                let a = 1.5 - i as f32 / 36.0 * 2.4;
                let k = i as f32 / 36.0;
                for w in 0..(4.0 * s) as i32 {
                    let q = r - w as f32;
                    d.add((hand.0 + a.cos() * q) as i32, (hand.1 - a.sin() * q) as i32, tone, fade * k * (1.0 - w as f32 / (4.0 * s)));
                }
            }
        }
        Kind::Spear => {
            for w in -1..=1 {
                line(d, (hand.0 + 8.0 * s, hand.1 + w as f32), (hand.0 + 42.0 * long * s, hand.1 + w as f32), tone, fade * if w == 0 { 1.0 } else { 0.4 });
            }
        }
        _ => {}
    }
}

/// 地面から天まで伸びる光の柱。珍しい拾い物を遠くからでも知らせる。
pub fn beam(d: &mut DotField, x: f32, foot: f32, tone: Rgb, strength: f32, wide: f32) {
    for y in 0..foot as i32 {
        let k = strength * (0.35 + 0.65 * y as f32 / foot);
        let w = wide.ceil() as i32;
        for dx in -w..=w {
            d.add(x as i32 + dx, y, tone, k * (1.0 - (dx as f32 / (wide + 1.0)).abs()).max(0.0));
        }
    }
    d.glow(x, foot, wide * 3.0, tone, strength);
}

struct Look {
    top: Rgb,
    low: Rgb,
    far: Rgb,
    near: Rgb,
    ground: Rgb,
}

const LOOKS: [Look; 8] = [
    Look { top: [0.03, 0.05, 0.14], low: [0.12, 0.20, 0.30], far: [0.07, 0.13, 0.18], near: [0.06, 0.16, 0.12], ground: [0.16, 0.34, 0.18] },
    Look { top: [0.06, 0.03, 0.13], low: [0.22, 0.12, 0.30], far: [0.12, 0.07, 0.20], near: [0.09, 0.05, 0.14], ground: [0.26, 0.18, 0.34] },
    Look { top: [0.02, 0.05, 0.07], low: [0.05, 0.14, 0.18], far: [0.05, 0.12, 0.16], near: [0.04, 0.09, 0.12], ground: [0.16, 0.30, 0.36] },
    Look { top: [0.16, 0.07, 0.10], low: [0.52, 0.28, 0.16], far: [0.36, 0.20, 0.14], near: [0.28, 0.15, 0.10], ground: [0.62, 0.44, 0.24] },
    Look { top: [0.03, 0.08, 0.18], low: [0.20, 0.42, 0.56], far: [0.26, 0.44, 0.56], near: [0.34, 0.54, 0.66], ground: [0.60, 0.80, 0.90] },
    Look { top: [0.10, 0.02, 0.03], low: [0.42, 0.11, 0.05], far: [0.20, 0.06, 0.06], near: [0.13, 0.04, 0.05], ground: [0.34, 0.13, 0.10] },
    Look { top: [0.10, 0.16, 0.36], low: [0.72, 0.62, 0.52], far: [0.62, 0.62, 0.68], near: [0.78, 0.76, 0.74], ground: [0.84, 0.80, 0.70] },
    Look { top: [0.02, 0.01, 0.05], low: [0.12, 0.05, 0.20], far: [0.22, 0.18, 0.30], near: [0.28, 0.24, 0.36], ground: [0.44, 0.40, 0.52] },
];

fn ridge(x: f32, salt: f32, a: f32, b: f32) -> f32 {
    a * (x * 0.031 + salt).sin() + b * (x * 0.083 + salt * 2.7).sin()
}

/// 土地の景色。`walk` は歩いた距離で、近い物ほど速く流れる。
pub fn scenery(d: &mut DotField, land: usize, round: u32, walk: f32, time: f32, ground: i32, s: f32) {
    let look = &LOOKS[land];
    // 2周目からは、同じ土地でも空の色が変わる。
    let dye = |c: Rgb| if round == 0 { c } else { mix(c, kit::rainbow(round as f32 * 0.31).map(|v| v * (c[0] + c[1] + c[2]) * 0.6), 0.45) };
    let (w, h) = (d.width() as i32, d.height() as i32);
    kit::backdrop(d, 100 + land as u32 + round * 8, ground, |x, y| {
        let c = mix(dye(look.top), dye(look.low), (y as f32 / ground as f32).powf(1.6));
        c.map(|v| v + (dither(x, y) - 0.5) * 0.035)
    });
    let g = ground as f32;
    match land {
        0 | 7 => {
            for i in 0..46 {
                let (x, y) = (hash(i * 3 + 1) * w as f32, hash(i * 3 + 2) * g * 0.7);
                d.add(x as i32, y as i32, WHITE, 0.25 + 0.35 * (time * 1.7 + i as f32).sin().abs());
            }
            let (mx, my, r) = (w as f32 * 0.78, g * 0.24, if land == 7 { 17.0 } else { 9.0 } * s);
            let c = if land == 7 { [0.36, 0.58, 0.86] } else { [1.0, 0.95, 0.80] };
            d.glow(mx, my, r * 2.4, c, 0.35);
            disc(d, mx, my, r, c);
        }
        3 | 6 => {
            let (mx, my) = (w as f32 * 0.74, g * 0.40);
            d.glow(mx, my, 34.0 * s, [1.0, 0.72, 0.40], 0.6);
            disc(d, mx, my, 9.0 * s, [1.0, 0.90, 0.66]);
        }
        4 => {
            for x in 0..w {
                let band = g * 0.22 + ridge(x as f32 + time * 6.0, 0.0, 7.0, 3.0) * s;
                for k in 0..(18.0 * s) as i32 {
                    d.add(x, band as i32 + k, [0.24, 0.92, 0.66], 0.36 * (1.0 - k as f32 / (18.0 * s)));
                }
            }
        }
        5 => {
            let (cx, top) = (w as f32 * 0.70 - walk * 0.02 % 10.0, g * 0.30);
            for y in top as i32..ground {
                let half = (y as f32 - top) * 0.75 + 6.0 * s;
                for x in (cx - half) as i32..(cx + half) as i32 {
                    let x3 = (x + 9_000) as u32 / 3;
                    let vein = (hash(x3 * 7) < 0.14) && hash((y / 4) as u32 * 13 + x3) < 0.6;
                    let c = if vein { [1.0, 0.44, 0.14] } else { [0.17, 0.06, 0.07] };
                    d.set(x, y, c.map(|v| v * if vein { 0.6 + 0.3 * (time * 2.0 + y as f32 * 0.1).sin() } else { 1.0 }));
                }
            }
            d.glow(cx, top, 26.0 * s, [1.0, 0.46, 0.16], 0.8);
        }
        _ => {}
    }
    // 遠くと近くの2枚の影絵。
    for (layer, pace, base, tone) in [(0, 0.25, 0.30, look.far), (1, 0.55, 0.15, look.near)] {
        let tone = dye(tone);
        for x in 0..w {
            let wx = x as f32 / s + walk * pace;
            let cell = (wx / 17.0).floor();
            let r = hash(cell as i32 as u32 * 11 + layer * 97 + land as u32);
            let mid = (wx / 17.0 - cell - 0.5).abs();
            let mut tall = g / s * base * 0.55 + ridge(wx, layer as f32 * 3.0 + land as f32, 5.0, 2.0);
            match land {
                1 => tall += if mid < 0.10 + 0.05 * layer as f32 { 90.0 } else if mid < 0.42 { (0.42 - mid) * 60.0 * r } else { 0.0 },
                2 => tall += (0.5 - mid).max(0.0) * 46.0 * r * r,
                4 => tall = g / s * base * 0.4 + (0.5 - mid) * 40.0 * r,
                6 => tall += if r > 0.45 && mid < 0.26 { 18.0 + 16.0 * r + if mid < 0.05 { 7.0 } else { 0.0 } } else { 0.0 },
                7 => tall -= (0.35 - mid).max(0.0) * 22.0 * r,
                _ => {}
            }
            for y in (g - tall * s).max(0.0) as i32..ground {
                d.set(x, y, tone.map(|v| v * (0.85 + 0.3 * (y as f32 / g))));
            }
            if land == 2 && layer == 0 {
                // 天井の鍾乳石。
                let long = (0.5 - mid).max(0.0) * 60.0 * r;
                (0..(long * s) as i32).for_each(|y| d.set(x, y, tone));
            }
        }
    }
    if land == 2 {
        for i in 0..9 {
            let x = ((hash(i * 5) * 200.0 - walk * 0.55).rem_euclid(120.0)) * s;
            let y = g - (6.0 + hash(i * 5 + 1) * 26.0) * s;
            d.glow(x, y, 7.0 * s, [0.36, 0.92, 1.0], 0.55 + 0.2 * (time * 2.0 + i as f32).sin());
        }
    }
    // 地面。
    let soil = dye(look.ground);
    for y in ground..h {
        let deep = (y - ground) as f32 / (h - ground).max(1) as f32;
        for x in 0..w {
            let wx = (x as f32 / s + walk).floor() as i32;
            let fleck = hash((wx * 31 + (y / 2) * 977) as u32) < 0.07;
            let k = (0.72 - 0.5 * deep) * if fleck { 1.35 } else { 1.0 };
            d.set(x, y, soil.map(|v| v * k));
        }
    }
    for x in 0..w {
        let wx = (x as f32 / s + walk).floor() as i32;
        let blade = (hash(wx as u32 * 7) * 4.0 * s) as i32;
        if matches!(land, 0 | 1) {
            (0..blade).for_each(|k| d.set(x, ground - k, soil));
        }
        d.set(x, ground, soil.map(|v| v * 1.25));
    }
    // 舞う物。
    let (n, tone, up): (u32, Rgb, f32) = match land {
        0 => (7, [0.80, 1.0, 0.50], 1.0),
        4 => (30, WHITE, -14.0),
        5 => (24, [1.0, 0.56, 0.20], 16.0),
        3 => (16, [1.0, 0.82, 0.52], 0.6),
        _ => (0, WHITE, 0.0),
    };
    for i in 0..n {
        let x = (hash(i * 9 + 4) * 200.0 - walk * 0.8 - time * 6.0).rem_euclid(110.0) * s;
        let y = (hash(i * 9 + 5) * g - time * up * s * (0.6 + hash(i))).rem_euclid(g);
        d.add(x as i32, y as i32, tone, 0.5 + 0.4 * (time * 2.0 + i as f32 * 1.3).sin());
    }
}

pub fn disc(d: &mut DotField, cx: f32, cy: f32, r: f32, c: Rgb) {
    for y in (cy - r) as i32..=(cy + r) as i32 {
        for x in (cx - r) as i32..=(cx + r) as i32 {
            if (x as f32 - cx).hypot(y as f32 - cy) <= r {
                d.set(x, y, c);
            }
        }
    }
}

const HARE: Art = &["#.#.......", "#.#.......", "#9#9......", "9k999.....", "999999999#", ".99999999#", "..9999999.", "..9....99."];

pub fn hare(d: &mut DotField, x: f32, foot: f32, time: f32, scale: i32) {
    let hop = (time * 9.0).sin().abs() * 6.0 * scale as f32;
    d.glow(x, foot - 5.0 * scale as f32, 15.0 * scale as f32, kit::GOLD, 0.7);
    kit::stand(d, HARE, x, foot - hop, Paint::of([1.0, 0.86, 0.46]), false, scale);
}

/// 竜巻。
pub fn twister(d: &mut DotField, x: f32, foot: f32, time: f32, s: f32) {
    for k in 0..(52.0 * s) as i32 {
        let t = k as f32 / (52.0 * s);
        let r = (3.0 + 10.0 * t) * s;
        for j in 0..3 {
            let a = time * 11.0 + k as f32 * 0.22 / s + j as f32 * TAU / 3.0;
            d.add((x + a.cos() * r) as i32, foot as i32 - k, [0.60, 1.0, 0.84], 0.9 - 0.4 * t);
        }
    }
}

/// 主人公のまわりを回る刃。
pub fn blades(d: &mut DotField, x: f32, y: f32, n: u32, time: f32, s: f32) {
    for i in 0..n {
        let a = time * 5.0 + i as f32 * TAU / n as f32;
        let (bx, by) = (x + a.cos() * 18.0 * s, y + a.sin() * 9.0 * s);
        let t = a + PI / 2.0;
        thick(d, (bx - t.cos() * 4.0 * s, by - t.sin() * 2.0 * s), (bx + t.cos() * 4.0 * s, by + t.sin() * 2.0 * s), [0.88, 0.94, 1.0], 1.0);
        d.glow(bx, by, 5.0 * s, [0.7, 0.85, 1.0], 0.4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_is_a_clean_rectangle() {
        for art in [HERO[0], HERO[1], SWARM, WALK, BAT[0], BAT[1], SHELL, BIG, CROWN, HARE] {
            assert!(art.iter().all(|l| l.len() == art[0].len()), "{art:#?}");
        }
    }
}
