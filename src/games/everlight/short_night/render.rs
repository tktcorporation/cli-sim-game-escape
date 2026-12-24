//! 短夜 — 描画 (読み取り専用)。夜の戦場と「灯の木」の2画面。

use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::{Color, Modifier, Style};
use ratzilla::ratatui::text::{Line, Span};
use ratzilla::ratatui::widgets::{Block, Paragraph};
use ratzilla::ratatui::Frame;

use crate::dot_field::{mix, DotField, Rgb};
use crate::input::ClickState;
use crate::widgets::Clickable;

use super::super::actions;
use super::super::render::{
    gauge_line, leave_battlefield, register_steering, DANGER_COLOR, DIM_COLOR, GROWTH_COLOR, LIGHT_COLOR, QUIET_COLOR,
    READY_COLOR,
};
use super::super::scene::{self, View, DANGER, EMBER, FLAME, FLAME_CORE, NIGHT};
use super::super::state::EnemyKind;
use super::logic::{beams, Night, Node, ShortNight, BURST_TICKS, EMBER_REST_TICKS};

const HEADER_ROWS: u16 = 3;
/// 木の下に置く、効果の1行と「次の夜へ」のボタン。
const FOOTER_ROWS: u16 = 5;
/// 木を横へ広げすぎない。枝の間が離れると、どの節が繋がるか読めなくなる。
const TREE_MAX_WIDTH: u16 = 66;

pub fn render(game: &ShortNight, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>) {
    if area.width < 12 || area.height < HEADER_ROWS + FOOTER_ROWS + 5 {
        leave();
        return;
    }
    match &game.night {
        Some(night) => render_night(game, night, f, area, click_state),
        None => render_tree(game, f, area, click_state),
    }
}

fn row(area: Rect, y: u16) -> Rect {
    Rect::new(area.x, area.y + y, area.width, 1)
}

// ── 夜 ──────────────────────────────────────────────────────────

fn render_night(game: &ShortNight, night: &Night, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>) {
    let ratio = night.oil / night.oil_max;
    let low = night.oil < 5.0;
    let color = if low || night.leak_flash > 0 { DANGER_COLOR } else { LIGHT_COLOR };
    let amount = format!(" {:.0}秒", night.oil.ceil());
    f.render_widget(Paragraph::new(gauge_line(" 灯 ", ratio, &amount, area.width, color, color)), row(area, 1));
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" 火種 ", Style::default().fg(QUIET_COLOR)),
            Span::styled(
                format!("+{}", night.gained),
                Style::default().fg(GROWTH_COLOR).add_modifier(Modifier::BOLD),
            ),
        ])),
        row(area, 2),
    );
    let quit = Rect::new(area.x + area.width - 11, area.y + 2, 10, 1);
    Clickable::new(
        Paragraph::new(Span::styled("切り上げる", Style::default().fg(DIM_COLOR))),
        actions::SHORT_NIGHT_END,
    )
    .render(f, quit, &mut click_state.borrow_mut());

    let field_area = Rect::new(area.x, area.y + HEADER_ROWS, area.width, area.height - HEADER_ROWS);
    // 灯が消えた後もなぞる操作として受け続ける。ここで切ると、消え際に置いた
    // 指がただのタップになり、次に現れる木を押してしまう。
    register_steering(f, field_area, &mut click_state.borrow_mut(), true);
    compose_night(game, night, field_area).present(f, field_area);

    if !night.steered {
        let gap = if night.ticks % 10 < 5 { " " } else { "  " };
        let hint = row(field_area, (field_area.height as f64 * 0.76) as u16);
        f.render_widget(
            Paragraph::new(Span::styled(format!("◀{gap}照らして焼く{gap}▶"), Style::default().fg(READY_COLOR)))
                .alignment(Alignment::Center),
            hint,
        );
    }
}

