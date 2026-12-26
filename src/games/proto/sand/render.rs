//! 砂 — 描画 (読み取り専用)。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::dot_field::{DotField, Rgb};
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, QUIET, TEXT};
use crate::input::ClickState;

use super::logic::{Ball, State, FLASH_STEPS, HAND_Y, LINE, RAINBOW, W};
use super::RESTART;

const HEADER: u16 = 3;
const BACK: Rgb = [0.045, 0.05, 0.06];
const WALL: Rgb = [0.32, 0.29, 0.26];

fn hue(color: u8, spin: f32) -> Rgb {
    match color {
        1 => [0.96, 0.36, 0.30],
        2 => [0.98, 0.78, 0.28],
        3 => [0.24, 0.72, 0.66],
        4 => [0.46, 0.45, 0.92],
        5 => [0.93, 0.55, 0.80],
        _ => {
            let c = |o: f32| 0.62 + 0.38 * (spin + o).sin();
            [c(0.0), c(2.1), c(4.2)]
        }
    }
}

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 34);
    header(s, f, area);
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER);
    compose(s, field).present(f, field);
    if s.drops == 0 && s.over.is_none() {
        let y = field.height / 2;
        ui::text(f, ui::row(field, y), Line::from(ui::bold("滑らせて、離すと落ちる", TEXT)), Alignment::Center);
        ui::text(f, ui::row(field, y + 2), Line::from(ui::span("同じ色を 壁から壁へ", QUIET)), Alignment::Center);
    }
    if let Some(age) = s.over.filter(|&a| a > 30) {
        result(s, f, field, cs, age);
    }
    // ボタンを出している間は面を手放す。指を面が受け取るとボタンに届かない。
    s.over.is_none().then_some(field)
}

fn comma(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let best = if s.record { ui::bold(format!("最高 {} ", comma(s.best)), GOLD) } else { ui::span(format!("最高 {} ", comma(s.best)), QUIET) };
    ui::text(f, ui::row(area, 0), Line::from(best), Alignment::Right);
    let mut score = vec![ui::bold(format!(" {}", comma(s.score)), TEXT)];
    if s.gained.1 > 0 {
        let tone = if s.chain > 1 { GOLD } else { TEXT };
        score.push(ui::bold(format!("  +{}", comma(s.gained.0)), tone));
        if s.chain > 1 {
            score.push(ui::bold(format!("  {}連鎖", s.chain), GOLD));
        }
    }
    ui::text(f, ui::row(area, 1), Line::from(score), Alignment::Left);
    let mut next = vec![ui::span(" 次 ", QUIET)];
    for b in s.queue {
        next.push(ui::span(if b.r > 10.8 { "●" } else { "•" }, ui::color(hue(b.color, 0.0))));
        next.push(ui::span(" ", FAINT));
    }
    ui::text(f, ui::row(area, 2), Line::from(next), Alignment::Left);
}

fn result(s: &State, f: &mut Frame, field: Rect, cs: &mut ClickState, age: u32) {
    let y = field.height / 3;
    let title = if s.record { ui::bold("自己ベスト", GOLD) } else { ui::bold("あふれた", ALERT) };
    ui::text(f, ui::row(field, y), Line::from(title), Alignment::Center);
    ui::text(f, ui::row(field, y + 1), Line::from(ui::bold(comma(s.score), TEXT)), Alignment::Center);
    if s.best_chain > 1 {
        ui::text(f, ui::row(field, y + 2), Line::from(ui::span(format!("最大 {}連鎖", s.best_chain), QUIET)), Alignment::Center);
    }
    if age > 45 && y + 7 < field.height {
        let button = ui::centered(Rect::new(field.x, field.y + y + 4, field.width, 3), 20);
        ui::button(f, button, cs, RESTART, GOLD, vec![Line::from(ui::bold("もう一度", GOLD))]);
    }
}

