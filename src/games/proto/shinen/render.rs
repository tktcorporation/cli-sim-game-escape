//! 深淵潜行 — 描画 (読み取り専用)。左が海、右端が引き返す深さの目盛り。

use std::f32::consts::TAU;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use super::deep::{Beast, Gear, GAP, ZONE};
use super::logic::{Meet, Phase, State};
use super::sprite::{self, Look};
use super::{BUY, PACK, SHOP, SKIP, SKIPS};
use crate::dot_field::{dither, mix, DotField, Rgb};
use crate::games::proto::away::{short, spell};
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, QUIET, TEXT};
use crate::input::ClickState;

const HEADER: u16 = 2;
const TRAY: u16 = 3;
const SHOPS: u16 = 4;
/// 1m を何点で描くか。
const SCALE: f32 = 3.2;
/// 目盛りに使う右端の幅 (点)。
const GAUGE_W: f32 = 17.0;
const GEM: Rgb = [1.0, 0.80, 0.40];
const SAFE: Rgb = [0.34, 0.88, 0.68];
const RISKY: Rgb = [1.0, 0.74, 0.32];
const FATAL: Rgb = [0.95, 0.26, 0.24];

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 56);
    let below = TRAY + SHOPS + 1;
    header(s, f, area);
    if area.height < HEADER + below + 6 {
        crate::dot_field::hide();
        return None;
    }
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - below);
    let (dots, mark) = compose(s, field);
    dots.present(f, field);
    marker(s, f, field, mark);
    notices(s, f, field);
    let foot = field.y + field.height;
    tray(s, f, Rect::new(area.x, foot, area.width, TRAY), cs);
    shop(s, f, Rect::new(area.x, foot + TRAY, area.width, SHOPS), cs);
    ui::skip_bar(f, Rect::new(area.x, foot + TRAY + SHOPS, area.width, 1), cs, SKIP, &SKIPS.map(spell));
    Some(field)
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    ui::text(f, ui::row(area, 1), Line::from(ui::bold(format!(" ▼{:.0}m", s.deepest), TEXT)), Alignment::Left);
    ui::text(f, ui::row(area, 0), Line::from(ui::bold(format!("◆ {} ", short(s.shown)), GOLD)), Alignment::Right);
    if s.bag > 0.0 {
        ui::text(f, ui::row(area, 1), Line::from(ui::span(format!("+{} ", short(s.bag)), GOLD)), Alignment::Right);
    }
}

/// 見つけた装備。枠の色で、持って行く物が分かる。
fn tray(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    for (g, (rect, i)) in Gear::ALL.into_iter().zip(ui::split(area, 6).into_iter().zip(0..)) {
        let tone = ui::color(g.color());
        let (name, edge) = match (s.found[g as usize], s.plan.contains(&g)) {
            (false, _) => (ui::span("?", FAINT), FAINT),
            (_, true) => (ui::bold(g.name(), tone), tone),
            _ => (ui::span(g.name(), QUIET), FAINT),
        };
        ui::button(f, rect, cs, PACK + i, edge, vec![Line::from(name)]);
    }
}

fn shop(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    for (what, (rect, i)) in SHOP.into_iter().zip(ui::split(area, SHOP.len() as u16).into_iter().zip(0..)) {
        let (name, level, tone) = match what {
            super::logic::Buy::Body => ("体", s.body, TEXT),
            super::logic::Buy::Slot(k) => match s.plan.get(k) {
                Some(&g) => (g.name(), s.level[g as usize], ui::color(g.color())),
                None => ("", 0, FAINT),
            },
        };
        let (title, price, edge) = match s.cost(what) {
            Some(c) if c <= s.shown => (ui::bold(format!("{name}{}", level + 1), tone), ui::span(format!("◆{}", short(c)), GOLD), GOLD),
            Some(c) => (ui::span(format!("{name}{}", level + 1), QUIET), ui::span(format!("◆{}", short(c)), QUIET), FAINT),
            None => (ui::span("", FAINT), ui::span("", FAINT), FAINT),
        };
        ui::button(f, rect, cs, BUY + i, edge, vec![Line::from(title), Line::from(price)]);
    }
}

