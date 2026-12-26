//! 千回目の勇者 — 絵。勇者・群れ・床・技。

use std::f32::consts::TAU;

use super::data::{Breed, World};
use crate::dot_field::{dither, mix, DotField, Rgb};
use crate::games::proto::hirou::art::disc;
use crate::games::proto::kit::{self, hash, line, Art, Paint, GOLD, WHITE};

const HERO: [Art; 2] = [
    &[
        "...5555...",
        "..577775..",
        ".57788775.",
        ".57ssss75.",
        ".5skssks5.",
        "..ssssss..",
        "..cccccc..",
        ".c555555c.",
        "cc566665cc",
        ".c566665c.",
        "..555555..",
        "..kk..kk..",
    ],
    &[
        "...5555...",
        "..577775..",
        ".57788775.",
        ".57ssss75.",
        ".5skssks5.",
        "..ssssss..",
        "..cccccc..",
        ".c555555c.",
        "cc566665cc",
        ".c566665c.",
        "..555555..",
        "...kkkk...",
    ],
];
const BLOB: [Art; 2] = [
    &["..7777..", ".788887.", "78888887", "7k88k887", "78888887", ".666666."],
    &["........", "..7777..", ".788887.", "78k88k87", "78888887", "66666666"],
];
const BAT: [Art; 2] = [
    &["6..4..4..6", "66.4444.66", "6664774666", ".66k77k66.", "...7777...", "....77...."],
    &["...4..4...", "...4444...", ".66477466.", "666k77k666", "66.7777.66", "6...77...6"],
];
const GHOST: Art = &["..8888..", ".888888.", "88k88k88", "88888888", "888kk888", "88888888", "88888888", "8.88.88.", "...8..8."];
const ROCK: Art = &[
    "...666666...",
    ".6677777766.",
    "667778877766",
    "677#k77#k776",
    "677777777776",
    "677kkkkkk776",
    "6677#7#77766",
    ".6677777766.",
    ".555.55.555.",
    ".55......55.",
];
const KING: Art = &[
    "....c...c...c....",
    "....cc.ccc.cc....",
    "....ccccccccc....",
    "...77777777777...",
    "..7788888888877..",
    ".778888888888877.",
    ".788kk88888kk887.",
    "7788k#k888k#k8877",
    "77888kk888kk88877",
    "77888888888888877",
    "7788kkkkkkkkk8877",
    ".788k#k#k#k#k887.",
    ".7788kkkkkkk8877.",
    "..77888888888877.",
    "...777777777777..",
    "..6666.....6666..",
    "..666.......666..",
];

