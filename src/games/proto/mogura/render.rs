//! もぐら — 描画 (読み取り専用)。

use std::f32::consts::TAU;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::away::{short, spell};
use crate::games::proto::ui::{self, AIR, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

use super::logic::{Desk, Harvest, Job, Rub, State, Tool, CRATE, RUB_H, RUB_W};
use super::relics::{self, Relic, ART_H, ART_W, RELICS};
use super::world::{index, riches_color, surface_at, Sight, HOME, SURFACE, W};
use super::{BUY, CLIMB, COLLECT, SKIPS};

const HEADER: u16 = 3;
const FOOTER: u16 = 5;

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, (W / 3) as u16);
    header(s, f, area);
    // ボタンを絵に重ねると指を取り合うので、出す時は絵のほうを縮める。
    let gate = if s.can_climb() { 4 } else { 0 };
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - FOOTER - gate);
    compose(s, field).present(f, field);
    if gate > 0 {
        let at = Rect::new(area.x, field.y + field.height, area.width, gate);
        let (edge, ask) = if s.parting > 0 { (GOLD, "もう一度押すと出発") } else { (GOOD, "▲ 次の山へ") };
        let keep = Line::from(vec![ui::span("棚 ○   ", TEXT), ui::span("◆ 道具 ×", QUIET)]);
        ui::button(f, at, cs, CLIMB, edge, vec![Line::from(ui::bold(ask, edge)), keep]);
    }
    notices(s, f, field);
    let foot = Rect::new(area.x, field.y + field.height + gate, area.width, FOOTER);
    let controls = Rect::new(foot.x, foot.y, foot.width, FOOTER - 1);
    match &s.harvest {
        Some(h) => {
            let so_far = h.coins * s.replay().unwrap_or(1.0) as f64;
            let lines = vec![Line::from(ui::bold(format!("◆ {}", short(so_far)), GOLD)), Line::from(ui::bold("受け取る", TEXT))];
            ui::button(f, controls, cs, COLLECT, GOLD, lines);
        }
        None => tools(s, f, controls, cs),
    }
    ui::skip_bar(f, ui::row(foot, FOOTER - 1), cs, super::SKIP, &SKIPS.map(spell));
    Some(field)
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let purse = vec![ui::bold(format!("◆ {}", short(s.coins)), GOLD), ui::span(format!("  +{}/秒 ", rate(s.income())), QUIET)];
    ui::text(f, ui::row(area, 0), Line::from(purse), Alignment::Right);

    let mut found = vec![ui::span(" ", QUIET)];
    for sight in Sight::ALL {
        let known = s.shows(sight);
        found.push(ui::bold(if known { "◆ " } else { "◇ " }, if known { ui::color(sight.color()) } else { FAINT }));
    }
    ui::text(f, ui::row(area, 1), Line::from(found), Alignment::Left);
    let mut goal = vec![ui::bold(format!("{}m", s.deepest()), TEXT)];
    if let Some(next) = s.next_sight() {
        goal.push(ui::span("  /  ", FAINT));
        goal.push(ui::span(format!("? {}m ", next.depth_m()), ui::color(next.color())));
    }
    ui::text(f, ui::row(area, 1), Line::from(goal), Alignment::Right);

    let cells = area.width.saturating_sub(5) as f32;
    let left = (1.0 - s.line_used() / s.line_max()).clamp(0.0, 1.0) * cells;
    let mut line = vec![ui::span(" 線 ", AIR)];
    line.extend((0..cells as u16).map(|i| if (i as f32) < left { ui::span("┅", AIR) } else { ui::span("·", FAINT) }));
    ui::text(f, ui::row(area, 2), Line::from(line), Alignment::Left);
}

fn rate(v: f64) -> String {
    if v < 100.0 { format!("{v:.1}") } else { short(v) }
}

fn tools(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    for ((tool, rect), i) in Tool::ALL.into_iter().zip(ui::split(area, 3)).zip(0..) {
        let cost = s.cost(tool);
        let can = cost.is_some_and(|c| c <= s.coins);
        let level = match tool {
            Tool::Mole => s.mole_count().to_string(),
            _ => format!("+{}", s.levels[tool as usize]),
        };
        let price = cost.map_or(ui::span("★", GOOD), |c| ui::span(format!("◆{}", short(c)), if can { GOLD } else { QUIET }));
        let name = ui::bold(format!("{}{level}", tool.name()), if can { TEXT } else { QUIET });
        ui::button(f, rect, cs, BUY + i, if can { GOLD } else { FAINT }, vec![Line::from(name), Line::from(price)]);
    }
}

