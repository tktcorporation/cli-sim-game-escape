//! 自販機の塔 — 各階の景色と自販機。台数の段が上がるほど、飾りが重なって豪華になる。

use std::f32::consts::{PI, TAU};

use super::data::TOWER;
use super::sprite::{self, Folk};
use crate::dot_field::{mix, Rgb};
use crate::games::proto::jihan::art::{hash, Brush, WHITE};

/// 自販機1台の幅と高さ、並べる間隔。
const BODY: (f32, f32) = (9.0, 16.0);
const PITCH: f32 = 12.0;
/// 床の厚み。
pub const SLAB: f32 = 2.0;
/// 地上の昼と夜がひと回りする秒数。
const DAY: f32 = 240.0;

/// 人の上着の色。
const COATS: [Rgb; 6] = [[0.86, 0.34, 0.34], [0.32, 0.52, 0.86], [0.90, 0.70, 0.28], [0.36, 0.68, 0.46], [0.62, 0.42, 0.78], [0.80, 0.78, 0.72]];

/// 1つの階を描くのに要る事。
pub struct Scene {
    pub floor: usize,
    pub count: u32,
    pub rank: usize,
    pub time: f32,
    /// 町ごとの色ずれ。
    pub town: u32,
    /// 今の客足の倍率が付いているか。
    pub fever: bool,
    pub fest: bool,
    /// 買った直後の輝き (1..0)。
    pub flash: f32,
    /// 狐の行列ができているか。
    pub queue: bool,
}

/// 0..1 を虹の色にする。
pub fn rainbow(t: f32) -> Rgb {
    [0.0, 0.333, 0.667].map(|p| 0.55 + 0.45 * ((t + p) * TAU).cos())
}

fn dusk(time: f32) -> f32 {
    // 昼は短く、灯りの映える夕方と夜を長くする。
    ((time / DAY * TAU).sin() * 0.5 + 0.5).powi(2)
}

/// 町ごとに、地上の色合いを少しずらす。
fn tint(town: u32, c: Rgb) -> Rgb {
    let [r, g, b] = c;
    match town % 5 {
        0 => c,
        1 => [r * 0.80, g * 1.0, b * 1.35],
        2 => [r * 1.40, g * 0.95, b * 0.80],
        3 => [r * 0.85, g * 1.30, b * 1.0],
        _ => [r * 1.30, g * 0.80, b * 1.35],
    }
}

