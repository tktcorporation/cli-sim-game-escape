//! 掘る — 描画 (読み取り専用)。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::{Line, Span};
use ratzilla::ratatui::Frame;

use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::ui::{self, AIR, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

use super::logic::{Core, Phase, State, Tool, BODY, FAINT_STEPS};
use super::world::{index, surface_at, Ground, HOME_X, SURFACE, W};
use super::{BUY, GO_HOME};

const HEADER: u16 = 3;
const FOOTER: u16 = 5;
/// 掘り手の近くを照らす広さ (点)。
const NEAR: f32 = 46.0;
const CORE_COLOR: Rgb = [1.0, 0.86, 0.45];

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, (W / 3) as u16);
    header(s, f, area);
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - FOOTER);
    compose(s, field).present(f, field);
    notices(s, f, field);
    footer(s, f, Rect::new(area.x, field.y + field.height, area.width, FOOTER), cs);
    Some(field)
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let goal = match s.core {
        Core::Home => ui::span(format!("最深 {}m ", s.best_depth), QUIET),
        _ => ui::span(format!("核 {}m ", State::core_depth_m()), ui::color(CORE_COLOR)),
    };
    let depth = Line::from(vec![ui::bold(format!("{}m", s.depth_m()), TEXT), ui::span("  /  ", FAINT), goal]);
    ui::text(f, ui::row(area, 0), depth, Alignment::Right);

    // 帰るのに要るぶんを赤く敷いておく。青が残っているあいだは、まだ行ける。
    let cells = area.width.saturating_sub(7) as f32;
    let (air, need) = (s.air / s.air_max() * cells, s.way_home() / s.air_max() * cells);
    let tight = s.phase == Phase::Dive && air <= need + 1.0;
    let mut line = vec![ui::span(" 空気 ", if tight { ALERT } else { AIR })];
    for i in 0..cells as u16 {
        let at = i as f32 + 0.5;
        line.push(match () {
            _ if at > air => ui::span("─", FAINT),
            _ if tight && (s.clock / 12).is_multiple_of(2) => ui::span("━", TEXT),
            _ if at <= need => ui::span("━", ALERT),
            _ => ui::span("━", AIR),
        });
    }
    ui::text(f, ui::row(area, 1), Line::from(line), Alignment::Left);

    let mut bag = vec![ui::span(" 鞄   ", if s.full_notice > 0 { ALERT } else { GOLD })];
    bag.extend((0..s.bag_max()).map(|i| match s.cargo.get(i) {
        Some(ore) => ui::span("▮", ui::color(ore.color())),
        None => ui::span("▯", FAINT),
    }));
    if s.core == Core::Carried {
        bag.push(ui::bold(" ◉", ui::color(CORE_COLOR)));
    }
    ui::text(f, ui::row(area, 2), Line::from(bag), Alignment::Left);
}

fn footer(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    if s.phase != Phase::Home {
        let need = s.way_home();
        let tight = s.air <= need + 1.5;
        let tone = if s.homing { GOOD } else if tight { ALERT } else { TEXT };
        let label = if s.homing { "▲ 帰っている" } else { "▲ 帰る" };
        let time = Line::from(ui::span(format!("{:.0}秒", need.ceil()), if tight { ALERT } else { QUIET }));
        if matches!(s.phase, Phase::Dive) {
            ui::button(f, area, cs, GO_HOME, tone, vec![Line::from(ui::bold(label, tone)), time]);
        }
        return;
    }
    let top = ui::row(area, 0);
    ui::text(f, top, Line::from(vec![ui::bold(format!("◆ {} ", s.coins), GOLD)]), Alignment::Right);
    let buttons = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    for ((tool, rect), i) in Tool::ALL.into_iter().zip(ui::split(buttons, 3)).zip(0..) {
        let cost = s.cost(tool);
        let can = cost.is_some_and(|c| c <= s.coins);
        let edge = if can { GOLD } else { FAINT };
        let level = s.levels[tool as usize];
        let price = match cost {
            Some(c) => ui::span(format!("◆{c}"), if can { GOLD } else { QUIET }),
            None => ui::span("★", GOOD),
        };
        let name = ui::bold(format!("{}{}", tool.name(), if level > 0 { format!("+{level}") } else { String::new() }), if can { TEXT } else { QUIET });
        ui::button(f, rect, cs, BUY + i, edge, vec![Line::from(name), Line::from(price)]);
    }
}

