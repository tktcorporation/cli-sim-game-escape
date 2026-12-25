//! 星環 — 描画 (読み取り専用)。

use std::f32::consts::TAU;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use super::logic::{turn, Buy, Gun, State, ARRIVE, RING, SOCKETS};
use super::planet::{Dot, Planet};
use super::BUY;
use crate::dot_field::{self, mix, DotField, Rgb};
use crate::games::kit::away::{short, spell};
use crate::games::kit::ui::{self, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

const HEADER: u16 = 2;
const FOOTER: u16 = 4;
/// 縮めた環と、次の星の候補が読める広さ。横向きの電話では足りない。
const MIN_ROWS: u16 = 17;
const MIN_COLS: u16 = 24;
/// 候補の星を描く縮尺。
const SMALL: f32 = 0.36;
const LIGHT: Rgb = [0.56, 0.94, 1.0];
const FIRE: Rgb = [1.0, 0.62, 0.28];

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 56);
    if area.height < HEADER + MIN_ROWS + FOOTER || area.width < MIN_COLS {
        dot_field::hide();
        ui::text(f, ui::row(area, area.height / 2), Line::from(ui::bold("縦に長い画面で", TEXT)), Alignment::Center);
        return None;
    }
    header(s, f, area);
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - FOOTER);
    compose(s, field).present(f, field);
    waits(s, f, field);
    notices(s, f, field);
    shop(s, f, Rect::new(area.x, field.y + field.height, area.width, FOOTER), cs);
    Some(field)
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let mut sky = vec![ui::bold(format!(" ★{}", s.stars.len()), TEXT)];
    if let Some(kind) = s.next_kind() {
        let [shell, ..] = kind.colors();
        sky.push(ui::span(" / ", FAINT));
        sky.push(ui::bold(format!("? {}", kind.opens_at()), ui::color(shell.map(|c| c * 1.25))));
    }
    ui::text(f, ui::row(area, 1), Line::from(sky), Alignment::Left);
    ui::text(f, ui::row(area, 0), Line::from(ui::bold(format!("◆ {} ", short(s.shown)), GOLD)), Alignment::Right);
    ui::text(f, ui::row(area, 1), Line::from(ui::span(format!("+{}/秒 ", short(s.rate)), QUIET)), Alignment::Right);
}

/// 候補の星の下に、割れるまでのおよその長さを置く。
fn waits(s: &State, f: &mut Frame, field: Rect) {
    let y = field.height - 1;
    for (k, planet) in s.next.iter().enumerate() {
        let x = (s.slot(k).0 / s.view.get().0 * field.width as f32) as u16;
        let wide = 8.min(field.width);
        let left = x.saturating_sub(wide / 2).min(field.width - wide);
        let tone = if k == s.picked { TEXT } else { QUIET };
        ui::text(f, Rect::new(field.x + left, field.y + y, wide, 1), Line::from(ui::span(spell(s.eta(planet)), tone)), Alignment::Center);
    }
}

fn shop(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let (beam, bomb) = s.planet.of.kind.weakness();
    let fit = |mine: f32, other: f32| if mine > other { "▲" } else { "" };
    let rows = [
        (Buy::Beam, format!("光線{}{}", s.count(Gun::Beam), fit(beam, bomb)), LIGHT),
        (Buy::Bomb, format!("爆弾{}{}", s.count(Gun::Bomb), fit(bomb, beam)), FIRE),
        (Buy::Power, format!("威力{}", s.power + 1), [0.96, 0.92, 0.84]),
    ];
    for ((what, name, tone), (rect, i)) in rows.into_iter().zip(ui::split(area, 3).into_iter().zip(0..)) {
        let cost = s.cost(what);
        let can = cost.is_some_and(|c| c <= s.shown);
        let price = match cost {
            None => ui::span("━", FAINT),
            Some(0.0) => ui::span("⇄", GOOD),
            Some(c) => ui::span(format!("◆{}", short(c)), if can { GOLD } else { QUIET }),
        };
        let edge = if can && cost != Some(0.0) { GOLD } else { FAINT };
        ui::button(f, rect, cs, BUY + i, edge, vec![Line::from(ui::bold(name, ui::color(tone.map(|c| c * if can || cost.is_none() { 1.0 } else { 0.62 })))), Line::from(price)]);
    }
}