fn notices(s: &State, f: &mut Frame, field: Rect) {
    if let Some(desk) = &s.desk {
        on_desk(s, desk, f, field);
    } else if let Some(h) = &s.harvest {
        returned(s, h, f, field);
    } else if let Some((sight, _)) = s.reveal {
        let y = field.height / 5;
        ui::label(f, field, y, Line::from(ui::bold(sight.name(), ui::color(sight.color()))));
        ui::label(f, field, y + 1, Line::from(ui::bold("稼ぎ ×1.5", GOLD)));
    } else if let Some(eta) = s.eta().filter(|&t| t > 90.0) {
        ui::label(f, field, field.height.saturating_sub(1), Line::from(ui::span(format!("掘り終わりまで {}", spell(eta)), QUIET)));
    } else if s.deepest() < 6 && !s.drawing() && s.routes.is_empty() {
        ui::label(f, field, field.height.saturating_sub(3), Line::from(ui::bold("指で線を引く", TEXT)));
    }
}

/// 留守の成果。見つけた物があれば、その名前を一番上に置く。
fn returned(s: &State, h: &Harvest, f: &mut Frame, field: Rect) {
    let done = s.replay().unwrap_or(1.0);
    let mut lines = vec![Line::from(ui::span(format!("{}ぶり", spell(h.secs)), QUIET))];
    if h.meters >= 1.0 {
        lines.push(Line::from(ui::bold(format!("▼ {:.0}m 掘った", h.meters * done), GOLD)));
    }
    for &sight in h.sights.iter().filter(|&&sight| s.shows(sight)) {
        lines.push(Line::from(ui::bold(format!("◆ {}", sight.name()), ui::color(sight.color()))));
    }
    if h.lumps > 0 && done >= 1.0 {
        lines.push(Line::from(ui::bold(format!("● 土の塊 ×{}", h.lumps), EARTH)));
    }
    for (i, line) in lines.into_iter().enumerate() {
        ui::label(f, field, 1 + i as u16, line);
    }
}

const EARTH: ratzilla::ratatui::style::Color = ratzilla::ratatui::style::Color::Rgb(222, 166, 112);

fn on_desk(s: &State, desk: &Desk, f: &mut Frame, field: Rect) {
    match desk {
        Desk::Rub(rub) if rub.out > 0 => {
            let y = ((s.rub_corner().1 as usize + RUB_H) / 6) as u16 + 1;
            ui::label(f, field, y, Line::from(ui::bold(RELICS[rub.kind].name, TEXT)));
            let reward = if rub.first { "稼ぎ +5%".to_string() } else { format!("◆ {}", short(s.income() * 600.0)) };
            ui::label(f, field, y + 1, Line::from(ui::bold(reward, GOLD)));
        }
        Desk::Rub(_) => {}
        Desk::Shelf => {
            let have = s.relics.iter().filter(|&&r| r).count();
            ui::label(f, field, 0, Line::from(ui::bold(format!("{have} / {}", relics::COUNT), GOLD)));
        }
    }
}

fn compose(s: &State, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    let (vw, vh) = (field.width() as i32, field.height() as i32);
    s.view.set((vw as f32, vh as f32));
    let shake = if s.thump % 4 < 2 { s.thump as i32 / 4 } else { -(s.thump as i32 / 4) };
    let (cx, cy) = (s.camera.0.round() as i32, s.camera.1.round() as i32 + shake);
    let time = s.clock as f32 / 60.0;

    for sy in 0..vh {
        let wy = sy + cy;
        for sx in 0..vw {
            let wx = sx + cx;
            let Some(i) = index(wx, wy) else { continue };
            let shade = s.world.shade[i];
            let color = if s.world.hardness[i] == 0.0 {
                sky(wy as f32 / SURFACE as f32)
            } else if s.world.dug[i] {
                shade.map(|c| c * 0.24)
            } else {
                let lit = s.world.lit[i];
                let edge = lit > 0.5
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(ex, ey)| index(wx + ex, wy + ey).is_some_and(|j| s.world.dug[j]));
                // 地表のすぐ下は外の光で見える。奥は闇に沈める。
                let day = (1.0 - (wy - SURFACE) as f32 / 26.0).max(0.0) * 0.7;
                shade.map(|c| c * (0.20 + 0.95 * lit.max(day)) * if edge { 1.4 } else { 1.0 })
            };
            field.set(sx, sy, color);
        }
    }

    let mut scene = Scene { field: &mut field, cx: cx as f32, cy: cy as f32, vw: vw as f32, vh: vh as f32, time };
    scene.hut();
    for (i, sight) in Sight::ALL.into_iter().enumerate() {
        let (x, y) = s.world.sights[i];
        let next = s.harvest.is_none() && s.next_sight() == Some(sight);
        if next && !scene.sees(x, y, 0.0) {
            // 画面の外にある時は、その方向の端を光らせる。
            let (ex, ey) = ((x - scene.cx).clamp(0.0, scene.vw), (y - scene.cy).clamp(0.0, scene.vh));
            scene.field.glow(ex, ey, 20.0, sight.color(), 0.55 + 0.25 * (time * 2.4).sin());
        }
        if !scene.sees(x, y, 40.0) {
            continue;
        }
        if s.shows(sight) {
            scene.sight(sight, x, y);
        } else if next {
            // 次の名所だけは、闇の向こうに気配が見える。
            scene.field.glow(x - scene.cx, y - scene.cy, 24.0, sight.color(), 0.30 + 0.12 * (time * 1.6).sin());
        }
    }
    riches(s, &mut scene);
    lines(s, &mut scene);
    moles(s, &mut scene);
    for c in &s.chips {
        scene.dot(c.x, c.y, c.color.map(|v| v * (0.3 + c.life * 0.9)));
    }
    if s.harvest.is_none() && s.deepest() < 6 && s.routes.is_empty() && !s.drawing() {
        tutor(s, &mut scene);
    }
    if let Some(r) = s.routes.first().filter(|r| !s.hurried && s.deepest() < 24 && r.ahead.len() > 12 && !s.drawing() && s.urging().is_none()) {
        press_here(&s.nodes[r.from], &mut scene);
    }
    match &s.desk {
        Some(desk) => {
            scene.field.dim(0.22);
            match desk {
                Desk::Rub(rub) => rubbing(s, rub, &mut scene),
                Desk::Shelf => shelf(s, &mut scene),
            }
            for c in &s.chips {
                scene.dot(c.x, c.y, c.color.map(|v| v * (0.3 + c.life * 0.9)));
            }
        }
        None => crate_icon(s, &mut scene),
    }
    field
}