/// 引き返す深さ。目盛りの印のすぐ左に数字を置く。
fn marker(s: &State, f: &mut Frame, field: Rect, y: f32) {
    let row = ((y * field.height as f32) as u16).min(field.height - 1);
    let gauge = (field.width as f32 * GAUGE_W / (field.width as f32 * 3.0)).ceil() as u16;
    let text = format!("{:.0}m", s.turn);
    let wide = (text.len() as u16 + 1).min(field.width);
    let x = field.x + field.width.saturating_sub(gauge + wide);
    let tone = if s.holding() { TEXT } else { ui::color(risk(s.peril(&s.plan, s.turn))) };
    ui::text(f, Rect::new(x, field.y + row, wide, 1), Line::from(ui::bold(text, tone)), Alignment::Left);
}

fn notices(s: &State, f: &mut Frame, field: Rect) {
    if let Some(h) = &s.haul {
        ui::label(f, field, 0, Line::from(ui::span(format!("{}ぶり", spell(h.secs)), QUIET)));
        let counted = h.coins * ((h.age / 8 * 8) as f64 / 72.0).min(1.0);
        ui::label(f, field, 1, Line::from(ui::bold(format!("◆ +{}", short(counted)), GOLD)));
        if h.lost > 0 {
            ui::label(f, field, 2, Line::from(ui::span(format!("{}回潜って {}回沈んだ", h.dives, h.lost), ALERT)));
        }
    } else if let Some((g, _)) = s.news {
        ui::label(f, field, 1, Line::from(ui::bold(format!("{} を拾った", g.name()), ui::color(g.color()))));
    } else if !s.steered && s.time > 3.0 {
        ui::label(f, field, 0, Line::from(ui::bold("どこで引き返す？", TEXT)));
    }
}

/// 痛みの見込みを、無事・賭け・沈む の色にする。
fn risk(peril: f32) -> Rgb {
    match peril {
        p if p < 0.55 => SAFE,
        p if p < 0.85 => mix(SAFE, RISKY, (p - 0.55) / 0.30),
        p => mix(RISKY, FATAL, ((p - 0.85) / 0.30).min(1.0)),
    }
}

fn hash(k: u32) -> f32 {
    let mut v = k.wrapping_mul(0x9E37_79B9) ^ 0x51ED;
    v ^= v >> 15;
    v = v.wrapping_mul(0x85EB_CA6B);
    v ^= v >> 13;
    (v & 0xFFFF) as f32 / 65_536.0
}

/// なめらかにつながる1次元の揺らぎ (0..1)。
fn wander(x: f32, salt: u32) -> f32 {
    let (i, t) = (x.floor(), x - x.floor());
    let t = t * t * (3.0 - 2.0 * t);
    let at = |k: f32| hash((k as i32 as u32).wrapping_mul(31).wrapping_add(salt));
    at(i) * (1.0 - t) + at(i + 1.0) * t
}

/// 水の色。棲む物が替わる所で、色も移る。
fn water(depth: f32) -> Rgb {
    const TINTS: [Rgb; 4] = [[0.05, 0.24, 0.34], [0.20, 0.09, 0.32], [0.05, 0.09, 0.22], [0.24, 0.06, 0.12]];
    let tint = |d: f32| TINTS[Beast::at(d) as usize];
    let edge = (depth / ZONE).fract();
    let t = ((edge - 0.88) / 0.12).clamp(0.0, 1.0);
    let c = mix(tint(depth), tint(depth + ZONE), t);
    // 海面の近くは空の光が届く。
    mix(c, [0.10, 0.40, 0.50], (1.0 - depth.max(0.0) / 60.0).max(0.0) * 0.7)
}

struct View {
    /// 海を描く幅。
    w: f32,
    h: f32,
    /// 画面の上端の深さ (m)。
    top: f32,
}

impl View {
    fn y(&self, depth: f32) -> f32 {
        (depth - self.top) * SCALE
    }

    fn sees(&self, depth: f32) -> bool {
        (-8.0..self.h + 8.0).contains(&self.y(depth))
    }

    /// `i` 番目の出会いの横の位置。潜る人は、ここを順になぞって泳ぐ。
    fn spot(&self, s: &State, i: u32) -> f32 {
        self.w * (0.26 + 0.48 * hash(i ^ s.seed.rotate_left(7)))
    }