fn compose(s: &State, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    let (fw, fh) = (field.width() as i32, field.height() as i32);
    s.field_w.set(fw as f32);
    s.room.set(fh);
    let x0 = (fw - W) / 2;
    // 途中で画面が低くなった時は底を合わせ、上の空きを切る。
    let y0 = fh - s.h + if s.thud > 5 { 1 } else { 0 };
    let hand_y = (y0 as f32 + HAND_Y).max(HAND_Y);
    let time = s.clock as f32 / 10.0;
    let sinking = if s.over.is_some() { 0.45 } else { 1.0 };

    for y in 0..fh {
        for x in 0..fw {
            let inside = (x0..x0 + W).contains(&x);
            field.set(x, y, if inside { BACK } else { WALL });
        }
    }
    let danger = s.danger();
    let near = ((LINE + 26 - s.peak()) as f32 / 26.0).clamp(0.0, 1.0);
    let glow = 0.25 + 0.35 * near + danger * (0.4 + 0.3 * (time * 3.0).sin());
    for x in (0..W).step_by(4) {
        field.set(x0 + x, y0 + LINE, [0.95 * glow, 0.30 * glow, 0.26 * glow]);
    }

    for (i, &g) in s.grain.iter().enumerate() {
        if g == 0 {
            continue;
        }
        let (x, y) = (i as i32 % W, i as i32 / W);
        let top = y > 0 && s.grain[i - W as usize] == 0;
        let level = (0.78 + s.shade[i] as f32 / 255.0 * 0.34) * if top { 1.22 } else { 1.0 } * sinking;
        field.set(x0 + x, y0 + y, hue(g, time * 0.8 + x as f32 * 0.12 + y as f32 * 0.07).map(|c| c * level));
    }
    if let Some(flash) = &s.flash {
        // 左の壁から右の壁へ、つながった道を光が走る。
        let head = flash.age as f32 / FLASH_STEPS as f32 * (W as f32 + 60.0);
        for &i in &flash.cells {
            let (x, y) = (i as i32 % W, i as i32 / W);
            let behind = head - x as f32;
            if behind > 0.0 {
                let white = if behind < 22.0 { 1.0 } else { 0.55 };
                let base = hue(s.grain[i as usize], time);
                field.set(x0 + x, y0 + y, base.map(|c| c + (1.0 - c) * white));
            }
        }
    }

    if s.over.is_none() {
        let tone = hue(s.hand.color, time * 1.5);
        let landing = (0..s.h).find(|&y| s.cell(s.aim as i32, y).is_some_and(|i| s.grain[i] != 0)).unwrap_or(s.h);
        for y in ((hand_y - y0 as f32 + s.hand.r) as i32 + 4..landing).step_by(5) {
            for d in 0..2 {
                field.set(x0 + s.aim as i32, y0 + y + d, tone.map(|c| c * 0.42));
            }
        }
        let small = if s.falling.is_some() { 0.8 } else { 1.0 };
        draw_ball(&mut field, x0 as f32 + s.aim, hand_y, s.hand, small, time);
    }
    if let Some(b) = s.falling {
        draw_ball(&mut field, x0 as f32 + b.x, y0 as f32 + b.y, b.ball, 1.0, time);
    }
    for p in &s.sparks {
        let c = hue(p.color, time + p.x * 0.1).map(|c| (c * 1.25) * (0.3 + p.life));
        field.set(x0 + p.x as i32, y0 + p.y as i32, c);
    }
    field
}

fn draw_ball(field: &mut DotField, x: f32, y: f32, ball: Ball, scale: f32, time: f32) {
    let r = ball.r * scale;
    let reach = r.ceil() as i32;
    for iy in -reach..=reach {
        for ix in -reach..=reach {
            let d = ((ix * ix + iy * iy) as f32).sqrt();
            if d > r {
                continue;
            }
            // 左上から光が当たった丸みを、粒のむらの上に乗せる。
            let lit = 1.06 - 0.34 * (d / r).powi(3) - 0.10 * (ix + iy) as f32 / r;
            let grain = 0.92 + 0.16 * ((ix * 7 + iy * 13).rem_euclid(5) as f32 / 4.0);
            let spin = if ball.color == RAINBOW { time * 1.5 + (ix + iy) as f32 * 0.18 } else { 0.0 };
            field.set((x + ix as f32) as i32, (y + iy as f32) as i32, hue(ball.color, spin).map(|c| c * lit * grain));
        }
    }
}