fn notices(s: &State, f: &mut Frame, field: Rect) {
    if let Some(h) = &s.haul {
        ui::label(f, field, 0, Line::from(ui::span(format!("{}ぶり", spell(h.secs)), QUIET)));
        let counted = h.coins * ((h.age / 8 * 8) as f64 / 72.0).min(1.0);
        ui::label(f, field, 1, Line::from(ui::bold(format!("◆ +{}", short(counted)), GOLD)));
        if h.stars > 0 {
            ui::label(f, field, 2, Line::from(ui::bold(format!("★ +{}", h.stars), TEXT)));
        }
    } else if !s.aimed && s.time > 4.0 && s.arrive <= 0.0 {
        ui::label(f, field, 0, Line::from(ui::bold("押して狙う", TEXT)));
    }
}

/// 星の中心を原点にして描く面。
struct Scene {
    field: DotField,
    c: (f32, f32),
    /// 環ごとの縮み。
    z: f32,
}

impl Scene {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.c.0 + x * self.z, self.c.1 + y * self.z)
    }

    fn dot(&mut self, x: f32, y: f32, c: Rgb) {
        let (x, y) = self.at(x, y);
        self.field.set(x.round() as i32, y.round() as i32, c);
    }

    fn add(&mut self, x: f32, y: f32, c: Rgb, a: f32) {
        let (x, y) = self.at(x, y);
        self.field.add(x.round() as i32, y.round() as i32, c, a);
    }

    fn glow(&mut self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        let (x, y) = self.at(x, y);
        self.field.glow(x, y, r * self.z, c, a);
    }
}

fn compose(s: &State, area: Rect) -> DotField {
    let field = DotField::for_area(area);
    let (w, h) = (field.width() as f32, field.height() as f32);
    s.view.set((w, h));
    let time = s.clock as f32 / 60.0;
    let (cx, cy) = s.center();
    let shake = (s.quake * s.quake * 3.0 * (time * 61.0).sin(), s.quake * s.quake * 3.0 * (time * 47.0).cos());
    let mut scene = Scene { field, c: (cx + shake.0, cy + shake.1), z: s.zoom() };
    night(s, &mut scene, w, h, time);
    ring(s, &mut scene, time);
    // 着くまでの間は、下の候補の場所から大きくなりながら上がってくる。
    let t = 1.0 - (s.arrive / ARRIVE).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let from = s.slot(s.came);
    let z = scene.z;
    let at = ((from.0 - cx) / z * (1.0 - t), (from.1 - cy) / z * (1.0 - t));
    planet(&mut scene, &s.planet, at, s.squeeze() * SMALL / z * (1.0 - t) + t, s.spin(), time);
    if s.arrive <= 0.0 {
        aim(s, &mut scene, time);
    }
    guns(s, &mut scene, time);
    for c in &s.chips {
        scene.dot(c.x, c.y, c.color.map(|v| v * (0.35 + c.life.min(1.0) * 0.85)));
    }
    for &(x, y, a) in &s.booms {
        scene.glow(x, y, 9.0, [1.0, 0.74, 0.42], a * 1.3);
    }
    if s.flash > 0.0 {
        let r = (1.0 - s.flash) * 62.0;
        let tone = s.stars.last().map_or(LIGHT, |x| x.kind.colors()[3]);
        for k in 0..260 {
            let a = k as f32 / 260.0 * TAU;
            for d in 0..3 {
                scene.add(a.cos() * (r - d as f32), a.sin() * (r - d as f32), tone, s.flash * (0.9 - d as f32 * 0.25));
            }
        }
        scene.glow(0.0, 0.0, 46.0, tone, s.flash * s.flash * 1.6);
    }
    choices(s, &mut scene, w, h, time);
    scene.field
}

/// 夜空。割った星が、その色と大きさで残る。
fn night(s: &State, scene: &mut Scene, w: f32, h: f32, time: f32) {
    let hash = |k: u32| {
        let mut v = k.wrapping_mul(0x9E37_79B9) ^ 0x51ED;
        v ^= v >> 15;
        v = v.wrapping_mul(0x85EB_CA6B);
        v ^ (v >> 13)
    };
    let spot = |k: u32| ((hash(k) % 1009) as f32 / 1009.0 * w, (hash(k ^ 0xA5A5) % 1013) as f32 / 1013.0 * h);
    for k in 0..46 {
        let (x, y) = spot(k + 7_000);
        scene.field.add(x as i32, y as i32, [0.34, 0.40, 0.56], 0.35 + 0.25 * (time * 0.7 + k as f32).sin());
    }
    for (k, star) in s.stars.recent() {
        let (x, y) = spot(k as u32);
        let tone = star.kind.colors()[3];
        let beat = 0.72 + 0.28 * (time * 1.3 + k as f32 * 1.7).sin();
        scene.field.add(x as i32, y as i32, tone, beat);
        if star.size > 0 {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                scene.field.add(x as i32 + dx, y as i32 + dy, tone, beat * 0.4 * star.size as f32);
            }
            scene.field.glow(x, y, 3.0 + star.size as f32 * 2.0, tone, 0.16 * beat);
        }
    }
}