fn between(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn compose_night(game: &ShortNight, night: &Night, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    let alpha = game.frame_alpha;
    let shake = if night.leak_flash > 0 {
        let phase = (night.ticks as f64 + alpha) * 5.0;
        (phase.sin() * 0.35 * night.leak_flash as f64, (phase * 1.7).cos() * 0.2 * night.leak_flash as f64)
    } else {
        (0.0, 0.0)
    };
    let view = View::new(&field, shake);
    let time = (game.clock as f64 + alpha) as f32;
    let x = between(night.prev_x, night.x, alpha);
    let half = game.progress.half_width();
    // 油が残り少なくなると光が細り、尽きると消える。
    let light = match night.afterglow {
        Some(_) => 0.0,
        None => scene::smoothstep(0.0, 6.0, night.oil as f32),
    };

    scene::draw_stars(&mut field, time);
    if night.moon_felled {
        draw_dawn(&mut field, night, alpha);
    }
    draw_chain(&mut field, night);
    let centers = beams(x, &game.progress);
    if night.afterglow.is_none() {
        for &c in &centers {
            scene::draw_beam(&mut field, &view, c, half, light, time);
        }
    }
    for s in &night.shades {
        let at = (between(s.prev.0, s.x, alpha), between(s.prev.1, s.y, alpha));
        if s.oily {
            let (gx, gy) = view.at(at);
            field.glow(gx, gy, view.len(7.0), FLAME, 0.6);
        }
        if s.lit || s.burning > 0 {
            // 焼かれている体から火の粉が立つ。
            let (gx, gy) = view.at(at);
            let r = view.len(s.kind.radius()) * 1.6;
            for i in 0..5 {
                let t = (time * 0.35 + scene::hash(s.id as i32, i)).fract();
                let a = scene::hash(i, s.id as i32) * 2.0 - 1.0;
                field.add((gx + a * r) as i32, (gy - t * r * 2.2) as i32, EMBER, 0.9 * (1.0 - t));
            }
        }
        let moon = s.kind == EnemyKind::FullMoonBoss;
        let shade = scene::Shade {
            kind: s.kind,
            id: s.id,
            at,
            lit: if s.lit { 1.0 } else if s.burning > 0 || moon { 0.55 } else { 0.0 },
            hurt: false,
            health: (s.hp / s.max_hp).clamp(0.0, 1.0) as f32,
        };
        scene::draw_shade(&mut field, &view, &shade, time);
    }
    for (i, e) in night.embers.iter().enumerate() {
        let at = (between(e.prev.0, e.x, alpha), between(e.prev.1, e.y, alpha));
        let size = match e.value {
            0..=2 => 1.7,
            3..=9 => 2.3,
            _ => 3.0,
        };
        let fading = !e.caught && e.rest_ticks < EMBER_REST_TICKS / 2;
        let alive = if fading { 0.35 + 0.45 * (time * 2.2).sin().abs() } else { 1.0 };
        scene::draw_ember(&mut field, &view, at, size, alive, time + i as f32);
    }
    for b in &night.bursts {
        let t = ((BURST_TICKS - b.ticks_left) as f64 + alpha) / BURST_TICKS as f64;
        scene::draw_burst(&mut field, &view, (b.x, b.y), b.radius, scene::rgb_of(b.kind.color()), t.min(1.0) as f32);
    }
    if let Some((mx, my, left)) = night.meteor {
        let (cx, cy) = view.at((mx, my));
        let t = 1.0 - left as f32 / BURST_TICKS as f32;
        // 空から着弾点へ引く光の筋と、広がる輪。
        let tail = (cy * (1.0 - t)) as i32;
        for i in 0..tail {
            field.add((cx + i as f32 * 0.35) as i32, cy as i32 - i, FLAME_CORE, 0.9 * (1.0 - i as f32 / tail.max(1) as f32));
        }
        field.glow(cx, cy, view.len(15.0) * (0.5 + 0.5 * t), FLAME, 1.2 * (1.0 - t));
        scene::ring(&mut field, (cx, cy), view.len(15.0) * (0.4 + 0.6 * t), FLAME_CORE, 1.0 - t);
    }
    for &c in &centers {
        scene::draw_lantern(&mut field, &view, c, light, night.leak_flash > 0, time);
    }

    if let Some(left) = night.afterglow {
        if !night.moon_felled {
            field.dim(0.25 + 0.03 * left as f32);
        }
        let size = (field.width() / 34).clamp(2, 7) as i32;
        let (cx, cy) = (field.width() as i32 / 2, field.height() as i32 * 2 / 5);
        draw_number(&mut field, cx, cy, night.gained, size, FLAME, 1.0);
    }
    field
}

/// 連なりの数を、戦場の奥に大きく薄く出す。目を戦場から離さずに読める。
fn draw_chain(field: &mut DotField, night: &Night) {
    if night.chain < 8 || night.afterglow.is_some() {
        return;
    }
    let size = (field.width() / 28).clamp(2, 9) as i32 + (night.chain / 25).min(3) as i32;
    let fresh = night.chain_left as f32 / 12.0;
    let (cx, cy) = (field.width() as i32 / 2, field.height() as i32 / 3);
    draw_number(field, cx, cy, night.chain as u64, size, mix(NIGHT, FLAME, night.chain as f32 / 60.0), 0.10 + 0.22 * fresh);
}

/// 夜明け。地平から光が満ちてくる。
fn draw_dawn(field: &mut DotField, night: &Night, alpha: f64) {
    let left = night.afterglow.unwrap_or(0) as f32 - alpha as f32;
    let t = (1.0 - left / 42.0).clamp(0.0, 1.0);
    let (w, h) = (field.width() as i32, field.height() as i32);
    for y in 0..h {
        let up = 1.0 - y as f32 / h as f32;
        let level = (t * 1.5 - up).clamp(0.0, 1.0);
        if level <= 0.0 {
            continue;
        }
        let sky = mix([0.95, 0.35, 0.30], [1.0, 0.80, 0.50], level);
        for x in 0..w {
            let on = if crate::dot_field::dither(x, y) < level { 0.55 } else { 0.12 };
            field.add(x, y, sky, on * level);
        }
    }
}

/// 3×5 の点で数字を描く。`size` は1画素を何点で描くか。
fn draw_number(field: &mut DotField, cx: i32, cy: i32, value: u64, size: i32, color: Rgb, strength: f32) {
    const GLYPHS: [u16; 10] = [
        0b111_101_101_101_111,
        0b010_110_010_010_111,
        0b111_001_111_100_111,
        0b111_001_111_001_111,
        0b101_101_111_001_001,
        0b111_100_111_001_111,
        0b111_100_111_101_111,
        0b111_001_001_010_010,
        0b111_101_111_101_111,
        0b111_101_111_001_111,
    ];
    let digits: Vec<usize> = value.to_string().bytes().map(|b| (b - b'0') as usize).collect();
    let width = digits.len() as i32 * 4 * size - size;
    for (i, &d) in digits.iter().enumerate() {
        for bit in 0..15 {
            if GLYPHS[d] >> (14 - bit) & 1 == 0 {
                continue;
            }
            let x0 = cx - width / 2 + (i as i32 * 4 + bit % 3) * size;
            let y0 = cy - size * 5 / 2 + bit / 3 * size;
            for dy in 0..size {
                for dx in 0..size {
                    field.add(x0 + dx, y0 + dy, color, strength);
                }
            }
        }
    }
}

// ── 灯の木 ──────────────────────────────────────────────────────

fn render_tree(game: &ShortNight, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>) {
    leave_battlefield_controls();
    let p = &game.progress;
    let mut head = vec![
        Span::styled(" 火種 ", Style::default().fg(QUIET_COLOR)),
        Span::styled(format!("{}", p.embers), Style::default().fg(GROWTH_COLOR).add_modifier(Modifier::BOLD)),
    ];
    if let Some(last) = game.last {
        let color = if last.is_best { LIGHT_COLOR } else { DIM_COLOR };
        head.push(Span::styled(format!("  +{}", last.gained), Style::default().fg(color)));
        if last.is_best && p.nights > 1 {
            head.push(Span::styled(" 最高", Style::default().fg(color)));
        }
    }
    f.render_widget(Paragraph::new(Line::from(head)), row(area, 1));
    let leave = Rect::new(area.x + area.width - 5, area.y + 1, 4, 1);
    Clickable::new(
        Paragraph::new(Span::styled("拠点", Style::default().fg(DIM_COLOR))),
        actions::SHORT_NIGHT_LEAVE,
    )
    .render(f, leave, &mut click_state.borrow_mut());

    let width = area.width.min(TREE_MAX_WIDTH);
    let tree = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + HEADER_ROWS,
        width,
        area.height - HEADER_ROWS - FOOTER_ROWS,
    );
    compose_tree(game, tree).present(f, tree);
    for node in Node::ALL {
        render_node(game, node, f, tree, click_state);
    }

    let effect = match game.focus {
        Some(node) if p.reachable(node) || node == Node::Moon => node.effect(),
        _ => "",
    };
    f.render_widget(
        Paragraph::new(Span::styled(effect, Style::default().fg(QUIET_COLOR))).alignment(Alignment::Center),
        row(area, area.height - FOOTER_ROWS),
    );
    let go = Rect::new(tree.x + 1, area.y + area.height - FOOTER_ROWS + 1, tree.width - 2, 3);
    let label = match p.dawn {
        Some(n) => format!("{n}夜目に夜が明けた　もう一夜"),
        None => format!("第{}夜へ", p.nights + 1),
    };
    Clickable::new(
        Paragraph::new(vec![Line::from(""), Line::from(label), Line::from("")])
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::Black).bg(LIGHT_COLOR).add_modifier(Modifier::BOLD)),
        actions::SHORT_NIGHT_GO,
    )
    .render(f, go, &mut click_state.borrow_mut());
}

