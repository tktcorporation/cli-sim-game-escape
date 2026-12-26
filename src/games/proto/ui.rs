//! 3本の試作が共有する、文字まわりの描画。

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
pub const ALERT: Color = Color::Rgb(255, 112, 88);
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

/// 試作用の「時間を進める」。遊びの操作と見分けがつくよう、一番下に控えめに置く。
pub fn skip_bar(f: &mut Frame, area: Rect, cs: &mut ClickState, action: u16, labels: &[String]) {
    let label = 9.min(area.width / 3);
    text(f, Rect::new(area.x, area.y, label, 1), Line::from(span(" 時間▶▶", FAINT)), Alignment::Left);
    let rest = Rect::new(area.x + label, area.y, area.width - label, 1);
    for ((name, rect), i) in labels.iter().zip(split(rest, labels.len() as u16)).zip(0..) {
        let look = Style::default().fg(QUIET).bg(Color::Rgb(26, 28, 34));
        let inner = Rect::new(rect.x, rect.y, rect.width.saturating_sub(1), 1);
        Clickable::new(Paragraph::new(format!("+{name}")).alignment(Alignment::Center).style(look), action + i).render(f, inner, cs);
    }
}

/// 一覧に並べる1本 (名前, ひとこと, 色, 操作ID)。
pub type Entry = (&'static str, &'static str, Color, u16);

/// 試作の一覧。`fresh` は大きく縦に、`others` は下に小さく横へ並べる。
pub fn render_picker(f: &mut Frame, area: Rect, cs: &mut ClickState, fresh: &[Entry], others: &[Entry]) {
    let body = centered(area, 44);
    text(f, row(area, 1), Line::from(bold("試作", TEXT)), Alignment::Center);
    let small = 3 * others.len().div_ceil(3) as u16;
    let room = area.height.saturating_sub(3 + small) / fresh.len() as u16;
    let height = room.clamp(3, 8);
    let mut y = area.y + 3;
    for &(name, hint, tone, id) in fresh {
        let mut lines = vec![Line::from(bold(name, tone)), Line::from(span(hint, QUIET))];
        for _ in 0..height.saturating_sub(4) / 2 {
            lines.insert(0, Line::default());
        }
        if y + height <= area.y + area.height {
            button(f, Rect::new(body.x, y, body.width, height), cs, id, tone, lines);
        }
        y += height;
    }
    y += u16::from(y + 1 + small <= area.y + area.height);
    if y + small <= area.y + area.height {
        for (line, three) in others.chunks(3).enumerate() {
            for (&(name, _, tone, id), r) in three.iter().zip(split(Rect::new(body.x, y + line as u16 * 3, body.width, 3), 3)) {
                button(f, r, cs, id, FAINT, vec![Line::from(bold(name, tone))]);
            }
        }
    }
}