    fn path(&self, s: &State, depth: f32) -> f32 {
        let i = (depth / GAP).max(0.0);
        let t = i.fract();
        let t = t * t * (3.0 - 2.0 * t);
        let at = |k: u32| if k == 0 { self.w * 0.5 } else { self.spot(s, k) };
        at(i as u32) * (1.0 - t) + at(i as u32 + 1) * t
    }
}

fn compose(s: &State, area: Rect) -> (DotField, f32) {
    let mut d = DotField::for_area(area);
    let (w, h) = (d.width() as f32, d.height() as f32);
    let time = s.clock as f32 / 60.0;
    let depth = s.seen_depth();
    let lean = if s.phase == Phase::Up { 0.58 } else { 0.40 };
    let v = View { w: w - GAUGE_W, h, top: (depth - h * lean / SCALE).max(-15.0) };
    let shake = s.hurt * s.hurt * 2.4 * (time * 59.0).sin();
    let me = (v.path(s, depth) + shake, v.y(depth));
    sea(s, &mut d, &v, me, time);
    if v.top < 0.0 {
        surface(s, &mut d, &v, time);
    }
    rope(s, &mut d, &v, me);
    things(s, &mut d, &v, time);
    marks(s, &mut d, &v);
    diver(s, &mut d, &v, me, time);
    gauge(s, &mut d, w, h, time);
    (d, s.gauge_y(s.turn))
}

/// 水と、両側の岩。明かりの届く所だけ、岩肌が見える。
fn sea(s: &State, d: &mut DotField, v: &View, me: (f32, f32), time: f32) {
    let reach = if s.worn.contains(&Gear::Lamp) { 46.0 } else { 34.0 };
    for y in 0..v.h as i32 {
        let depth = v.top + y as f32 / SCALE;
        if depth < 0.0 {
            continue;
        }
        let tone = water(depth);
        let left = v.w * (0.05 + 0.13 * wander(depth / 9.0, 11) + 0.05 * wander(depth / 2.6, 12));
        let right = v.w * (1.0 - 0.04 - 0.13 * wander(depth / 8.0, 21) - 0.05 * wander(depth / 2.3, 22));
        let dim = (1.0 - depth / 900.0).max(0.45);
        for x in 0..v.w as i32 {
            let fx = x as f32;
            let near = (1.0 - ((fx - me.0).hypot(y as f32 - me.1) / reach)).max(0.0);
            let inside = (left - fx).max(fx - right);
            if inside > 0.0 {
                let world = (depth * SCALE) as i32;
                let grain = dither(x, world);
                let edge = (1.0 - inside / 5.0).max(0.0);
                let c = 0.20 + 0.30 * grain + 0.50 * edge + near * 1.7;
                d.set(x, y, mix(tone, [0.40, 0.42, 0.48], 0.32).map(|t| t * c));
            } else {
                let wave = 0.10 * (depth * 0.35 + fx * 0.06 + time * 0.5).sin();
                d.set(x, y, tone.map(|t| t * (0.40 * dim + wave * 0.5 + near * near * 1.1)));
            }
        }
    }
    // 漂う粒。奥ほどゆっくり動く。
    for k in 0..70u32 {
        let far = 0.45 + 0.55 * hash(k + 900);
        let x = (hash(k) * v.w + (time * 0.4 + k as f32).sin() * 3.0) as i32;
        let y = (hash(k + 400) * v.h - v.top * SCALE * far + time * 1.6).rem_euclid(v.h);
        if v.top + y / SCALE > 1.0 {
            d.add(x, y as i32, [0.50, 0.66, 0.76], 0.42 * far);
        }
    }
}

