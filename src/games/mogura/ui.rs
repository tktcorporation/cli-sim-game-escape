//! もぐら — 文字とボタンの描画。絵は `render.rs` が点描で描く。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::{Color, Modifier, Style};
use ratzilla::ratatui::text::{Line, Span};
use ratzilla::ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratzilla::ratatui::Frame;

use crate::dot_field::Rgb;
use crate::input::ClickState;
use crate::widgets::Clickable;

pub const TEXT: Color = Color::Rgb(236, 228, 212);
pub const QUIET: Color = Color::Rgb(140, 142, 146);
pub const FAINT: Color = Color::Rgb(74, 78, 84);
pub const GOLD: Color = Color::Rgb(255, 196, 92);
pub const AIR: Color = Color::Rgb(112, 206, 240);
pub const GOOD: Color = Color::Rgb(120, 226, 170);

pub fn color(c: Rgb) -> Color {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    Color::Rgb(r, g, b)
}

pub fn row(area: Rect, y: u16) -> Rect {
    Rect::new(area.x, area.y + y.min(area.height.saturating_sub(1)), area.width, 1)
}

pub fn text(f: &mut Frame, area: Rect, line: Line<'_>, align: Alignment) {
    f.render_widget(Paragraph::new(line).alignment(align), area);
}

/// 絵の上に重ねる一行。絵に埋もれないよう、文字の幅だけ下地を敷く。
pub fn label(f: &mut Frame, field: Rect, y: u16, line: Line<'_>) {
    let width = (line.width() as u16 + 2).min(field.width);
    let at = Rect::new(field.x + (field.width - width) / 2, field.y + y.min(field.height.saturating_sub(1)), width, 1);
    f.render_widget(Paragraph::new(line).alignment(Alignment::Center).style(Style::default().bg(Color::Rgb(12, 12, 16))), at);
}

pub fn span(s: impl Into<String>, color: Color) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(color))
}

pub fn bold(s: impl Into<String>, color: Color) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(color).add_modifier(Modifier::BOLD))
}

/// 枠つきのボタン。`lines` は枠の中に中央揃えで並ぶ。
pub fn button(f: &mut Frame, area: Rect, cs: &mut ClickState, action: u16, edge: Color, lines: Vec<Line<'static>>) {
    let block = Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::default().fg(edge));
    Clickable::new(Paragraph::new(lines).alignment(Alignment::Center).block(block), action).render(f, area, cs);
}

/// 横に等分した矩形。余りは左から1桁ずつ配る。
pub fn split(area: Rect, n: u16) -> Vec<Rect> {
    let (w, extra) = (area.width / n, area.width % n);
    (0..n)
        .scan(area.x, |x, i| {
            let width = w + u16::from(i < extra);
            let r = Rect::new(*x, area.y, width, area.height);
            *x += width;
            Some(r)
        })
        .collect()
}

/// 中央に寄せた、幅の上限つきの矩形。
pub fn centered(area: Rect, max_width: u16) -> Rect {
    let width = area.width.min(max_width);
    Rect::new(area.x + (area.width - width) / 2, area.y, width, area.height)
}