/// 左上の箱。塊が待っている間は、口からのぞかせて光らせる。
fn crate_icon(s: &State, scene: &mut Scene) {
    let (x, y, w, h) = CRATE;
    let (x, y) = (x + scene.cx, y + scene.cy);
    let full = s.arrived() > 0;
    if full {
        let beat = 0.5 + 0.5 * (scene.time * 4.0).sin();
        scene.field.glow(x + w / 2.0 - scene.cx, y + h / 2.0 - scene.cy, 20.0, [1.0, 0.76, 0.40], 0.35 + 0.35 * beat);
        for k in 0..s.arrived().min(3) {
            scene.lump(x + 5.0 + k as f32 * 5.0, y + 5.0 - beat, 3.6);
        }
    }
    let wood = if full || s.relics.iter().any(|&r| r) { [0.72, 0.48, 0.26] } else { [0.36, 0.27, 0.20] };
    let (right, bottom) = (w as i32 - 1, h as i32 - 1);
    for iy in 5..=bottom + 1 {
        for ix in -1..=right + 1 {
            // 地面の絵から浮かせるため、縁の外側を暗く抜く。
            let rim = ix < 0 || ix > right || iy < 6 || iy > bottom;
            let frame = ix < 2 || ix > right - 2 || iy < 8 || iy > bottom - 2;
            let slat = ix % 4 == 1;
            let shade = if frame { 1.0 } else if slat { 0.38 } else { 0.66 };
            if !(rim && full && iy < 6) {
                scene.dot(x + ix as f32, y + iy as f32, if rim { [0.03, 0.02, 0.02] } else { wood.map(|c: f32| c * shade) });
            }
        }
    }
}

fn stamp(scene: &mut Scene, relic: &Relic, x: f32, y: f32, scale: usize, tone: impl Fn(Rgb) -> Rgb) {
    for iy in 0..ART_H * scale {
        for ix in 0..ART_W * scale {
            if let Some(c) = relic.at(ix / scale, iy / scale) {
                scene.dot(x + ix as f32, y + iy as f32, tone(c));
            }
        }
    }
}

const RUB_SCALE: usize = 3;