fn surface(s: &State, d: &mut DotField, v: &View, time: f32) {
    let line = v.y(0.0);
    for k in 0..26u32 {
        let y = hash(k + 60) * (line - 4.0);
        d.add((hash(k + 30) * v.w) as i32, y as i32, [0.72, 0.80, 0.96], 0.35 + 0.3 * (time + k as f32 * 2.0).sin());
    }
    d.glow(v.w * 0.80, line - 34.0, 13.0, [0.80, 0.86, 1.0], 0.35);
    for y in -5i32..=5 {
        for x in -5i32..=5 {
            if x * x + y * y <= 26 && (x + 3).pow(2) + (y + 1).pow(2) > 18 {
                d.set((v.w * 0.80) as i32 + x, (line - 34.0) as i32 + y, [0.94, 0.93, 0.80]);
            }
        }
    }
    let swell = |x: f32| (x * 0.16 + time * 1.4).sin() * 1.3 + (x * 0.07 - time * 0.8).sin();
    for x in 0..v.w as i32 {
        let y = line + swell(x as f32);
        d.set(x, y as i32, [0.52, 0.86, 0.92]);
        d.add(x, y as i32 + 1, [0.30, 0.62, 0.72], 0.8);
    }
    // 船。灯りをともして待っている。
    let (bx, by) = (v.w * 0.5, line + swell(v.w * 0.5) - 3.0);
    let wood: Rgb = [0.72, 0.46, 0.28];
    for (row, half) in [(0, 13), (1, 13), (2, 12), (3, 10), (4, 7)] {
        for x in -half..=half {
            d.set(bx as i32 + x, by as i32 + row, wood.map(|c| c * (1.0 - row as f32 * 0.13)));
        }
    }
    for y in 1..=13 {
        d.set(bx as i32 - 6, by as i32 - y, [0.62, 0.42, 0.28]);
    }
    for x in 0..7 {
        for y in 0..5 {
            d.set(bx as i32 + 2 + x, by as i32 - 1 - y, [0.86, 0.80, 0.68].map(|c: f32| c * (0.62 + 0.06 * x as f32)));
        }
    }
    let warm = 0.8 + 0.2 * (time * 3.1).sin() + s.cheer;
    d.glow(bx - 6.0, by - 14.0, 12.0 + s.cheer * 10.0, GEM, 0.55 * warm);
    d.set(bx as i32 - 6, by as i32 - 14, [1.0, 0.94, 0.76]);
    if s.cheer > 0.0 {
        for k in 0..18 {
            let a = k as f32 / 18.0 * TAU;
            let r = (1.0 - s.cheer) * 22.0;
            d.add((bx + a.cos() * r) as i32, (by - 6.0 + a.sin() * r * 0.7) as i32, GEM, s.cheer);
        }
    }
}

/// 船とつながる命綱。通ってきた道が分かる。
fn rope(s: &State, d: &mut DotField, v: &View, me: (f32, f32)) {
    let end = me.1 as i32 - 4;
    for y in (v.y(0.0) as i32).max(0)..end.min(v.h as i32) {
        let depth = v.top + y as f32 / SCALE;
        // 綱は、泳いだ道よりなだらかに張る。
        let x = v.path(s, depth) * 0.55 + v.w * 0.225;
        let pull = (1.0 - (end - y) as f32 / 26.0).max(0.0);
        let x = x * (1.0 - pull * pull) + me.0 * pull * pull;
        if y % 3 != 0 {
            d.add(x as i32, y, [0.86, 0.74, 0.52], 0.42);
        }
    }
}

/// この先で待っている物。通り過ぎた物は、もう無い。
fn things(s: &State, d: &mut DotField, v: &View, time: f32) {
    let up = matches!(s.phase, Phase::Up | Phase::Lost(_));
    let first = ((v.top - 3.0).max(0.0) / GAP) as u32;
    let last = ((v.top + v.h / SCALE + 3.0) / GAP) as u32;
    for i in first.max(1)..=last {
        let depth = i as f32 * GAP;
        if (up && depth >= s.depth - 0.1) || (!up && s.phase == Phase::Down && depth <= s.depth + 0.1) {
            continue;
        }
        let (x, y) = (v.spot(s, i), v.y(depth));
        let sway = (time * 1.6 + i as f32 * 1.3).sin();
        match s.meet(i, up) {
            Meet::Beast(b) => {
                let right = v.path(s, s.depth) > x;
                let look = Look { color: b.color(), light: 0.82, mirrored: !right, flipped: false };
                d.glow(x, y, 11.0, b.color(), 0.20);
                sprite::draw(d, sprite::beast(b, (time * 3.0 + i as f32) as usize), x + sway * 3.0, y + sway * 0.8, look);
            }
            Meet::Treasure => {
                let beat = 0.80 + 0.20 * (time * 2.6 + i as f32).sin();
                d.glow(x, y, 9.0, GEM, 0.38 * beat);
                sprite::draw(d, sprite::TREASURES[i as usize % 3], x, y, Look { color: GEM, light: beat, mirrored: false, flipped: false });
            }
            Meet::Nothing => {}
        }
    }
    for g in Gear::ALL {
        if !s.found[g as usize] && v.sees(g.lies_at()) {
            let (x, y) = (v.path(s, (g.lies_at() / GAP).round() * GAP) + 9.0, v.y(g.lies_at()));
            d.glow(x, y, 15.0 + (time * 2.0).sin() * 2.0, g.color(), 0.7);
            sprite::draw(d, sprite::gear(g), x, y, Look { color: g.color(), light: 1.0, mirrored: false, flipped: false });
        }
    }
    if let Some((at, _)) = s.sunk.filter(|b| v.sees(b.0)) {
        let (x, y) = (v.path(s, at) - 8.0, v.y(at));
        d.glow(x, y, 14.0, GEM, 0.55);
        sprite::draw(d, sprite::BAG, x, y + (time * 1.4).sin(), Look { color: GEM, light: 1.0, mirrored: false, flipped: false });
    }
}