/// 木の画面では灯を動かせない。面は木の描画に使い続けるので消さない。
fn leave_battlefield_controls() {
    super::super::render::export_steer_rect_to_js(None);
}

pub fn leave() {
    leave_battlefield();
}

/// 節の占める区画。3列×5段に等分する。
fn slot(tree: Rect, node: Node) -> Rect {
    let (col, level) = node.place();
    let edge = |len: u16, parts: u16, i: u16| (len as u32 * i as u32 / parts as u32) as u16;
    let (x0, x1) = (edge(tree.width, 3, col), edge(tree.width, 3, col + 1));
    let (y0, y1) = (edge(tree.height, 5, level), edge(tree.height, 5, level + 1));
    Rect::new(tree.x + x0, tree.y + y0, x1 - x0, y1 - y0)
}

/// 灯の下に置く文字の行数 (名前と値段)。
const LABEL_ROWS: u16 = 2;

fn render_node(game: &ShortNight, node: Node, f: &mut Frame, tree: Rect, click_state: &Rc<RefCell<ClickState>>) {
    let p = &game.progress;
    let open = p.reachable(node);
    let area = slot(tree, node);
    if !open && node != Node::Moon {
        return;
    }
    let ready = p.affordable(node);
    let name_color = if ready { READY_COLOR } else if open { QUIET_COLOR } else { DIM_COLOR };
    let mut name = Style::default().fg(name_color);
    if game.focus == Some(node) {
        name = name.add_modifier(Modifier::UNDERLINED);
    }
    let price = match p.cost(node) {
        // 選んだ節は値段がボタンになる。もう1度押せば買えることを形で見せる。
        Some(cost) if ready && game.focus == Some(node) => Line::from(Span::styled(
            format!(" {cost} "),
            Style::default().fg(Color::Black).bg(GROWTH_COLOR).add_modifier(Modifier::BOLD),
        )),
        Some(cost) if open => Line::from(Span::styled(
            format!("{cost}"),
            Style::default().fg(if ready { GROWTH_COLOR } else { DIM_COLOR }),
        )),
        _ => Line::from(""),
    };
    let labels = Rect::new(area.x, area.y + area.height.saturating_sub(LABEL_ROWS), area.width, LABEL_ROWS.min(area.height));
    f.render_widget(
        Paragraph::new(vec![Line::from(Span::styled(node.name(), name)), price]).alignment(Alignment::Center),
        labels,
    );
    // 押せる範囲は区画の全体。小さな灯を狙わせない。
    Clickable::new(Block::default(), actions::SHORT_NIGHT_NODE_BASE + node.index() as u16).render(
        f,
        area,
        &mut click_state.borrow_mut(),
    );
}