fn rubbing(s: &State, rub: &Rub, scene: &mut Scene) {
    let (left, top) = s.rub_corner();
    let (x, y) = (left + scene.cx, top + scene.cy);
    let (ax, ay) = (x + (RUB_W - ART_W * RUB_SCALE) as f32 / 2.0, y + (RUB_H - ART_H * RUB_SCALE) as f32 / 2.0);
    let middle = (left + RUB_W as f32 / 2.0, top + RUB_H as f32 / 2.0);
    if rub.out > 0 {
        let flash = (1.0 - rub.out as f32 / 40.0).max(0.0);
        scene.field.glow(middle.0, middle.1, 44.0, [1.0, 0.82, 0.42], 0.34 + flash * 0.6 + 0.06 * (scene.time * 3.0).sin());
        for k in 0..14 {
            let a = k as f32 / 14.0 * TAU + scene.time * 0.25;
            for i in 0..5 {
                let d = 27.0 + i as f32 * 2.4;
                scene.dot(x + RUB_W as f32 / 2.0 + a.cos() * d, y + RUB_H as f32 / 2.0 + a.sin() * d, [1.0, 0.84, 0.48].map(|c: f32| c * (0.7 - i as f32 * 0.12)));
            }
        }
        stamp(scene, &RELICS[rub.kind], ax, ay, RUB_SCALE, |c| mix(c, [1.0; 3], flash));
        return;
    }
    // 土を落とした跡は暗い布に見せ、出てきた物を浮かび上がらせる。
    let (cx, cy) = (RUB_W as f32 / 2.0, RUB_H as f32 / 2.0);
    for (i, &dirt) in rub.dirt.iter().enumerate() {
        let (ix, iy) = (i % RUB_W, i / RUB_W);
        if !dirt && ((ix as f32 - cx) / 25.0).hypot((iy as f32 - cy) / 22.5) < 1.0 {
            scene.dot(x + ix as f32, y + iy as f32, [0.10, 0.08, 0.09]);
        }
    }
    stamp(scene, &RELICS[rub.kind], ax, ay, RUB_SCALE, |c| c);
    for (i, _) in rub.dirt.iter().enumerate().filter(|(_, d)| **d) {
        let (ix, iy) = (i % RUB_W, i / RUB_W);
        let grain = ((ix * 7 + iy * 13 + ix * iy) % 11) as f32 / 11.0;
        let round = 1.0 - ((ix as f32 - cx * 0.8) / 34.0).hypot((iy as f32 - cy * 0.7) / 32.0) * 0.55;
        scene.dot(x + ix as f32, y + iy as f32, [0.68, 0.46, 0.29].map(|c| c * (0.66 + 0.34 * grain) * round));
    }
    if !rub.touched() {
        let sweep = (scene.time * 3.2).sin();
        let (fx, fy) = (x + cx + sweep * 15.0, y + cy + sweep * 5.0);
        scene.disc(fx, fy, 3.4, |_, _| [0.96, 0.98, 1.0]);
        scene.field.glow(fx - scene.cx, fy - scene.cy, 10.0, [0.62, 0.92, 1.0], 0.5);
    }
}

/// 掘り出し物の棚。段は地層、まだの物は影だけ見せる。
fn shelf(s: &State, scene: &mut Scene) {
    let (cols, rows) = (relics::PER_LAYER, relics::COUNT / relics::PER_LAYER);
    let pitch = ((scene.vh - 10.0) / rows as f32).min(24.0).floor();
    let wide = (scene.vw / cols as f32).min(24.0).floor();
    let (x0, y0) = (scene.cx + ((scene.vw - wide * cols as f32) / 2.0).round(), scene.cy + ((scene.vh - pitch * rows as f32) / 2.0).round() + 4.0);
    for (kind, relic) in RELICS.iter().enumerate() {
        let (col, row) = (kind % cols, kind / cols);
        let (x, y) = (x0 + col as f32 * wide, y0 + row as f32 * pitch);
        if col == 0 {
            scene.block(x, y + pitch - 4.0, (wide * cols as f32) as i32, 2, riches_color(row).map(|c| c * 0.42));
        }
        let (ax, ay) = (x + ((wide - ART_W as f32) / 2.0).floor(), y + pitch - 4.0 - ART_H as f32);
        if s.relics[kind] {
            scene.field.glow(ax + 6.0 - scene.cx, ay + 5.0 - scene.cy, 11.0, riches_color(row), 0.14);
            stamp(scene, relic, ax, ay, 1, |c| c);
        } else {
            stamp(scene, relic, ax, ay, 1, |_| [0.13, 0.13, 0.17]);
        }
    }
}

fn sky(t: f32) -> Rgb {
    mix([0.09, 0.20, 0.33], [0.40, 0.40, 0.38], t.clamp(0.0, 1.0)).map(|c| c * 0.8)
}

/// 蛍の色。
const FLY: Rgb = [0.80, 1.0, 0.46];