fn marks(s: &State, d: &mut DotField, v: &View) {
    for m in &s.marks {
        let i = (m.depth / GAP).round() as u32;
        let (x, y) = (v.spot(s, i), v.y(m.depth));
        let fade = (1.0 - m.age / 0.8).max(0.0);
        match m.what {
            Meet::Treasure => {
                for k in 0..10 {
                    let a = k as f32 * TAU / 10.0;
                    let r = 3.0 + m.age * 16.0;
                    d.add((x + a.cos() * r) as i32, (y + a.sin() * r) as i32, GEM, fade * 1.2);
                }
            }
            Meet::Beast(b) => {
                // 効く装備なら弾かれた輪、無ければ赤い傷。
                let c = if m.guarded { b.color() } else { FATAL };
                let n = if m.guarded { 26 } else { 14 };
                for k in 0..n {
                    let a = k as f32 * TAU / n as f32;
                    let r = if m.guarded { 5.0 + m.age * 9.0 } else { 2.0 + m.age * (12.0 + 14.0 * hash(k + i)) };
                    d.add((x + a.cos() * r) as i32, (y + a.sin() * r) as i32, c, fade);
                }
                let off = (1.0 - fade) * 14.0;
                sprite::draw(d, sprite::beast(b, 0), x + off, y, Look { color: b.color(), light: fade * 0.8, mirrored: false, flipped: false });
            }
            Meet::Nothing => {}
        }
    }
}

fn diver(s: &State, d: &mut DotField, v: &View, me: (f32, f32), time: f32) {
    if let Phase::Ready(_) = s.phase {
        // 船の上で待つ。
        sprite::draw(d, sprite::DIVER[0], v.w * 0.5 - 1.0, v.y(0.0) - 9.0, Look { color: [0.96, 0.62, 0.34], light: 1.0, mirrored: false, flipped: true });
        return;
    }
    let lost = matches!(s.phase, Phase::Lost(_));
    let (x, y) = me;
    let lamp = s.worn.contains(&Gear::Lamp);
    let light = if lost { 0.10 } else if lamp { 0.62 } else { 0.42 };
    d.glow(x, y + if s.phase == Phase::Down { 5.0 } else { -5.0 }, if lamp { 30.0 } else { 21.0 }, [0.96, 0.92, 0.74], light);
    for k in 0..7 {
        let t = (time * 0.8 + k as f32 * 0.37).fract();
        let bx = x + (time * 3.0 + k as f32 * 2.1).sin() * 2.5;
        d.add(bx as i32, (y - 4.0 - t * 24.0) as i32, [0.70, 0.90, 1.0], (1.0 - t) * 0.8);
    }
    let kick = (time * if s.phase == Phase::Up { 7.0 } else { 4.0 }) as usize % 2;
    let color = if lost { [0.42, 0.40, 0.44] } else { mix([0.96, 0.62, 0.34], FATAL, s.hurt * 0.8) };
    sprite::draw(d, sprite::DIVER[kick], x, y, Look { color, light: 1.0, mirrored: false, flipped: s.phase != Phase::Down });
    if s.bag > 0.0 {
        sprite::draw(d, sprite::BAG, x + 6.0, y, Look { color: GEM, light: 0.95, mirrored: false, flipped: false });
    }
    // 残りの命。
    let rest = s.hp / s.max_hp();
    let c = if rest > 0.5 { SAFE } else if rest > 0.25 { RISKY } else { FATAL };
    for k in 0..15 {
        let on = (k as f32) < rest * 15.0;
        for row in 0..2 {
            d.set(x as i32 - 7 + k, y as i32 - 11 + row, if on { c } else { [0.16, 0.17, 0.20] });
        }
    }
}