fn compose_tree(game: &ShortNight, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    if area.width == 0 || area.height == 0 {
        return field;
    }
    let p = &game.progress;
    let time = (game.clock as f64 + game.frame_alpha) as f32;
    let per = (field.width() as f32 / area.width as f32, field.height() as f32 / area.height as f32);
    let center = |node: Node| {
        let s = slot(area, node);
        let lamp_rows = s.height.saturating_sub(LABEL_ROWS).max(1) as f32;
        (
            ((s.x - area.x) as f32 + s.width as f32 / 2.0) * per.0,
            ((s.y - area.y) as f32 + lamp_rows / 2.0) * per.1,
            (lamp_rows * per.1 * 0.42).min(s.width as f32 * per.0 * 0.3),
        )
    };
    scene::draw_stars(&mut field, time);

    // 枝。火が通った枝は暖かく、これから伸ばせる枝は暗い点で先を示す。
    for node in Node::ALL {
        let (x1, y1, r1) = center(node);
        for from in node.roots() {
            let (x0, y0, r0) = center(from);
            let lit = p.level(from) > 0;
            if !lit && !p.reachable(from) && node != Node::Moon {
                continue;
            }
            let grown = lit && p.level(node) > 0;
            let (dx, dy) = (x1 - x0, y1 - y0);
            let len = dx.hypot(dy);
            let steps = (len / 2.0) as i32;
            for i in 0..=steps {
                let along = i as f32 * 2.0;
                if along < r0 * 1.3 || along > len - r1 * 1.3 {
                    continue;
                }
                let t = along / len;
                let sway = (t * PI).sin() * (time * 0.05 + x0).sin() * 1.2;
                let (color, strength) = if grown {
                    // 根から先へ火が昇っていく。
                    let flow = ((t * 3.0 - time * 0.09).rem_euclid(1.0)).powi(4);
                    (FLAME, 0.35 + 0.65 * flow)
                } else if lit {
                    (FLAME, 0.22)
                } else {
                    (NIGHT, 0.12)
                };
                field.add((x0 + dx * t + sway) as i32, (y0 + dy * t) as i32, color, strength);
            }
        }
    }

    // 枝が文字の裏を通ると読みにくいので、名前と値段の下だけ枝を途切れさせる。
    for node in Node::ALL.into_iter().filter(|&n| p.reachable(n) || n == Node::Moon) {
        let (s, (cx, _, r)) = (slot(area, node), center(node));
        let bottom = ((s.y + s.height - area.y) as f32 * per.1) as i32;
        for y in bottom - (LABEL_ROWS as f32 * per.1) as i32..bottom {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                field.cover(x, y, [0.0; 3], 1.0);
            }
        }
    }

    for node in Node::ALL {
        let (cx, cy, r) = center(node);
        if node == Node::Moon {
            draw_moon(&mut field, (cx, cy), r * 1.15, p, time);
            continue;
        }
        if !p.reachable(node) {
            field.add(cx as i32, cy as i32, NIGHT, 0.35);
            continue;
        }
        let level = p.level(node) as f32 / node.max_level() as f32;
        let ready = p.affordable(node);
        // 段の数だけ輪を区切り、伸ばしたぶんを火の色で埋める。
        let max = node.max_level() as f32;
        let steps = (r * TAU * 1.1) as i32;
        for i in 0..steps {
            let turn = i as f32 / steps as f32;
            let segment = (turn * max).fract();
            if max > 1.0 && !(0.10..0.90).contains(&segment) {
                continue;
            }
            let a = turn * TAU - PI / 2.0;
            let (x, y) = ((cx + a.cos() * r).round() as i32, (cy + a.sin() * r).round() as i32);
            let filled = turn < level;
            field.add(x, y, if filled { FLAME } else { NIGHT }, if filled { 0.95 } else { 0.28 });
        }
        if ready {
            field.glow(cx, cy, r * 1.7, FLAME, 0.28 + 0.16 * (time * 0.55).sin());
        }
        draw_flame(&mut field, (cx, cy), r * (0.42 + 0.35 * level), if level > 0.0 { 1.0 } else { 0.0 }, ready, time);
    }
    field
}