fn notices(s: &State, f: &mut Frame, field: Rect) {
    let mut say = |y: u16, spans: Vec<Span<'static>>| ui::text(f, ui::row(field, y), Line::from(spans), Alignment::Center);
    let low = field.height - 2;
    match s.phase {
        Phase::Faint(left) if left < FAINT_STEPS - 10 => {
            say(field.height / 2, vec![ui::bold("息が切れた", ALERT)]);
            if s.lost > 0 {
                say(field.height / 2 + 1, vec![ui::span(format!("鉱石 {}つを落とした", s.lost), TEXT)]);
            }
        }
        _ if s.full_notice > 0 => say(low, vec![ui::bold("鞄がいっぱい", GOLD)]),
        _ if s.blocked > 0 => say(low, vec![ui::bold("岩が硬い", TEXT)]),
        Phase::Home if s.core == Core::Home && s.cleared_at == Some(s.dives) => {
            say(1, vec![ui::bold("地の底の核を持ち帰った", ui::color(CORE_COLOR))]);
        }
        Phase::Home if s.dives == 0 => {
            let gap = if (s.clock / 24).is_multiple_of(2) { "▼" } else { " " };
            say(low - 1, vec![ui::bold("押した方へ掘り進む", TEXT)]);
            say(low, vec![ui::bold(gap, GOLD)]);
        }
        _ => {}
    }
}

fn compose(s: &State, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    let (vw, vh) = (field.width() as i32, field.height() as i32);
    s.view.set((vw as f32, vh as f32));
    let shake = if s.grinding { ((s.clock as f32 * 2.3).sin() * 0.45, (s.clock as f32 * 3.1).cos() * 0.45) } else { (0.0, 0.0) };
    let (cx, cy) = ((s.camera.0 + shake.0).round() as i32, (s.camera.1 + shake.1).round() as i32);

    let dim = if let Phase::Faint(left) = s.phase { 0.25 + 0.75 * (left as f32 / FAINT_STEPS as f32 - 0.6).max(0.0) } else { 1.0 };
    for sy in 0..vh {
        let wy = sy + cy;
        for sx in 0..vw {
            let wx = sx + cx;
            let Some(i) = index(wx, wy) else { continue };
            let (dx, dy) = (wx as f32 - s.x, wy as f32 - s.y);
            let near = (1.0 - (dx * dx + dy * dy).sqrt() / NEAR).max(0.0);
            let shade = s.world.shade[i];
            let color = if s.world.ground[i] == Ground::Sky {
                sky(wy as f32 / SURFACE as f32)
            } else if s.world.dug[i] {
                shade.map(|c| c * (0.15 + 0.12 * near))
            } else {
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(ex, ey)| index(wx + ex, wy + ey).is_some_and(|j| s.world.dug[j]));
                let lift = if edge { 1.5 } else { 1.0 } * (0.70 + 0.72 * near);
                shade.map(|c| c * lift)
            };
            field.set(sx, sy, color.map(|c| c * dim));
        }
    }

    draw_hut(&mut field, cx, cy);
    let time = s.clock as f32 / 6.0;
    for n in s.world.nuggets.iter().filter(|n| !n.taken) {
        let (x, y) = (n.x - cx as f32, n.y - cy as f32);
        if x < -8.0 || y < -8.0 || x > vw as f32 + 8.0 || y > vh as f32 + 8.0 {
            continue;
        }
        let near = (1.0 - (n.x - s.x).hypot(n.y - s.y) / NEAR).max(0.0);
        for &(bx, by, r) in &n.blobs {
            disc(&mut field, x + bx, y + by, r, |dx, dy| {
                let twinkle = 0.78 + 0.22 * (time * 0.5 + dx * 0.7 + dy * 0.9 + n.x).sin();
                n.ore.color().map(|c| c * (0.60 + 0.5 * near) * twinkle * dim * 1.15)
            });
        }
    }
    draw_core(s, &mut field, (cx, cy), time);
    for c in &s.chips {
        field.set((c.x - cx as f32) as i32, (c.y - cy as f32) as i32, c.color.map(|v| v * (0.45 + c.life * 0.75)));
    }
    if !matches!(s.phase, Phase::Faint(l) if l < FAINT_STEPS / 2) {
        draw_driller(s, &mut field, s.x - cx as f32, s.y - cy as f32);
    }
    field
}