fn gauge(s: &State, d: &mut DotField, w: f32, h: f32, time: f32) {
    let left = (w - GAUGE_W) as i32;
    let y_of = |depth: f32| s.gauge_y(depth) * h;
    for y in 0..h as i32 {
        for x in left..w as i32 {
            d.set(x, y, [0.030, 0.036, 0.050]);
        }
    }
    let (top, end) = (y_of(0.0) as i32, y_of(s.floor()) as i32);
    let perils = s.perils(&s.plan, s.floor());
    let turn = y_of(s.turn);
    let depth_at = |y: i32| (y - top) as f32 / (end - top).max(1) as f32 * s.floor();
    for y in top..=end {
        let depth = depth_at(y);
        let i = (depth / GAP) as usize;
        let at = |k: usize| if k == 0 { 0.0 } else { perils[(k - 1).min(perils.len() - 1)] };
        let p = at(i) + (at(i + 1) - at(i)) * (depth / GAP).fract();
        let on = y as f32 <= turn;
        let c = risk(p).map(|c| c * if on { 1.0 } else { 0.34 });
        for x in 5..10 {
            d.set(left + x, y, c);
        }
        // 棲む物の色。支度と見比べられるよう、同じ色を使う。
        let home = Beast::at(depth);
        for x in 11..13 {
            d.set(left + x, y, home.color().map(|c| c * if s.plan.contains(&home.counter()) { 0.95 } else { 0.30 }));
        }
    }
    if let Some(g) = Gear::ALL.into_iter().filter(|&g| !s.found[g as usize] && g.lies_at() < s.floor()).min_by(|a, b| a.lies_at().total_cmp(&b.lies_at())) {
        d.glow(left as f32 + 12.0, y_of(g.lies_at()), 6.0 + (time * 3.0).sin(), GEM, 0.9);
    }
    if let Some((at, _)) = s.sunk {
        d.glow(left as f32 + 7.0, y_of(at), 5.0, GEM, 1.0);
        d.set(left + 7, y_of(at) as i32, [1.0; 3]);
    }
    // 今いる所。
    let y = y_of(s.seen_depth()) as i32;
    for x in 4..11 {
        d.set(left + x, y, [1.0, 0.98, 0.92]);
    }
    // 引き返す印。つまめる大きさにする。
    let ty = turn as i32;
    let nudge = if s.steered { 0 } else { ((time * 3.0).sin() * 1.6) as i32 };
    let tone = if s.holding() { [1.0, 1.0, 1.0] } else { [0.98, 0.90, 0.72] };
    for row in -4i32..=4 {
        for x in 0..(6 - row.abs()) {
            d.set(left + x - 1 + nudge, ty + row, tone);
        }
    }
    for x in 5..14 {
        d.set(left + x, ty, tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::{backend::TestBackend, Terminal};

    fn draw(s: &State, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| {
            render(s, f, f.area(), &mut ClickState::new());
        })
        .unwrap();
        crate::tui_inspect::buffer_text(t.backend().buffer())
    }

    #[test]
    fn every_moment_draws_at_any_size() {
        let mut s = State::new(4);
        s.found = [true; 6];
        s.sunk = Some((20.0, 5.0));
        for step in 0..9_000 {
            s.step(Default::default());
            if step > 4_000 && s.lost == 0 {
                (s.hp, s.turn) = (s.hp.min(0.1), 60.0);
            }
            if step % 90 == 0 {
                for (w, h) in [(24, 16), (33, 38), (65, 47), (163, 49)] {
                    draw(&s, w, h);
                }
            }
        }
        assert!(s.lost > 0);
    }

    #[test]
    fn the_turning_depth_is_written_beside_its_mark() {
        let mut s = State::new(4);
        s.turn = 44.0;
        assert!(draw(&s, 33, 38).contains("44m"));
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_shinen() {
        let mut s = State::new(4);
        for _ in 0..4 {
            (0..170).for_each(|_| s.step(Default::default()));
            eprintln!("{}\n", draw(&s, 33, 38));
        }
    }
}