fn riches(s: &State, scene: &mut Scene) {
    let time = scene.time;
    let lit = |x: f32, y: f32| index(x as i32, y as i32).map_or(0.0, |i| if s.world.dug[i] { 1.0 } else { s.world.lit[i] });
    for (i, v) in s.world.veins.iter().enumerate() {
        if !scene.sees(v.x, v.y, 10.0) {
            continue;
        }
        let level = lit(v.x, v.y).max(if v.node.is_some() { 1.0 } else { 0.0 });
        let mined = s.moles.iter().any(|m| m.job == Job::Mine(i));
        let c = riches_color(v.layer);
        if mined {
            scene.field.glow(v.x - scene.cx, v.y - scene.cy, 15.0, c, 0.30 + 0.10 * (time * 5.0).sin());
        }
        if level < 0.06 {
            continue;
        }
        for &(bx, by, r) in &v.blobs {
            scene.disc(v.x + bx, v.y + by, r, |dx, dy| {
                let twinkle = 0.78 + 0.22 * (time * 3.0 + dx * 0.7 + dy * 0.9 + v.x).sin();
                c.map(|c| c * level.max(0.25) * twinkle * if mined { 1.25 } else { 0.9 })
            });
        }
    }
    for g in s.world.gems.iter().filter(|g| !g.taken) {
        let level = lit(g.x, g.y);
        if level > 0.06 && scene.sees(g.x, g.y, 6.0) {
            let c = mix(riches_color(g.layer), [1.0; 3], 0.35);
            let shine = 0.75 + 0.25 * (time * 4.0 + g.x).sin();
            for (dy, half) in [(-2, 0), (-1, 1), (0, 2), (1, 1), (2, 0)] {
                for dx in -half..=half {
                    scene.dot(g.x + dx as f32, g.y + dy as f32, c.map(|c| c * level.max(0.3) * shine));
                }
            }
        }
    }
    for l in s.world.lumps.iter().filter(|l| !l.taken) {
        if lit(l.x, l.y) > 0.06 && scene.sees(l.x, l.y, 8.0) {
            scene.field.glow(l.x - scene.cx, l.y - scene.cy, 11.0, [1.0, 0.72, 0.40], 0.22 + 0.10 * (time * 2.2 + l.x).sin());
            scene.lump(l.x, l.y, 4.4);
        }
    }
    for &(x, y) in &s.lamps {
        if scene.sees(x, y, 12.0) {
            let breath = 0.8 + 0.2 * (time * 1.8 + x).sin();
            scene.field.glow(x - scene.cx, y - scene.cy, 11.0, FLY, 0.34 * breath);
            scene.disc(x, y, 1.2, |_, _| FLY.map(|c| c * breath));
        }
    }
    if let Some(f) = &s.fly {
        let fade = (f.age as f32 / 40.0).min(1.0);
        let beat = 0.72 + 0.28 * (time * 5.0).sin();
        scene.field.glow(f.x - scene.cx, f.y - scene.cy, 17.0, FLY, 0.85 * fade * beat);
        scene.ring(f.x, f.y, 6.0 + 5.0 * (time * 1.1).fract(), FLY.map(|c| c * fade * 0.8 * (1.0 - (time * 1.1).fract())));
        scene.disc(f.x, f.y, 2.2, |_, _| [0.96, 1.0, 0.80].map(|c| c * fade));
    }
    for c in &s.carts {
        let n = &s.nodes[c.node];
        let color = riches_color(c.layer);
        scene.disc(n.x, n.y + 1.0, 1.3, |_, _| mix(color, [1.0; 3], 0.3));
        scene.field.glow(n.x - scene.cx, n.y - scene.cy, 6.0, color, 0.35);
    }
}

fn lines(s: &State, scene: &mut Scene) {
    let flow = scene.time * 7.0;
    for n in s.nodes[..s.shown()].iter().filter(|n| n.fresh) {
        scene.disc(n.x, n.y, 1.2, |_, _| [1.0, 0.72, 0.30].map(|c: f32| c * (0.75 + 0.25 * (flow * 0.6 - n.y * 0.1).sin())));
        scene.field.glow(n.x - scene.cx, n.y - scene.cy, 5.0, [1.0, 0.6, 0.2], 0.10);
    }
    for r in &s.routes {
        for (i, &(x, y)) in r.ahead.iter().enumerate() {
            let on = ((i as f32 - flow) / 3.0).rem_euclid(1.0) < 0.6;
            let c = if on { [0.62, 0.92, 1.0] } else { [0.20, 0.34, 0.42] };
            scene.dot(x, y, c);
            scene.dot(x + 1.0, y, c);
        }
        let tip = r.ahead.last().copied().unwrap_or((s.nodes[r.from].x, s.nodes[r.from].y));
        scene.ring(tip.0, tip.1, 4.0 + (scene.time * 4.0).sin(), [0.62, 0.92, 1.0]);
    }
    // 手の空いたもぐらがいて線が無い時だけ、引き始められる所を光らせる。
    if s.routes.is_empty() && s.harvest.is_none() {
        let mut tips = vec![true; s.nodes.len()];
        for n in &s.nodes[1..] {
            tips[n.parent] = false;
        }
        for (n, _) in s.nodes.iter().zip(tips).filter(|(_, tip)| *tip) {
            scene.ring(n.x, n.y, 4.5 + 1.2 * (scene.time * 3.5).sin(), [0.45, 0.72, 0.84]);
        }
    }
}