/// 節の中の火。まだ点けていない節は、芯だけが暗く見える。
fn draw_flame(field: &mut DotField, (cx, cy): (f32, f32), size: f32, lit: f32, ready: bool, time: f32) {
    if lit > 0.0 {
        field.glow(cx, cy, size * 2.2, FLAME, 0.45);
    }
    let color = if lit > 0.0 {
        FLAME_CORE
    } else if ready {
        mix(NIGHT, FLAME, 0.6)
    } else {
        NIGHT.map(|c| c * 0.4)
    };
    let reach = (size * 1.4).ceil() as i32;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let (u, v) = (dx as f32 / size, dy as f32 / size);
            let tip = ((0.25 - v) / 1.35).clamp(0.0, 1.0);
            let sway = (time * 0.7 + v * 3.0 + cx).sin() * 0.18 * tip * lit;
            let inside = if v > 0.25 {
                u * u + (v - 0.25).powi(2) <= 0.49
            } else {
                tip < 1.0 && (u - sway).abs() <= 0.7 * (1.0 - tip).powf(0.8)
            };
            if inside {
                let edge = (u.abs() + (v - 0.25).max(0.0)).min(1.0);
                field.cover(cx.round() as i32 + dx, cy.round() as i32 + dy, mix(color, color.map(|c| c * 0.7), edge), 1.0);
            }
        }
    }
}