fn ring(s: &State, scene: &mut Scene, time: f32) {
    let caught = s.chips.iter().filter(|c| c.drawn && c.x.hypot(c.y) > RING - 6.0).count() as f32;
    let lit = 0.20 + (caught * 0.02).min(0.25);
    for k in 0..276 {
        let a = k as f32 / 276.0 * TAU;
        let run = 0.5 + 0.5 * (a * 3.0 - time * 1.6).sin();
        scene.add(a.cos() * RING, a.sin() * RING, [0.46, 0.62, 0.86], lit * (0.55 + 0.45 * run));
    }
}

fn planet(scene: &mut Scene, p: &Planet, at: (f32, f32), scale: f32, spin: f32, time: f32) {
    let r = p.radius as f32;
    let (cx, cy) = scene.at(at.0, at.1);
    let whole = scale;
    let scale = scale * scene.z;
    let reach = (r * scale).ceil() as i32;
    let colors = p.of.kind.colors();
    let hurt = 1.0 - (p.core / p.core_max) as f32;
    let beat = 0.5 + 0.5 * (time * (2.0 + hurt * 9.0)).sin();
    let core = mix(colors[3], [1.0; 3], 0.25 + 0.55 * hurt * beat);
    let (sin, cos) = (-spin).sin_cos();
    for sy in -reach..=reach {
        for sx in -reach..=reach {
            let (x, y) = (sx as f32 / scale, sy as f32 / scale);
            let d = x.hypot(y);
            if d > r + 0.5 {
                continue;
            }
            let (lx, ly) = (x * cos - y * sin, x * sin + y * cos);
            let Some(i) = p.index(lx.round() as i32, ly.round() as i32) else { continue };
            // 光は左上から。縁ほど暗く落として丸みを出す。
            let sun = 0.62 + 0.46 * (-(x + y) / r * 0.72) - (d / r).powi(4) * 0.18;
            let c = match p.dots[i] {
                Dot::Empty if d > r * 0.90 => continue,
                Dot::Empty => colors[1].map(|c| c * 0.16),
                Dot::Core => core,
                dot => {
                    let grain = p.grain[i];
                    let base = colors[match dot { Dot::Deep => 1, Dot::Ore => 2, _ => 0 }];
                    let wide = (p.radius * 2 + 1) as usize;
                    let cut = whole > 0.9 && [i + 1, i.wrapping_sub(1), i + wide, i.wrapping_sub(wide)].iter().any(|&j| p.dots.get(j).is_none_or(|&d| d == Dot::Empty));
                    let shine = if dot == Dot::Ore { 0.86 + 0.22 * (time * 2.2 + lx * 0.9 + ly * 1.3).sin() } else { grain * sun };
                    base.map(|c| c * shine * if cut { 1.32 } else { 1.0 })
                }
            };
            scene.field.set((cx + sx as f32).round() as i32, (cy + sy as f32).round() as i32, c);
        }
    }
    scene.glow(at.0, at.1, r * whole * 0.75, colors[3], 0.16 + 0.20 * hurt + 0.06 * beat);
}

fn aim(s: &State, scene: &mut Scene, time: f32) {
    let mark = |scene: &mut Scene, (x, y): (f32, f32), c: Rgb, r: f32| {
        for k in 0..4 {
            let a = k as f32 * TAU / 4.0 + time * 0.9;
            for i in -2..=2 {
                let b = a + i as f32 * 0.16;
                scene.dot(x + b.cos() * r, y + b.sin() * r, c);
            }
        }
    };
    if let Some(p) = s.aim {
        mark(scene, s.to_screen(p), [1.0, 0.96, 0.86], 5.0 + (time * 5.0).sin() * 0.6);
    } else if !s.aimed && s.time > 4.0 {
        // はじめだけ、宝石のほうへ指を誘う。
        let gem = (0..s.planet.dots.len()).filter(|&i| s.planet.dots[i] == Dot::Ore).map(|i| s.planet.at(i)).max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
        if let Some(p) = gem {
            let wave = (time * 0.9).fract();
            mark(scene, s.to_screen(p), [1.0, 0.92, 0.62].map(|c| c * (1.0 - wave * 0.7)), 3.0 + wave * 8.0);
        }
    }
}