fn moles(s: &State, scene: &mut Scene) {
    let shown = s.shown();
    if s.replay().is_some() {
        // 留守の道は、先頭の1匹が駆け抜けて見せる。
        let n = &s.nodes[shown - 1];
        scene.mole(n.x + (scene.time * 30.0).sin() * 0.8, n.y, if n.x < s.nodes[n.parent].x { -1.0 } else { 1.0 });
    }
    if let Some((r, full)) = s.urging() {
        if let Some(n) = s.routes.get(r).map(|r| &s.nodes[r.from]) {
            scene.field.glow(n.x - scene.cx, n.y - scene.cy, 12.0 + full * 8.0, [1.0, 0.70, 0.30], 0.3 + 0.5 * full);
            for i in 0..(full * 30.0) as u32 {
                let a = i as f32 / 30.0 * TAU - TAU / 4.0;
                scene.disc(n.x + a.cos() * 9.0, n.y + a.sin() * 9.0, 0.9, |_, _| [1.0, 0.86, 0.48]);
            }
        }
    }
    for (i, m) in s.moles.iter().enumerate().filter(|(_, m)| m.at < shown) {
        let n = &s.nodes[m.at];
        let work = m.job != Job::Rest && s.harvest.is_none();
        let sway = if work { (scene.time * 14.0 + i as f32 * 1.7).sin() * 0.8 } else { 0.0 };
        // 休みのもぐらは家の前に並ぶ。
        let (x, y) = if m.at == 0 { (HOME.0 - 14.0 - i as f32 * 8.0, surface_at(HOME.0) - 3.0) } else { (n.x + sway, n.y) };
        if scene.sees(x, y, 12.0) {
            scene.mole(x, y, m.facing);
        }
    }
}

/// 最初の1本だけ、指の動きをなぞって見せる。
fn tutor(s: &State, scene: &mut Scene) {
    let tip = &s.nodes[s.nodes.len() - 1];
    let t = (scene.time * 0.55).fract();
    let at = |t: f32| (tip.x + 16.0 * (t * 2.6).sin(), tip.y + t * 46.0);
    for i in 0..(t * 30.0) as u32 {
        let (x, y) = at(i as f32 / 30.0);
        if i % 2 == 0 {
            scene.disc(x, y, 0.8, |_, _| [0.62, 0.92, 1.0]);
        }
    }
    let (x, y) = at(t);
    scene.disc(x, y, 3.2, |_, _| [0.96, 0.98, 1.0]);
    scene.field.glow(x - scene.cx, y - scene.cy, 9.0, [0.62, 0.92, 1.0], 0.5);
}

/// 掘っているもぐらを指で押せることを見せる。
fn press_here(mole: &super::logic::Node, scene: &mut Scene) {
    let t = (scene.time * 0.8).fract();
    let down = if t < 0.3 { 1.0 - t / 0.3 } else { 0.0 };
    let (x, y) = (mole.x + 1.0 + down * 7.0, mole.y + 3.0 + down * 9.0);
    if t > 0.3 {
        scene.ring(mole.x, mole.y, 5.0 + (t - 0.3) * 9.0, [0.62, 0.92, 1.0].map(|c| c * (1.2 - t)));
    }
    scene.disc(x, y, 2.6, |_, _| [0.96, 0.98, 1.0]);
}

/// 世界の座標で描くための筆。
struct Scene<'a> {
    field: &'a mut DotField,
    cx: f32,
    cy: f32,
    vw: f32,
    vh: f32,
    time: f32,
}