/// その高さの空の色 (上, 下)。上の階ほど宇宙に近い。
pub fn sky(level: f32, time: f32, town: u32) -> (Rgb, Rgb) {
    const KEYS: [(f32, Rgb, Rgb); 7] = [
        (0.0, [0.08, 0.08, 0.17], [0.17, 0.12, 0.18]),
        (5.0, [0.09, 0.10, 0.24], [0.22, 0.15, 0.25]),
        (7.0, [0.16, 0.20, 0.42], [0.36, 0.30, 0.46]),
        (8.0, [0.03, 0.04, 0.11], [0.09, 0.09, 0.20]),
        (9.0, [0.05, 0.03, 0.14], [0.10, 0.06, 0.22]),
        (10.0, [0.24, 0.10, 0.30], [0.36, 0.17, 0.36]),
        (11.0, [0.03, 0.14, 0.15], [0.05, 0.21, 0.20]),
    ];
    let i = KEYS.iter().rposition(|k| k.0 <= level).unwrap_or(0).min(KEYS.len() - 2);
    let (a, b) = (KEYS[i], KEYS[i + 1]);
    let t = ((level - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let day = dusk(time) * (1.0 - level / 8.0).clamp(0.0, 1.0);
    let lift = |c: Rgb, to: Rgb| tint(town, mix(c, to, day * 0.62));
    (lift(mix(a.1, b.1, t), [0.24, 0.38, 0.58]), lift(mix(a.2, b.2, t), [0.60, 0.44, 0.38]))
}

/// 客1人の今。(横の位置, 右向きか, 立ち止まって買っている進み)。
fn stroll(i: u32, seed: u32, time: f32, w: f32, stops: &[f32]) -> (f32, bool, Option<f32>) {
    let k = seed.wrapping_mul(131).wrapping_add(i * 17);
    let speed = 9.0 + 6.0 * hash(k);
    let walk = (w + 16.0) / speed;
    let lap = walk + 1.6;
    let t = time + hash(k + 1) * lap;
    let (turn, t) = ((t / lap) as u32, t % lap);
    let right = hash(k.wrapping_add(turn * 7) + 2) < 0.5;
    let shop = stops[(hash(k.wrapping_add(turn * 13) + 3) * stops.len() as f32) as usize % stops.len()];
    let from = if right { -8.0 } else { w + 8.0 };
    let reach = (shop - from).abs() / speed;
    let (gone, buying) = match t {
        t if t < reach => (t, None),
        t if t < reach + 1.6 => (reach, Some((t - reach) / 1.6)),
        t => (t - 1.6, None),
    };
    (from + gone * speed * if right { 1.0 } else { -1.0 }, right, buying)
}

/// 自販機の置き場所。その階の景色が隠れないよう、右寄りに空きを残す。
fn places(count: u32, w: f32) -> Vec<f32> {
    let most = (((w - 18.0) / PITCH) as usize).max(1);
    let n = (count as usize).clamp(1, most);
    let left = if n == most { 3.0 } else { (w - n as f32 * PITCH) / 2.0 };
    (0..n).map(|i| left + (i as f32 + 0.5) * PITCH).collect()
}

pub fn floor(b: &mut Brush, s: &Scene) {
    let (l, top, r, bottom) = b.clip;
    let (w, ground) = ((r - l) as f32, bottom as f32 - SLAB);
    let (up, low) = sky(s.floor as f32, s.time, s.town);
    for y in top..bottom {
        let c = mix(up, low, (y - top) as f32 / (bottom - top) as f32);
        (l..r).for_each(|x| b.field.set(x, y, c));
    }
    backdrop(b, s, ground);
    if s.rank >= 4 {
        shafts(b, s, ground);
    }
    let stops = places(s.count, w);
    slab(b, s, ground);
    let folk = Folk::of(s.floor);
    let crowd = (1 + s.rank as u32 + s.count.min(4) / 2) * if s.fever || s.fest || s.queue { 2 } else { 1 };
    let people: Vec<_> = (0..crowd.min((w / 5.0) as u32)).map(|i| (i, stroll(i, s.floor as u32 + 1, s.time * if s.fever { 1.9 } else { 1.0 }, w, &stops))).collect();
    for &x in &stops {
        let busy = people.iter().any(|(_, p)| p.2.is_some_and(|t| t > 0.45) && (p.0 - x).abs() < 4.0);
        machine(b, s, x, ground, busy);
    }
    if s.rank >= 1 {
        bulbs(b, s, top as f32 + 2.0);
    }
    if s.rank >= 2 {
        sign(b, s, w - 7.0, top as f32 + 12.0);
    }
    for (i, (x, right, buying)) in people {
        let hue = hash(i * 5 + s.floor as u32 * 31);
        let tone = match folk {
            Folk::Person => COATS[(hue * COATS.len() as f32) as usize % COATS.len()],
            Folk::Rabbit | Folk::Sheep => [0.92, 0.88, 0.94],
            Folk::Shadow => mix(TOWER[s.floor].tone, WHITE, 0.4),
            _ => mix(TOWER[s.floor].tone, rainbow(hue), 0.6),
        };
        let float = matches!(folk, Folk::Bird | Folk::Star);
        let lift = if float { 7.0 + 3.0 * (s.time * 2.0 + hue * 9.0).sin() } else { 0.0 };
        let step = if buying.is_some() && !float { 0 } else { (s.time * 6.0 + hue * 7.0) as usize };
        sprite::stand(b, folk.art(step), x, ground + 1.0 - lift, tone, 1.0, !right);
        if let Some(t) = buying.filter(|&t| t > 0.45) {
            let rise = (t - 0.45) * 22.0;
            let glow = 1.0 - (t - 0.45);
            b.glow(x, ground - 11.0 - lift - rise, 4.0, [1.0, 0.80, 0.36], 0.6 * glow);
            b.disc(x, ground - 11.0 - lift - rise, 1.0, [1.0, 0.86, 0.46]);
        }
    }
    if s.rank >= 5 {
        sparks(b, s, ground);
    }
    if s.flash > 0.0 {
        for y in top..bottom {
            for x in l..r {
                let sweep = 1.0 - ((x as f32 / w) - (1.0 - s.flash) * 1.4 + 0.2).abs() * 5.0;
                if sweep > 0.0 {
                    b.light(x, y, mix(TOWER[s.floor].tone, WHITE, 0.5), sweep * 0.6);
                }
            }
        }
    }
}

/// まだ建っていない階。`known` なら形だけが透けて見える。
pub fn shadow(b: &mut Brush, floor: usize, known: bool, near: f32, time: f32, town: u32) {
    let (l, top, r, bottom) = b.clip;
    let (w, h) = ((r - l) as f32, (bottom - top) as f32);
    let (up, low) = sky(floor as f32, time, town);
    for y in top..bottom {
        let c = mix(up, low, (y - top) as f32 / h).map(|v| v * 0.34);
        (l..r).for_each(|x| b.field.set(x, y, c));
    }
    let ground = bottom as f32 - SLAB;
    // 足場。貯まるほど組み上がっていく。
    let steel = [0.30, 0.28, 0.34];
    let built = (near * w) as i32;
    for x in 0..built {
        if x % 9 == 0 || (x + (h as i32 / 2)) % 9 == 0 {
            b.block(x as f32, top as f32 + h * 0.2, x as f32 + 1.0, ground, steel.map(|v| v * 0.6));
        }
        b.dot(x, (top as f32 + h * 0.55) as i32, steel);
    }
    b.block(0.0, ground, built as f32, ground + 1.0, [0.62, 0.50, 0.34]);
    let (cx, cy) = (w / 2.0, top as f32 + h * 0.56);
    let beat = 0.75 + 0.25 * (time * 2.2).sin();
    if known {
        let tone = TOWER[floor].tone;
        b.glow(cx, cy, h * 0.55, tone, 0.26 * beat);
        sprite::stand(b, sprite::ITEMS[floor], cx, cy + 4.0, tone, 0.35 + 0.45 * near * beat, false);
    } else {
        const WHAT: sprite::Art = &[".999.", "9...9", "...9.", "..9..", "..9..", ".....", "..9.."];
        sprite::stand(b, WHAT, cx, cy + 4.0, [0.52, 0.50, 0.62], 0.7 * beat, false);
    }
}

fn slab(b: &mut Brush, s: &Scene, ground: f32) {
    let (l, _, r, bottom) = b.clip;
    let edge = trim(s, 0.0).unwrap_or([0.40, 0.38, 0.44]);
    b.block(l as f32, ground, r as f32, bottom as f32, [0.10, 0.09, 0.12]);
    if s.rank >= 4 {
        (l..r).for_each(|x| b.dot(x, ground as i32, rainbow(x as f32 / 40.0 - s.time * 0.25)));
    } else {
        b.block(l as f32, ground, r as f32, ground + 1.0, edge.map(|v| v * 0.8));
    }
    if s.rank >= 3 {
        // 赤い敷物。
        b.block(l as f32, ground + 1.0, r as f32, bottom as f32, [0.52, 0.10, 0.16]);
    }
}

/// 段ごとの縁の色。
fn trim(s: &Scene, along: f32) -> Option<Rgb> {
    match s.rank {
        0 => None,
        1 => Some([0.86, 0.52, 0.32]),
        2 => Some([0.80, 0.86, 0.94]),
        3 | 4 => Some([1.0, 0.80, 0.34]),
        _ => Some(rainbow(along - s.time * 0.35)),
    }
}

/// 自販機1台。(x, ground) は足元の中央。
fn machine(b: &mut Brush, s: &Scene, x: f32, ground: f32, busy: bool) {
    let tone = TOWER[s.floor].tone;
    let (w, h) = BODY;
    let (left, top) = ((x - w / 2.0).round(), ground - h);
    let body = mix(tone, [0.12, 0.10, 0.16], 0.36);
    b.glow(x, ground - h * 0.6, 13.0 + s.rank as f32 * 1.2, mix(tone, WHITE, 0.25), if busy { 0.62 } else { 0.32 });
    b.glow(x, ground, 8.0, tone, 0.22);
    b.block(left, top, left + w, ground, body);
    b.block(left + w - 1.0, top, left + w, ground, body.map(|v| v * 0.62));
    if let Some(c) = trim(s, x / 60.0) {
        b.block(left, top, left + w, top + 1.0, c);
        b.block(left, top, left + 1.0, ground, c.map(|v| v * 0.85));
        if s.rank >= 3 {
            b.block(left + w - 1.0, top, left + w, ground, c.map(|v| v * 0.7));
            // 冠。
            for dx in [1.0, 4.0, 7.0] {
                b.block(left + dx, top - 1.0, left + dx + 1.0, top, c);
            }
        }
    }
    // 明るい窓に、品が並ぶ。
    let pane = mix(tone, WHITE, 0.72).map(|v| v * if busy { 1.05 } else { 0.86 });
    b.block(left + 1.0, top + 2.0, left + w - 1.0, top + 9.0, pane);
    for (row, y) in [top + 3.0, top + 6.0].into_iter().enumerate() {
        for col in 0..3 {
            let k = (row * 3 + col) as u32 + s.floor as u32 * 7;
            let c = mix(tone, rainbow(hash(k)), 0.45 * hash(k + 40)).map(|v| v * 0.62);
            b.block(left + 1.0 + col as f32 * 2.4, top + y - top, left + 2.6 + col as f32 * 2.4, y + 2.0, c);
        }
    }
    b.block(left + 1.0, top + 10.0, left + w - 3.0, top + 11.0, [0.94, 0.90, 0.80].map(|v| v * 0.7));
    let slot = if busy { [1.0, 0.92, 0.60] } else { [0.07, 0.06, 0.09] };
    b.block(left + 2.0, ground - 3.0, left + w - 2.0, ground - 1.0, slot);
    b.dot((left + w - 2.0) as i32, (top + 10.0) as i32, [0.40, 1.0, 0.60]);
}

/// 渡した電球。段が上がると色が増える。
fn bulbs(b: &mut Brush, s: &Scene, y: f32) {
    let (l, _, r, _) = b.clip;
    let n = (r - l) / 7;
    for x in l..r {
        let sag = ((x as f32 / 21.0 * PI).sin().abs() * 2.0).round();
        b.dot(x, (y + sag) as i32, [0.22, 0.20, 0.26]);
    }
    for i in 0..n {
        let x = l as f32 + 3.0 + i as f32 * 7.0;
        let sag = ((x / 21.0 * PI).sin().abs() * 2.0).round();
        let on = 0.7 + 0.3 * (s.time * 3.0 + i as f32 * 1.7).sin();
        let c = if s.rank >= 3 { rainbow(i as f32 * 0.19 + s.time * 0.1) } else { [1.0, 0.78, 0.44] };
        b.glow(x, y + sag + 1.0, 5.0, c, 0.42 * on);
        b.dot(x as i32, (y + sag) as i32 + 1, c.map(|v| v * (0.7 + 0.4 * on)));
        b.dot(x as i32 + 1, (y + sag) as i32 + 1, c.map(|v| v * (0.7 + 0.4 * on)));
    }
}

/// 品の光る看板。
fn sign(b: &mut Brush, s: &Scene, x: f32, foot: f32) {
    let tone = TOWER[s.floor].tone;
    let flicker = if (s.time * 0.7 + s.floor as f32).fract() < 0.04 { 0.5 } else { 1.0 };
    b.block(x - 6.0, foot - 10.0, x + 6.0, foot + 2.0, [0.05, 0.05, 0.08]);
    for (x0, y0, x1, y1) in [(-6.0, -10.0, 6.0, -9.0), (-6.0, 1.0, 6.0, 2.0), (-6.0, -10.0, -5.0, 2.0), (5.0, -10.0, 6.0, 2.0)] {
        b.block(x + x0, foot + y0, x + x1, foot + y1, tone.map(|v| v * 0.8 * flicker));
    }
    b.glow(x, foot - 4.0, 13.0, tone, 0.42 * flicker);
    sprite::stand(b, sprite::ITEMS[s.floor], x, foot, tone, flicker, false);
}

/// 床から上がる光の帯。
fn shafts(b: &mut Brush, s: &Scene, ground: f32) {
    let (l, top, r, _) = b.clip;
    let n = 2 + s.rank.min(8) / 2;
    for i in 0..n {
        let base = l as f32 + (r - l) as f32 * (i as f32 + 0.5) / n as f32;
        let lean = (s.time * 0.5 + i as f32 * 2.0).sin() * 0.7;
        let c = rainbow(i as f32 / n as f32 + s.time * 0.05);
        for y in top..ground as i32 {
            let up = ground - y as f32;
            let half = 1.0 + up * 0.10;
            let cx = base + lean * up;
            for x in (cx - half) as i32..=(cx + half) as i32 {
                b.light(x, y, c, 0.16 * (1.0 - up / (ground - top as f32) * 0.5));
            }
        }
    }
}

fn sparks(b: &mut Brush, s: &Scene, ground: f32) {
    let (l, top, r, _) = b.clip;
    let n = 5 * (s.rank as u32 - 4);
    for i in 0..n {
        let t = (s.time * (0.25 + 0.2 * hash(i)) + hash(i + 50)).fract();
        let x = l as f32 + hash(i + 100 + (s.time * 0.25) as u32) * (r - l) as f32;
        let y = ground - t * (ground - top as f32);
        b.light(x as i32, y as i32, rainbow(hash(i + 7) + s.time * 0.1), 1.2 * (1.0 - t));
    }
}

// ── 階ごとの景色 ───────────────────────────────────────

fn stars(b: &mut Brush, time: f32, seed: u32, each: f32) {
    let (l, top, r, bottom) = b.clip;
    let (w, h) = ((r - l) as f32, (bottom - top) as f32);
    for i in 0..(w * h / each) as u32 {
        let k = seed * 997 + i * 3;
        let c = mix([0.7, 0.8, 1.0], [1.0, 0.86, 0.7], hash(k + 2));
        b.light(l + (hash(k) * w) as i32, top + (hash(k + 1) * h) as i32, c, 0.45 + 0.3 * (time * 1.6 + hash(k + 2) * TAU).sin());
    }
}

/// 遠くの町の灯り。
fn skyline(b: &mut Brush, ground: f32, tall: f32, seed: u32, c: Rgb) {
    let (l, _, r, _) = b.clip;
    let mut x = l;
    let mut k = seed;
    while x < r {
        let wide = 5 + (hash(k) * 7.0) as i32;
        let high = tall * (0.35 + 0.65 * hash(k + 1));
        b.block(x as f32, ground - high, (x + wide) as f32, ground, c);
        for wy in (0..high as i32 - 2).step_by(3) {
            for wx in (1..wide - 1).step_by(2) {
                if hash(k + (wy * 31 + wx) as u32) < 0.34 {
                    b.dot(x + wx, (ground - high) as i32 + 2 + wy, [0.86, 0.66, 0.36].map(|v: f32| v * 0.75));
                }
            }
        }
        x += wide;
        k += 977;
    }
}

fn backdrop(b: &mut Brush, s: &Scene, ground: f32) {
    let (l, top, r, _) = b.clip;
    let (lf, tf, w) = (l as f32, top as f32, (r - l) as f32);
    let h = ground - tf;
    let time = s.time;
    match s.floor {
        0 | 14 => {
            // 路地のレンガ塀。始まりの階では、同じ塀が金色に光る。
            let gold = s.floor == 14;
            let brick: Rgb = if gold { [0.52, 0.36, 0.14] } else { [0.20, 0.13, 0.14] };
            for y in top..ground as i32 {
                for x in l..r {
                    let row = (y - top) / 4;
                    let joint = (y - top) % 4 == 3 || (x + row % 2 * 4) % 8 == 7;
                    let shade = 0.75 + 0.35 * hash((x + row % 2 * 4) as u32 / 8 + row as u32 * 57);
                    b.dot(x, y, tint(s.town, brick).map(|v| v * if joint { 0.45 } else { shade }));
                }
            }
            b.block(lf + 4.0, tf, lf + 6.0, ground, [0.26, 0.26, 0.31]);
            // 街灯。1台きりのうちは、これと自販機だけが灯り。
            let lamp = lf + w * 0.84;
            let hum = if (time * 0.31).fract() < 0.05 { 0.4 } else { 1.0 };
            b.block(lamp, tf + 6.0, lamp + 1.0, ground, [0.34, 0.34, 0.40]);
            b.glow(lamp, tf + 7.0, 17.0, [1.0, 0.76, 0.42], (0.55 + 0.05 * s.rank as f32) * hum);
            b.disc(lamp, tf + 6.0, 1.6, [1.0, 0.92, 0.70]);
        }
        1 => {
            skyline(b, tf + h * 0.45, h * 0.36, 40 + s.town, [0.08, 0.08, 0.14]);
            for y in (tf + h * 0.45) as i32..ground as i32 {
                for x in l..r {
                    let wave = (x as f32 * 0.35 + (y as f32) * 1.9 + time * 1.4).sin() + (x as f32 * 0.13 - time * 0.9).sin();
                    let shine = if wave > 1.25 { 0.34 } else { 0.0 };
                    b.dot(x, y, mix([0.05, 0.13, 0.20], [0.70, 0.80, 0.72], shine));
                }
            }
            b.block(lf, tf + h * 0.60, r as f32, tf + h * 0.60 + 1.0, [0.34, 0.24, 0.22]);
            for x in (l..r).step_by(8) {
                b.block(x as f32, tf + h * 0.60, x as f32 + 1.0, tf + h * 0.72, [0.34, 0.24, 0.22]);
            }
        }
        2 => {
            skyline(b, tf + h * 0.55, h * 0.35, 70 + s.town, [0.10, 0.09, 0.15]);
            // 通過する電車。
            let t = (time / 11.0).fract();
            let x0 = lf - 90.0 + t * (w + 330.0);
            let (y0, y1) = (tf + h * 0.36, tf + h * 0.80);
            for x in x0 as i32..x0 as i32 + 88 {
                let at = x - x0 as i32;
                let window = at % 11 > 2 && at % 44 < 41;
                for y in y0 as i32..y1 as i32 {
                    let pane = window && (y as f32) < y0 + h * 0.24 && y as f32 > y0 + 1.0;
                    b.dot(x, y, if pane { [1.0, 0.88, 0.60] } else if (y as f32) > y1 - 3.0 { [0.72, 0.28, 0.24] } else { [0.42, 0.44, 0.52] });
                }
            }
            for x in (l..r).step_by(24) {
                b.block(x as f32 + 10.0, tf, x as f32 + 12.0, ground, [0.24, 0.25, 0.32]);
            }
            b.block(lf, tf, r as f32, tf + 2.0, [0.20, 0.20, 0.27]);
            for x in l..r {
                b.dot(x, ground as i32 - 1, if x % 4 < 2 { [0.80, 0.66, 0.22] } else { [0.40, 0.33, 0.14] });
            }
        }
        3 => {
            // 湯屋のタイル絵。
            for y in top..ground as i32 {
                for x in l..r {
                    let (u, v) = ((x - l) as f32 / w, (y - top) as f32 / h);
                    let peak = 0.26 + (u - 0.40).abs() * 1.35 + 0.02 * (x as f32 * 0.9).sin();
                    let c = if v > 0.72 {
                        mix([0.10, 0.28, 0.44], [0.62, 0.84, 0.92], if (x as f32 * 0.5 + y as f32 * 2.0).sin() > 0.75 { 0.6 } else { 0.0 })
                    } else if v > peak {
                        if v < 0.40 { [0.72, 0.76, 0.84] } else { [0.20, 0.27, 0.48] }
                    } else {
                        [0.24, 0.42, 0.54]
                    };
                    let joint = (x - l) % 6 == 5 || (y - top) % 6 == 5;
                    b.dot(x, y, tint(s.town, c).map(|c| c * if joint { 0.36 } else { 0.50 }));
                }
            }
            for i in 0..6u32 {
                let t = (time * 0.16 + hash(i)).fract();
                let x = lf + w * hash(i + 20) + (time * 0.8 + i as f32).sin() * 4.0;
                b.glow(x, ground - t * h, 6.0 + t * 7.0, [0.80, 0.86, 0.92], 0.34 * (1.0 - t));
            }
        }
        4 => {
            skyline(b, ground, h * 0.5, 120 + s.town, [0.10, 0.07, 0.12]);
            // 夜店の幌。
            for (i, x) in (l..r).step_by(19).enumerate() {
                let c: Rgb = [[0.80, 0.22, 0.22], [0.20, 0.42, 0.66], [0.80, 0.56, 0.16]][i % 3];
                let y = tf + h * 0.40;
                b.block(x as f32, y + 4.0, x as f32 + 17.0, ground, [0.20, 0.12, 0.10]);
                b.glow(x as f32 + 8.0, y + 8.0, 12.0, [1.0, 0.62, 0.30], 0.46);
                for dx in 0..18 {
                    let stripe = if dx / 3 % 2 == 0 { c } else { [0.80, 0.76, 0.70] };
                    b.block((x + dx) as f32, y, (x + dx) as f32 + 1.0, y + 4.0 + (dx % 3 % 2) as f32, stripe.map(|v| v * 0.75));
                }
            }
        }
        5 => {
            stars(b, time, 5, 180.0);
            skyline(b, ground, h * 0.42, 160 + s.town, [0.09, 0.09, 0.16]);
            b.block(lf + 5.0, tf + h * 0.20, lf + 17.0, tf + h * 0.52, [0.36, 0.38, 0.46]);
            b.block(lf + 5.0, tf + h * 0.20, lf + 7.0, tf + h * 0.52, [0.50, 0.52, 0.60]);
            for x in [lf + 6.0, lf + 15.0] {
                b.block(x, tf + h * 0.52, x + 1.0, ground, [0.28, 0.28, 0.35]);
            }
            for x in l..r {
                if x % 5 == 0 {
                    b.block(x as f32, ground - 9.0, x as f32 + 1.0, ground, [0.34, 0.36, 0.44]);
                }
                b.dot(x, ground as i32 - 9, [0.44, 0.46, 0.54]);
            }
        }
        6 => {
            // 雷の鉄塔。
            let steel = [0.34, 0.36, 0.44];
            for y in top..ground as i32 {
                for x in l..r {
                    let (u, v) = ((x - l) % 18, (y - top) % 18);
                    if u == 0 || v == 0 || u == v || u + v == 18 {
                        b.dot(x, y, steel.map(|c| c * if u == 0 { 1.0 } else { 0.62 }));
                    }
                }
            }
            let beat = (time * 0.45).fract();
            if beat < 0.10 {
                let k = (time * 0.45) as u32;
                let mut x = lf + w * (0.15 + 0.7 * hash(k));
                for y in top..ground as i32 {
                    x += (hash(k * 91 + y as u32) - 0.5) * 3.4;
                    b.glow(x, y as f32, 5.0, [0.80, 0.86, 1.0], 0.34 * (1.0 - beat * 9.0));
                    b.dot(x as i32, y, [1.0, 0.98, 0.80]);
                }
                (top..ground as i32).for_each(|y| (l..r).for_each(|x| b.light(x, y, [0.5, 0.55, 0.8], 0.18)));
            }
        }
        7 => {
            for i in 0..7u32 {
                let far = 0.4 + 0.6 * hash(i);
                let x = (hash(i + 9) * (w + 40.0) + time * 3.0 * far).rem_euclid(w + 40.0) - 20.0 + lf;
                let y = tf + h * (0.25 + 0.75 * hash(i + 30));
                let c = mix([0.36, 0.32, 0.50], [0.74, 0.68, 0.80], far);
                for (dx, dy, rr) in [(-6.0, 1.0, 3.6), (0.0, -1.5, 5.0), (6.0, 1.0, 3.8)] {
                    b.disc(x + dx * far, y + dy, rr * far, c);
                }
            }
            (0..r - l).for_each(|x| {
                let puff = 3.0 + 2.0 * (x as f32 * 0.4 + time * 0.3).sin();
                b.block(lf + x as f32, ground - puff, lf + x as f32 + 1.0, ground, [0.70, 0.66, 0.78]);
            });
        }
        8 => {
            stars(b, time, 8, 70.0);
            let (cx, cy) = (lf + w * 0.20, tf + h * 0.30);
            b.glow(cx, cy, 14.0, [0.3, 0.55, 1.0], 0.34);
            b.disc(cx, cy, 5.5, [0.26, 0.52, 0.90]);
            b.disc(cx - 1.5 + (time * 0.2).sin() * 2.0, cy - 1.0, 2.2, [0.44, 0.78, 0.46]);
            for x in l..r {
                let hill = 6.0 + 2.5 * (x as f32 * 0.09).sin() + 1.2 * (x as f32 * 0.23).sin();
                for y in (ground - hill) as i32..ground as i32 {
                    let pit = hash((x / 5) as u32 * 13 + ((y - top) / 3) as u32 * 7) < 0.16;
                    b.dot(x, y, [0.62, 0.60, 0.52].map(|v: f32| v * if pit { 0.55 } else { 0.86 }));
                }
            }
        }
        9 => {
            for y in top..ground as i32 {
                for x in l..r {
                    let fog = ((x as f32 * 0.07 + time * 0.12).sin() + (y as f32 * 0.17 - x as f32 * 0.03).sin()).max(0.0) * 0.5;
                    b.light(x, y, [0.34, 0.20, 0.70], fog * 0.46);
                }
            }
            stars(b, time, 9, 34.0);
            let (cx, cy) = (lf + w * 0.76, tf + h * 0.36);
            b.disc(cx, cy, 5.0, [0.90, 0.66, 0.42]);
            for a in 0..60 {
                let t = a as f32 / 60.0 * TAU;
                if t.sin() > -0.25 || t.cos().abs() > 0.55 {
                    b.dot((cx + t.cos() * 9.5) as i32, (cy + t.sin() * 2.6 + t.cos() * 2.0) as i32, [0.96, 0.84, 0.62]);
                }
            }
            let t = (time * 0.23).fract() * 5.0;
            if t < 1.0 {
                for d in 0..9 {
                    b.light((lf + w * t) as i32 - d * 2, (tf + h * 0.7 * t) as i32 - d, WHITE, 0.9 - d as f32 * 0.1);
                }
            }
        }
        10 => {
            for y in top..ground as i32 {
                for x in l..r {
                    let wave = (y as f32 * 0.42 + (x as f32 * 0.10 + time * 0.8).sin() * 2.4 - time * 0.9).sin();
                    let c = mix([0.42, 0.18, 0.44], [0.24, 0.26, 0.56], wave * 0.5 + 0.5);
                    b.dot(x, y, tint(s.town, c).map(|v| v * 0.95));
                }
            }
            for i in 0..8u32 {
                let t = (time * 0.09 + hash(i)).fract();
                let (x, y) = (lf + w * hash(i + 4) + (time * 0.6 + i as f32).sin() * 5.0, ground - t * h);
                let rr = 2.0 + 3.0 * hash(i + 11);
                for a in 0..18 {
                    let a = a as f32 / 18.0 * TAU;
                    b.light((x + a.cos() * rr) as i32, (y + a.sin() * rr) as i32, rainbow(hash(i) + a / TAU * 0.3), 0.6 * (1.0 - t));
                }
            }
        }
        11 => {
            // 過ぎた時を指す時計。
            for i in 0..4u32 {
                let (cx, cy) = (lf + w * (i as f32 + 0.5) / 4.0, tf + h * (0.36 + 0.16 * hash(i)));
                let rr = 6.0 + 2.5 * hash(i + 3);
                let c: Rgb = [0.26, 0.60, 0.54];
                for a in 0..44 {
                    let a = a as f32 / 44.0 * TAU;
                    b.dot((cx + a.cos() * rr) as i32, (cy + a.sin() * rr) as i32, c);
                }
                for (speed, long) in [(-1.1, 0.8), (-0.1, 0.5)] {
                    let a = time * speed * (1.0 + hash(i)) + i as f32;
                    b.line((cx, cy), (cx + a.cos() * rr * long, cy + a.sin() * rr * long), [0.80, 0.98, 0.88]);
                }
            }
        }
        12 => {
            // 上下が返った町。
            for y in top..ground as i32 {
                (l..r).for_each(|x| b.dot(x, y, mix([0.30, 0.06, 0.16], [0.10, 0.03, 0.12], (y - top) as f32 / h)));
            }
            let mut x = l;
            let mut k = 300 + s.town;
            while x < r {
                let wide = 5 + (hash(k) * 7.0) as i32;
                let high = h * (0.2 + 0.4 * hash(k + 1));
                b.block(x as f32, tf, (x + wide) as f32, tf + high, [0.05, 0.02, 0.06]);
                for wy in (0..high as i32 - 1).step_by(3) {
                    if hash(k + wy as u32) < 0.6 {
                        b.dot(x + 1 + (hash(k + 5 + wy as u32) * (wide - 2) as f32) as i32, top + wy, [1.0, 0.40, 0.42]);
                    }
                }
                (x, k) = (x + wide, k + 977);
            }
            for i in 0..20u32 {
                let t = (time * 0.2 + hash(i)).fract();
                b.light(l + (hash(i + 60) * w) as i32, (ground - t * h) as i32, [1.0, 0.5, 0.5], 0.7);
            }
        }
        _ => {
            // 宙に浮いて流れる、読めない字。
            for i in 0..22u32 {
                let x = (hash(i) * (w + 14.0) - time * (2.0 + 4.0 * hash(i + 2))).rem_euclid(w + 14.0) - 7.0 + lf;
                let y = tf + h * hash(i + 90);
                let light = 0.25 + 0.55 * hash(i + 2);
                for stroke in 0..4u32 {
                    let (a, c) = (hash(i * 9 + stroke), hash(i * 9 + stroke + 4));
                    let (from, to) = if stroke % 2 == 0 { ((0.0, a * 6.0), (5.0, a * 6.0)) } else { ((c * 5.0, 0.0), (c * 5.0, 6.0)) };
                    b.line((x + from.0, y + from.1), (x + to.0, y + to.1), [0.62, 0.64, 0.74].map(|v: f32| v * light));
                }
            }
        }
    }
}