/// 目指す満月。枝が近づくほど明るくなる。
fn draw_moon(field: &mut DotField, (cx, cy): (f32, f32), r: f32, p: &super::logic::Progress, time: f32) {
    let near = Node::ALL.into_iter().filter(|&n| p.level(n) > 0).map(|n| 4 - n.place().1).max().unwrap_or(0) as f32 / 4.0;
    let risen = p.level(Node::Moon) > 0;
    let glow = if p.dawn.is_some() { FLAME } else if risen { DANGER } else { NIGHT };
    field.glow(cx, cy, r * 2.0, glow, 0.25 + 0.35 * near + 0.05 * (time * 0.3).sin());
    let body = 0.30 + 0.6 * near;
    let reach = r.ceil() as i32;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let (u, v) = (dx as f32 / r, dy as f32 / r);
            if u * u + v * v > 1.0 {
                continue;
            }
            let crater = [(-0.4, -0.35, 0.22), (0.45, 0.35, 0.18), (0.1, -0.6, 0.12), (-0.15, 0.45, 0.14)]
                .iter()
                .any(|&(x, y, r): &(f32, f32, f32)| (u - x).powi(2) + (v - y).powi(2) <= r * r);
            let shade = body * if crater { 0.6 } else { 1.0 } * (1.0 - 0.25 * (u + v).max(0.0));
            let tone = if p.dawn.is_some() { FLAME_CORE } else { [0.90, 0.92, 1.0] };
            field.cover(cx.round() as i32 + dx, cy.round() as i32 + dy, tone.map(|c| c * shade), 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::backend::TestBackend;
    use ratzilla::ratatui::Terminal;

    fn draw(game: &ShortNight, w: u16, h: u16) -> (String, Rc<RefCell<ClickState>>) {
        let cs = Rc::new(RefCell::new(ClickState::new()));
        cs.borrow_mut().terminal_cols = w;
        cs.borrow_mut().terminal_rows = h;
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| render(game, f, f.area(), &cs)).unwrap();
        (crate::tui_inspect::buffer_text(terminal.backend().buffer()), cs)
    }

    fn hits(cs: &Rc<RefCell<ClickState>>, w: u16, h: u16, id: u16) -> bool {
        (0..h).any(|y| (0..w).any(|x| cs.borrow().hit_test(x, y) == Some(id)))
    }

    #[test]
    fn every_open_node_can_be_pressed_on_a_phone_and_a_wide_screen() {
        let mut game = ShortNight::default();
        game.progress.levels = [1; super::super::logic::NODE_COUNT];
        for (w, h) in [(33, 30), (33, 38), (122, 41)] {
            let (text, cs) = draw(&game, w, h);
            for node in Node::ALL {
                assert!(hits(&cs, w, h, actions::SHORT_NIGHT_NODE_BASE + node.index() as u16), "{node:?} {w}x{h}");
                assert!(text.contains(node.name()), "{node:?} の名前が見えない {w}x{h}");
            }
            assert!(hits(&cs, w, h, actions::SHORT_NIGHT_GO));
        }
    }

    #[test]
    fn branches_not_grown_yet_stay_hidden_but_the_goal_is_shown() {
        let (text, _) = draw(&ShortNight::default(), 33, 38);
        assert!(text.contains(Node::Moon.name()), "目指す先は最初から見せる");
        assert!(text.contains(Node::Wick.name()));
        assert!(!text.contains(Node::Meteor.name()));
    }

    #[test]
    fn the_night_can_be_steered_everywhere_even_as_the_light_goes_out() {
        let mut game = ShortNight::default();
        game.start_night();
        let (_, cs) = draw(&game, 33, 38);
        let steerable = |cs: &Rc<RefCell<ClickState>>| {
            (0..33).all(|x| cs.borrow().hit_test(x, 20).and_then(actions::steer_ratio).is_some())
        };
        assert!(steerable(&cs));
        game.end_early();
        let (_, cs) = draw(&game, 33, 38);
        assert!(steerable(&cs), "消え際のタップが次の画面へ抜けてしまう");
    }

    #[test]
    fn rendering_never_panics_on_small_or_odd_sizes() {
        let mut game = ShortNight::default();
        for (w, h) in [(1, 1), (12, 13), (20, 14), (200, 60)] {
            draw(&game, w, h);
            game.start_night();
            for _ in 0..40 {
                game.tick();
            }
            draw(&game, w, h);
            game.end_early();
            game.tick();
        }
    }

    /// 木と夜の画面を文字で出す。`--ignored --nocapture` で実行する。
    #[test]
    #[ignore]
    fn dump_short_night() {
        let mut game = ShortNight::default();
        eprintln!("{}", draw(&game, 33, 38).0);
        game.start_night();
        game.steer(54.0);
        for _ in 0..80 {
            game.tick();
        }
        eprintln!("{}", draw(&game, 33, 38).0);
    }
}