fn sky(t: f32) -> Rgb {
    mix([0.09, 0.20, 0.33], [0.40, 0.40, 0.38], t.clamp(0.0, 1.0)).map(|c| c * 0.8)
}

/// 半径 `r` の丸を塗る。色は中心からのずれで決める。
fn disc(field: &mut DotField, x: f32, y: f32, r: f32, color: impl Fn(f32, f32) -> Rgb) {
    let reach = r.ceil() as i32;
    for iy in -reach..=reach {
        for ix in -reach..=reach {
            let (px, py) = ((x + ix as f32).round(), (y + iy as f32).round());
            let (dx, dy) = (px - x, py - y);
            if dx * dx + dy * dy <= r * r {
                field.set(px as i32, py as i32, color(dx, dy));
            }
        }
    }
}

fn draw_hut(field: &mut DotField, cx: i32, cy: i32) {
    let (x0, base) = (HOME_X as i32 - cx, surface_at(HOME_X) as i32 - cy);
    let mut block = |x: i32, y: i32, w: i32, h: i32, c: Rgb| {
        for yy in y..y + h {
            for xx in x..x + w {
                field.set(x0 + xx, base + yy, c);
            }
        }
    };
    block(-11, -11, 22, 11, [0.92, 0.80, 0.55]);
    for i in 0..9 {
        block(-13 + i, -11 - i, 26 - i * 2, 1, [0.86, 0.36, 0.28]);
    }
    block(-6, -9, 12, 9, [0.12, 0.09, 0.08]);
    block(-11, 0, 22, 1, [0.55, 0.42, 0.28]);
}

fn draw_core(s: &State, field: &mut DotField, (cx, cy): (i32, i32), time: f32) {
    let at = match s.core {
        Core::Buried => s.world.core,
        Core::Carried => (s.x - s.dir.0 * 9.0, s.y - s.dir.1 * 9.0),
        Core::Home => (HOME_X + 20.0, SURFACE as f32 - 5.0),
    };
    let (x, y) = (at.0 - cx as f32, at.1 - cy as f32);
    let r = match s.core {
        Core::Buried => 8.0,
        _ => 4.0,
    } * (1.0 + 0.08 * (time * 0.6).sin());
    field.glow(x, y, r * 3.6, CORE_COLOR, 0.8);
    disc(field, x, y, r, |dx, dy| {
        let t = (dx * dx + dy * dy).sqrt() / r;
        mix([1.0, 1.0, 0.92], [1.0, 0.55, 0.22], t + 0.15 * (time * 0.4 + dx * 0.6 - dy * 0.5).sin())
    });
}

fn draw_driller(s: &State, field: &mut DotField, x: f32, y: f32) {
    let (vx, vy) = s.dir;
    let spin = if s.grinding { s.clock as f32 * 0.9 } else { 0.0 };
    field.glow(x, y, 13.0, [1.0, 0.82, 0.5], 0.35);
    let reach = 9;
    for iy in -reach..=reach {
        for ix in -reach..=reach {
            let (px, py) = ((x + ix as f32).round(), (y + iy as f32).round());
            let (dx, dy) = (px - x, py - y);
            let along = dx * vx + dy * vy;
            let side = (dx * -vy + dy * vx).abs();
            let color = if along > 1.6 && along < BODY + 2.4 && side < (BODY + 2.4 - along) * 0.75 {
                if (along * 1.5 + spin).rem_euclid(2.0) < 1.0 { [0.96, 0.98, 1.0] } else { [0.52, 0.58, 0.66] }
            } else if (-4.2..=1.6).contains(&along) && side < 3.4 {
                if (-2.2..0.8).contains(&along) && side < 1.5 { [0.35, 0.86, 1.0] } else { [1.0, 0.78, 0.24] }
            } else {
                continue;
            };
            field.set(px as i32, py as i32, color);
        }
    }
}