/// 床。奥へ流れる模様と、その世界の物。
pub fn floor(d: &mut DotField, land: usize, w: &World, cam: (f32, f32), time: f32, s: f32) {
    let (wide, tall) = (d.width() as i32, d.height() as i32);
    // 大きな石畳の目と、細かな粒。
    kit::tiled(d, 300 + land as u32, 240, (cam.0.floor() as i32, cam.1.floor() as i32), s as i32, |wx, wy| {
        let tone = 0.86 + 0.28 * hash((wx / 20 * 73 + wy / 20 * 179) as u32);
        let seam = matches!(land, 2 | 6 | 7) && (wx % 20 == 0 || wy % 20 == 0);
        let c = w.floor.map(|v| v * tone * if seam { 0.55 } else { 1.0 });
        let c = if hash((wx * 31 + wy * 1_013) as u32) < 0.035 { mix(c, w.deco, 0.45) } else { c };
        c.map(|v| v + (dither(wx, wy) - 0.5) * 0.015)
    });
    // 置き物。升目ごとに1つ、あったりなかったり。
    let (gx, gy) = ((cam.0 / 30.0).floor() as i32, (cam.1 / 30.0).floor() as i32);
    for j in -1..=(tall as f32 / s / 30.0) as i32 + 1 {
        for i in -1..=(wide as f32 / s / 30.0) as i32 + 1 {
            let (cx, cy) = (gx + i, gy + j);
            // 升目の番号。後で小さな数を足しても、あふれない大きさに収める。
            let key = (cx * 911 + cy * 353) as u32 >> 1;
            if hash(key) > 0.45 {
                continue;
            }
            let x = ((cx as f32 + hash(key + 1)) * 30.0 - cam.0) * s;
            let y = ((cy as f32 + hash(key + 2)) * 30.0 - cam.1) * s;
            deco(d, land, w, x, y, key, time, s);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn deco(d: &mut DotField, land: usize, w: &World, x: f32, y: f32, key: u32, time: f32, s: f32) {
    let c = w.deco;
    match land {
        0 => {
            for k in -2..=2 {
                let sway = (time * 1.5 + k as f32 + key as f32).sin() * 0.8 * s;
                line(d, (x + k as f32 * 1.6 * s, y), (x + k as f32 * 2.2 * s + sway, y - (6.0 - (k as f32).abs()) * s), c, 0.8);
            }
            if key.is_multiple_of(3) {
                disc(d, x, y - 7.0 * s, 1.6 * s, [1.0, 0.86, 0.42]);
            }
        }
        1 => {
            (0..(9.0 * s) as i32).for_each(|k| (0..(3.0 * s) as i32).for_each(|q| d.set(x as i32 + q, y as i32 - k, [0.34, 0.52, 0.26])));
            line(d, (x - 3.0 * s, y - 4.0 * s), (x, y - 4.0 * s), [0.34, 0.52, 0.26], 1.0);
            line(d, (x - 3.0 * s, y - 7.0 * s), (x - 3.0 * s, y - 4.0 * s), [0.34, 0.52, 0.26], 1.0);
        }
        2 | 7 => {
            let up = 4.0 + 6.0 * hash(key + 5);
            for k in 0..(up * s) as i32 {
                let half = (1.0 - k as f32 / (up * s)) * 3.0 * s;
                (-half as i32..=half as i32).for_each(|q| d.set(x as i32 + q, y as i32 - k, mix(c, WHITE, if q < 0 { 0.4 } else { 0.0 })));
            }
            d.glow(x, y - 3.0 * s, 8.0 * s, c, 0.35 + 0.15 * (time * 2.0 + key as f32).sin());
        }
        3 => {
            for k in 0..(8.0 * s) as i32 {
                let half = if k > (6.0 * s) as i32 { 2.0 } else { 3.0 } * s;
                (-half as i32..=half as i32).for_each(|q| d.set(x as i32 + q, y as i32 - k, [0.40, 0.38, 0.46]));
            }
            for k in 0..4 {
                disc(d, x + (k as f32 - 1.5) * 3.4 * s, y + (k % 2) as f32 * 1.5 * s, 1.3 * s, c);
            }
        }
        4 => {
            for t in 0..3 {
                for k in 0..(4.0 * s) as i32 {
                    let half = (1.0 - k as f32 / (4.0 * s)) * (5.0 - t as f32) * s;
                    (-half as i32..=half as i32).for_each(|q| d.set(x as i32 + q, (y - t as f32 * 3.4 * s) as i32 - k, if k < 2 { [0.24, 0.40, 0.42] } else { c }));
                }
            }
        }
        5 => {
            let r = (3.0 + 4.0 * hash(key + 4)) * s;
            let lit = 0.7 + 0.3 * (time * 2.0 + key as f32).sin();
            for oy in (-r * 0.5) as i32..=(r * 0.5) as i32 {
                for ox in -r as i32..=r as i32 {
                    if (ox as f32 / r).powi(2) + (oy as f32 / r * 2.0).powi(2) < 1.0 {
                        d.set(x as i32 + ox, y as i32 + oy, mix(c, [1.0, 0.8, 0.3], hash((ox * 7 + oy * 31) as u32) * 0.4).map(|v| v * lit));
                    }
                }
            }
            d.glow(x, y, r * 2.0, c, 0.4 * lit);
        }
        _ => {
            (0..(10.0 * s) as i32).for_each(|k| (0..(4.0 * s) as i32).for_each(|q| d.set(x as i32 + q, y as i32 - k, mix(c, WHITE, if q == 0 { 0.5 } else { 0.0 }).map(|v| v * 0.8))));
            line(d, (x - 2.0 * s, y - 10.0 * s), (x + 6.0 * s, y - 10.0 * s), c, 1.0);
        }
    }
}

pub struct Mob {
    pub breed: Breed,
    pub hurt: f32,
    pub cold: bool,
    pub sick: bool,
    pub id: u32,
}

#[allow(clippy::too_many_arguments)]
pub fn mob(d: &mut DotField, m: &Mob, x: f32, foot: f32, time: f32, tone: Rgb, flip: bool, s: i32) {
    let sc = s as f32;
    let beat = (time * 5.0 + m.id as f32 * 0.37) as usize % 2;
    let (art, size, lift): (Art, i32, f32) = match m.breed {
        Breed::Blob => (BLOB[beat], s, 0.0),
        Breed::Bat => (BAT[beat], s, 5.0 + (time * 5.0 + m.id as f32).sin() * 1.5),
        Breed::Ghost => (GHOST, s, 2.0 + (time * 3.0 + m.id as f32).sin() * 1.5),
        Breed::Rock => (ROCK, s, 0.0),
        Breed::Boss => (KING, s * 2, (time * 5.0).sin().abs() * 2.0),
    };
    let hue = match m.breed {
        Breed::Blob => tone,
        Breed::Bat => mix(tone, [0.72, 0.40, 0.94], 0.55),
        Breed::Ghost => mix(tone, WHITE, 0.6),
        Breed::Rock => mix(tone, [0.60, 0.56, 0.54], 0.6),
        Breed::Boss => mix(tone, [1.0, 0.30, 0.34], 0.45),
    };
    let mut p = Paint::of(hue);
    if m.cold {
        p.tone = mix(hue, [0.56, 0.88, 1.0], 0.7);
    } else if m.sick {
        p.tone = mix(hue, [0.56, 0.96, 0.24], 0.6);
    }
    (p.accent, p.flash) = (GOLD, m.hurt * 0.75);
    // 足元の影。
    let w = art[0].len() as i32 * size / 2 - 1;
    (-w..=w).for_each(|q| d.cover((x as i32) + q, foot as i32, [0.0; 3], 0.45));
    if m.breed == Breed::Boss {
        d.glow(x, foot - 16.0 * sc, 26.0 * sc, [1.0, 0.24, 0.24], 0.30);
        kit::stand(d, art, x, foot - lift * sc, p, flip, size);
    } else {
        kit::stamp(d, art, x, foot - lift * sc, p, flip, size);
    }
}

pub struct Look {
    /// 今の世界と、これまでの一生の数。見た目の格に効く。
    pub world: u32,
    pub level: u32,
    pub hurt: f32,
    pub walking: bool,
    pub time: f32,
    pub ghost: bool,
}

pub fn hero(d: &mut DotField, x: f32, foot: f32, h: &Look, flip: bool, s: i32) {
    let sc = s as f32;
    const CLOTH: [(Rgb, Rgb); 5] = [([0.36, 0.60, 0.98], [0.94, 0.36, 0.32]), ([0.98, 0.52, 0.34], [0.98, 0.90, 0.60]), ([0.34, 0.82, 0.72], [0.62, 0.40, 0.92]), ([0.88, 0.50, 0.92], [1.0, 0.82, 0.40]), ([1.0, 0.90, 0.62], [1.0, 0.36, 0.40])];
    let (cloth, cape) = CLOTH[(h.world as usize).min(4)];
    let mut p = Paint::of(if h.ghost { [0.60, 0.36, 1.0] } else { cloth });
    (p.accent, p.flash) = (cape, h.hurt * 0.7);
    if !h.ghost {
        // 一生の中で育つほど、まとう光が広がる。
        let glow = (h.level as f32 / 26.0).min(1.0);
        d.glow(x, foot - 6.0 * sc, (9.0 + 13.0 * glow) * sc, mix(cloth, GOLD, glow), 0.25 + 0.35 * glow);
        if h.level >= 12 {
            for k in 0..(h.level / 6).min(6) {
                let a = -h.time * 1.7 + k as f32 / (h.level / 6).min(6) as f32 * TAU;
                d.glow(x + a.cos() * 10.0 * sc, foot - 6.0 * sc + a.sin() * 5.0 * sc, 2.4 * sc, GOLD, 1.0);
            }
        }
    }
    let beat = usize::from(h.walking && (h.time * 8.0) as i32 % 2 == 1);
    (-4..=4).for_each(|q| d.cover(x as i32 + q * s, foot as i32, [0.0; 3], 0.5));
    kit::stand(d, HERO[beat], x, foot - beat as f32 * sc, p, flip, s);
}

pub fn tomb(d: &mut DotField, x: f32, foot: f32, s: f32) {
    for k in 0..(10.0 * s) as i32 {
        let half = if k as f32 > 7.0 * s { 3.0 } else { 4.0 } * s;
        (-half as i32..=half as i32).for_each(|q| d.set(x as i32 + q, foot as i32 - k, [0.62, 0.62, 0.70]));
    }
    line(d, (x, foot - 8.0 * s), (x, foot - 3.0 * s), [0.0; 3], 1.0);
    (0..(5.0 * s) as i32).for_each(|k| d.set(x as i32, (foot - 8.0 * s) as i32 + k, [0.24, 0.24, 0.32]));
    (0..(3.0 * s) as i32).for_each(|k| d.set((x - 1.0 * s) as i32 + k, (foot - 6.0 * s) as i32, [0.24, 0.24, 0.32]));
}

/// なぎ払いの弧。`t` は 0..1。
#[allow(clippy::too_many_arguments)]
pub fn slash(d: &mut DotField, x: f32, y: f32, a: f32, r: f32, t: f32, full: bool, s: f32) {
    let span = if full { TAU } else { 2.5 };
    let n = (r * span) as i32;
    let head = (t * 2.4).min(1.0);
    for i in 0..n {
        let k = i as f32 / n as f32;
        if k > head {
            break;
        }
        let q = a - span / 2.0 + k * span;
        let fade = (1.0 - t) * (0.25 + 0.75 * (k / head));
        for w in 0..(5.0 * s) as i32 {
            let rr = r - w as f32;
            d.add((x + q.cos() * rr) as i32, (y + q.sin() * rr) as i32, if full { [1.0, 0.86, 0.6] } else { [0.92, 0.96, 1.0] }, 1.5 * fade * (1.0 - w as f32 / (5.0 * s)));
        }
    }
}

pub fn blade(d: &mut DotField, x: f32, y: f32, a: f32, awake: bool, s: f32) {
    let c = if awake { [1.0, 0.86, 0.5] } else { [0.80, 0.90, 1.0] };
    let (tx, ty) = (-a.sin(), a.cos());
    line(d, (x - tx * 4.0 * s, y - ty * 4.0 * s), (x + tx * 4.0 * s, y + ty * 4.0 * s), WHITE, 1.4);
    line(d, (x - tx * 3.0 * s + a.cos(), y - ty * 3.0 * s + a.sin()), (x + tx * 3.0 * s + a.cos(), y + ty * 3.0 * s + a.sin()), c, 1.0);
    d.glow(x, y, 5.0 * s, c, 0.5);
}

pub fn pool(d: &mut DotField, x: f32, y: f32, r: f32, left: f32, time: f32, awake: bool) {
    let k = (left / 0.6).min(1.0);
    for oy in -r as i32..=r as i32 {
        for ox in -r as i32..=r as i32 {
            let q = (ox as f32).hypot(oy as f32) / r;
            if q < 1.0 {
                let foam = hash(((ox / 2) * 13 + (oy / 2) * 47 + (time * 3.0) as i32) as u32) < 0.12;
                d.cover(x as i32 + ox, y as i32 + oy, if foam { [0.86, 1.0, 0.5] } else if awake { [0.72, 0.30, 0.86] } else { [0.36, 0.66, 0.16] }, k * if foam { 0.8 } else { 0.42 });
            }
        }
    }
}

pub fn whirl(d: &mut DotField, x: f32, y: f32, r: f32, time: f32, burning: bool) {
    let c: Rgb = if burning { [1.0, 0.48, 0.18] } else { [0.60, 1.0, 0.82] };
    for k in 0..(r * 3.0) as i32 {
        let t = k as f32 / (r * 3.0);
        let q = r * (0.25 + 0.75 * t);
        for j in 0..3 {
            let a = time * 10.0 - k as f32 * 0.24 + j as f32 * TAU / 3.0;
            d.add((x + a.cos() * q) as i32, (y - t * r * 1.5 + a.sin() * q * 0.4 + r * 0.6) as i32, c, 1.1 - 0.5 * t);
        }
    }
    d.glow(x, y, r * 1.4, c, 0.35);
}

pub fn gem(d: &mut DotField, x: f32, y: f32, worth: f32, time: f32, s: f32) {
    let c: Rgb = if worth > 6.0 { [1.0, 0.66, 0.30] } else if worth > 1.4 { [0.96, 0.52, 0.94] } else { [0.40, 0.86, 1.0] };
    let r = (1.2 + worth.sqrt() * 0.35).min(3.0) * s;
    let up = (time * 4.0 + x).sin() * 0.6 * s;
    for oy in -r as i32..=r as i32 {
        let half = r as i32 - oy.abs();
        (-half..=half).for_each(|ox| d.set(x as i32 + ox, (y + up) as i32 + oy, mix(c, WHITE, if ox + oy < 0 { 0.6 } else { 0.0 })));
    }
    d.glow(x, y + up, r * 2.4, c, 0.35);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_is_a_clean_rectangle() {
        for art in [HERO[0], HERO[1], BLOB[0], BLOB[1], BAT[0], BAT[1], GHOST, ROCK, KING] {
            assert!(art.iter().all(|l| l.len() == art[0].len()), "{art:#?}");
        }
    }
}