impl Scene<'_> {
    fn sees(&self, x: f32, y: f32, margin: f32) -> bool {
        let (sx, sy) = (x - self.cx, y - self.cy);
        sx > -margin && sy > -margin && sx < self.vw + margin && sy < self.vh + margin
    }

    fn dot(&mut self, x: f32, y: f32, c: Rgb) {
        self.field.set((x - self.cx).round() as i32, (y - self.cy).round() as i32, c);
    }

    fn disc(&mut self, x: f32, y: f32, r: f32, color: impl Fn(f32, f32) -> Rgb) {
        let reach = r.ceil() as i32;
        for iy in -reach..=reach {
            for ix in -reach..=reach {
                let (dx, dy) = (ix as f32, iy as f32);
                if dx * dx + dy * dy <= r * r {
                    self.dot(x + dx, y + dy, color(dx, dy));
                }
            }
        }
    }

    fn ring(&mut self, x: f32, y: f32, r: f32, c: Rgb) {
        for i in 0..22 {
            let a = i as f32 / 22.0 * TAU;
            self.dot(x + a.cos() * r, y + a.sin() * r, c);
        }
    }

    fn block(&mut self, x: f32, y: f32, w: i32, h: i32, c: Rgb) {
        for iy in 0..h {
            for ix in 0..w {
                self.dot(x + ix as f32, y + iy as f32, c);
            }
        }
    }

    fn mole(&mut self, x: f32, y: f32, facing: f32) {
        self.field.glow(x + facing * 4.0 - self.cx, y - 1.0 - self.cy, 13.0, [1.0, 0.86, 0.55], 0.55);
        self.disc(x, y, 3.0, |dx, dy| [0.62, 0.45, 0.34].map(|c| c * (1.0 - 0.09 * dy - 0.05 * dx * facing)));
        self.block(x - 2.0, y - 4.0, 5, 2, [1.0, 0.78, 0.24]);
        self.dot(x + facing * 2.0, y - 4.0, [1.0, 1.0, 0.92]);
        self.dot(x + facing * 3.0, y - 4.0, [1.0, 1.0, 0.92]);
        self.dot(x + facing * 4.0, y, [1.0, 0.55, 0.62]);
        self.dot(x + facing, y - 1.0, [0.08, 0.06, 0.06]);
        self.dot(x + facing * 3.0, y + 3.0, [0.96, 0.90, 0.80]);
        self.dot(x - facing, y + 3.0, [0.96, 0.90, 0.80]);
    }

    /// 中身の分からない土の塊。
    fn lump(&mut self, x: f32, y: f32, r: f32) {
        self.disc(x, y, r, |dx, dy| [0.80, 0.55, 0.35].map(|c| c * (0.92 - 0.07 * (dx + dy))));
        self.dot(x - 1.0, y - 1.0, [1.0, 0.84, 0.62]);
        self.dot(x + 1.0, y + 1.0, [0.42, 0.27, 0.17]);
    }

    fn hut(&mut self) {
        let (x, base) = (HOME.0, surface_at(HOME.0));
        self.block(x - 11.0, base - 11.0, 22, 11, [0.92, 0.80, 0.55]);
        for i in 0..9 {
            self.block(x - 13.0 + i as f32, base - 11.0 - i as f32, 26 - i * 2, 1, [0.86, 0.36, 0.28]);
        }
        self.block(x - 5.0, base - 8.0, 10, 8, [0.12, 0.09, 0.08]);
        self.block(x + 7.0, base - 9.0, 3, 3, [1.0, 0.86, 0.45]);
    }

    fn sight(&mut self, sight: Sight, x: f32, y: f32) {
        let t = self.time;
        let c = sight.color();
        self.field.glow(x - self.cx, y - self.cy, 34.0, c, 0.22 + 0.04 * (t * 1.3).sin());
        match sight {
            Sight::Lake => {
                for ix in -24..=24 {
                    let wave = ((ix as f32 * 0.35 + t * 1.8).sin() * 1.2) as i32;
                    let deep = 10 - (ix * ix) / 70;
                    for iy in 1 + wave..deep {
                        let glint = 0.5 + 0.5 * (ix as f32 * 0.5 + iy as f32 * 0.9 - t * 2.0).sin();
                        self.dot(x + ix as f32, y + iy as f32, mix([0.06, 0.26, 0.52], c, glint * 0.35 + if iy == 1 + wave { 0.6 } else { 0.0 }));
                    }
                }
                for k in 0..3 {
                    let phase = t * 0.5 + k as f32 * 2.1;
                    let (fx, dir) = (x + phase.sin() * 15.0, phase.cos().signum());
                    self.disc(fx, y + 4.0 + k as f32, 1.3, |_, _| [1.0, 0.62, 0.36]);
                    self.dot(fx - dir * 2.0, y + 4.0 + k as f32, [1.0, 0.62, 0.36]);
                    self.dot(fx - dir * 3.0, y + 3.0 + k as f32, [1.0, 0.62, 0.36]);
                }
            }
            Sight::Fossil => {
                self.disc(x - 17.0, y + 1.0, 5.0, |dx, dy| if (dx + 1.5).hypot(dy + 1.0) < 1.6 { [0.10, 0.08, 0.07] } else { c });
                self.block(x - 24.0, y + 2.0, 5, 2, c);
                for ix in -12i32..=22 {
                    let spine = y - 2.0 + (ix as f32 * 0.16).sin() * 2.0;
                    self.dot(x + ix as f32, spine, c);
                    self.dot(x + ix as f32, spine + 1.0, c.map(|c| c * 0.7));
                    if ix % 4 == 0 && ix < 14 {
                        for r in 0..(9 - ix.abs() / 2).max(3) {
                            self.dot(x + ix as f32 + (r as f32 * 0.4).sin() * 2.0, spine + r as f32 + 1.0, c.map(|c| c * 0.9));
                        }
                    }
                }
            }
            Sight::Mushrooms => {
                for (k, (mx, h)) in [(-20.0, 7.0), (-12.0, 13.0), (-3.0, 9.0), (6.0, 15.0), (14.0, 8.0), (21.0, 11.0)].into_iter().enumerate() {
                    let foot = y + 9.0 - (mx * mx) / 90.0;
                    let cap = if k % 2 == 0 { c } else { [1.0, 0.62, 0.42] };
                    self.block(x + mx - 1.0, foot - h, 2, h as i32, [0.88, 0.86, 0.78]);
                    let r = 2.6 + h * 0.18;
                    let pulse = 0.8 + 0.2 * (t * 1.7 + k as f32).sin();
                    self.disc(x + mx, foot - h, r, |dx, dy| if dy > 0.6 { [0.10, 0.12, 0.10] } else { cap.map(|c| c * pulse * (1.0 - 0.06 * dx.abs())) });
                    self.field.glow(x + mx - self.cx, foot - h - self.cy, 11.0, cap, 0.35 * pulse);
                }
                for k in 0..9 {
                    let p = (t * 0.22 + k as f32 * 0.37).fract();
                    self.dot(x - 20.0 + (k as f32 * 4.9) + (t + k as f32).sin() * 2.0, y + 6.0 - p * 18.0, c.map(|c| c * (1.0 - p)));
                }
            }
            Sight::Crystals => {
                for (k, (mx, h, lean)) in [(-19.0, 9.0, -0.3), (-11.0, 16.0, -0.15), (-2.0, 12.0, 0.1), (6.0, 19.0, 0.05), (14.0, 11.0, 0.25), (21.0, 8.0, 0.35)].into_iter().enumerate() {
                    let foot = y + 10.0 - (mx * mx) / 90.0;
                    let tone = if k % 2 == 0 { c } else { [0.48, 0.90, 1.0] };
                    for r in 0..h as i32 {
                        let up = r as f32 / h;
                        let half = ((1.0 - up) * 3.4) as i32;
                        for ix in -half..=half {
                            let gleam = if ix < 0 { 1.1 } else { 0.62 } + 0.25 * (t * 2.0 + r as f32 * 0.5 + k as f32).sin();
                            self.dot(x + mx + ix as f32 + lean * r as f32, foot - r as f32, tone.map(|c| c * gleam));
                        }
                    }
                }
            }
            Sight::Ruins => {
                let stone = [0.62, 0.56, 0.46];
                self.block(x - 21.0, y + 7.0, 42, 3, stone);
                self.block(x - 18.0, y - 9.0, 36, 2, stone);
                for i in 0..5 {
                    self.block(x - 14.0 + i as f32 * 3.0, y - 10.0 - i as f32, 28 - i * 6, 1, stone);
                }
                for px in [-17.0, -9.0, 6.0, 14.0] {
                    self.block(x + px, y - 7.0, 3, 14, stone.map(|c| c * 0.86));
                    self.block(x + px, y - 7.0, 1, 14, stone);
                }
                let glow = 0.8 + 0.2 * (t * 1.4).sin();
                self.block(x - 4.0, y - 4.0, 8, 11, c.map(|c| c * glow));
                self.field.glow(x - self.cx, y - self.cy, 18.0, c, 0.5 * glow);
            }
            Sight::Dragon => {
                let breath = (t * 1.1).sin();
                // 渦を巻いて眠る体。外側ほど細い尾になる。
                for i in 0..150 {
                    let u = i as f32 / 150.0;
                    let a = 0.6 + u * TAU * 1.55;
                    let r = 4.0 + u * 13.0;
                    let thick = 3.6 - 2.6 * u + 0.25 * breath;
                    let scale = if i % 6 < 3 { 1.0 } else { 0.74 };
                    self.disc(x + a.cos() * r * 1.55, y + 1.0 + a.sin() * r * 0.72, thick, |_, dy| c.map(|c| c * scale * (0.92 - 0.10 * dy)));
                }
                self.disc(x - 1.0, y - 1.0, 4.2, |_, dy| [1.0, 0.52, 0.34].map(|c| c * (1.0 - 0.06 * dy)));
                self.block(x - 9.0, y, 6, 3, [1.0, 0.52, 0.34]);
                self.block(x - 3.0, y - 2.0, 3, 1, [0.10, 0.04, 0.04]);
                self.block(x + 1.0, y - 7.0, 1, 3, [1.0, 0.90, 0.70]);
                self.block(x + 3.0, y - 6.0, 1, 3, [1.0, 0.90, 0.70]);
                for k in 0..5 {
                    let p = (t * 0.35 + k as f32 * 0.2).fract();
                    self.dot(x - 10.0 - p * 9.0, y - p * 7.0 + (t * 2.0 + k as f32).sin(), [1.0, 0.72, 0.42].map(|c: f32| c * (1.0 - p)));
                }
            }
        }
    }
}