fn guns(s: &State, scene: &mut Scene, time: f32) {
    for (k, gun) in s.guns.iter().enumerate() {
        let (x, y) = s.gun_at(k);
        if let Some(hit) = s.sparks[k] {
            let (dx, dy) = (hit.0 - x, hit.1 - y);
            let n = dx.hypot(dy).max(1.0);
            let flicker = 0.85 + 0.15 * (time * 40.0 + k as f32 * 2.0).sin();
            for i in 3..=n as i32 {
                let t = i as f32 / n;
                scene.add(x + dx * t, y + dy * t, LIGHT, flicker);
                for side in [-1.0, 1.0] {
                    scene.add(x + dx * t - dy / n * side, y + dy * t + dx / n * side, LIGHT, 0.22);
                }
            }
            scene.glow(hit.0, hit.1, 6.5 + (time * 23.0 + k as f32).sin(), LIGHT, 0.95);
        }
        body(scene, *gun, x, y);
    }
    for b in &s.shells {
        let v = b.vx.hypot(b.vy).max(0.1);
        for i in 0..5 {
            scene.add(b.x - b.vx / v * i as f32, b.y - b.vy / v * i as f32, FIRE, 1.0 - i as f32 * 0.2);
        }
        scene.dot(b.x, b.y, [1.0, 0.92, 0.72]);
        scene.dot(b.x + 1.0, b.y, FIRE);
        scene.dot(b.x, b.y + 1.0, FIRE);
    }
    // 空いている台座は、環の上の小さな点で見せる。
    for k in s.guns.len()..SOCKETS {
        let a = s.spin() + k as f32 * TAU / SOCKETS as f32;
        scene.dot(a.cos() * RING, a.sin() * RING, [0.30, 0.36, 0.46]);
    }
}

fn body(scene: &mut Scene, gun: Gun, x: f32, y: f32) {
    let r = x.hypot(y).max(0.1);
    let angle = (-y / r).atan2(-x / r);
    let tone = if gun == Gun::Beam { LIGHT } else { FIRE };
    scene.glow(x, y, 6.0, tone, 0.35);
    // 星のほうを向いた形。x が砲口の向き。
    let shape: &[(i32, i32, f32)] = match gun {
        Gun::Beam => &[(3, 0, 1.0), (2, 0, 1.0), (1, 0, 0.9), (0, 0, 0.8), (-1, 0, 0.6), (0, 1, 0.6), (0, -1, 0.6), (-1, 1, 0.5), (-1, -1, 0.5), (-2, 2, 0.4), (-2, -2, 0.4)],
        Gun::Bomb => &[(2, 0, 1.0), (1, 0, 0.8), (1, 1, 1.0), (1, -1, 1.0), (0, 0, 0.7), (0, 1, 0.8), (0, -1, 0.8), (0, 2, 0.7), (0, -2, 0.7), (-1, 0, 0.6), (-1, 1, 0.6), (-1, -1, 0.6), (-2, 0, 0.4)],
    };
    for &(dx, dy, v) in shape {
        let (px, py) = turn((dx as f32, dy as f32), angle);
        scene.dot(x + px, y + py, mix(tone, [1.0; 3], (v - 0.7).max(0.0)).map(|c| c * v));
    }
}

/// 下に並ぶ、次の星の候補。
fn choices(s: &State, scene: &mut Scene, w: f32, h: f32, time: f32) {
    let (c, z) = (scene.c, scene.z);
    (scene.c, scene.z) = ((0.0, 0.0), 1.0);
    for x in 0..w as i32 {
        scene.field.add(x, (h - s.strip()) as i32, [0.30, 0.38, 0.52], if x % 3 == 0 { 0.45 } else { 0.0 });
    }
    for (k, p) in s.next.iter().enumerate() {
        let at = s.slot(k);
        let chosen = k == s.picked;
        let scale = SMALL * s.squeeze();
        planet(scene, p, at, scale, time * 0.25, time);
        if chosen {
            let r = p.radius as f32 * scale + 4.0;
            for i in 0..60 {
                let a = i as f32 / 60.0 * TAU + time * 0.8;
                if i % 5 < 3 {
                    scene.dot(at.0 + a.cos() * r, at.1 + a.sin() * r, [1.0, 0.86, 0.52]);
                }
            }
        }
    }
    (scene.c, scene.z) = (c, z);
}
