//! 自販機の塔 — 描画 (読み取り専用)。左が塔、右が階ごとの値札。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::{Color, Style};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratzilla::ratatui::Frame;

use super::album::{self, Mark};
use super::art::{self, Scene};
use super::data::*;
use super::logic::{Crate, State, Upgrade, FEST_FLOOR, FEST_RUSH};
use super::show::{yen, Page, Show, ROWS};
use super::sprite;
use super::{ALBUM, BULK, BUY, FEST, LEARN, MOVE, NOREN, SKIP, SKIPS, TAKE, UPGRADE};
use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::away::spell;
use crate::games::proto::jihan::art::{self as pen, Brush, WHITE};
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;
use crate::widgets::Clickable;

const HEADER: u16 = 3;
const TILES: u16 = 4;
/// 左上の「戻る」に空けておく幅。
const BACK: u16 = 8;

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 60);
    header(s, v, f, area, cs);
    let below = 1 + if v.page == Page::Tower && tiled(s) { TILES } else { 0 };
    let body = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - below);
    let foot = area.y + area.height - 1;
    ui::skip_bar(f, Rect::new(area.x, foot, area.width, 1), cs, SKIP, &SKIPS.map(spell));
    match v.page {
        Page::Tower => {
            if below > 1 {
                tiles(s, v, f, Rect::new(area.x, body.y + body.height, area.width, TILES), cs);
            }
            Some(tower(s, v, f, body, cs))
        }
        Page::Album => Some(book(s, v, f, body)),
        Page::Noren => {
            crate::dot_field::hide();
            noren(s, v, f, body, cs);
            None
        }
    }
}

/// 強化の段は、最初の1つが現れた時に初めて出る。
fn tiled(s: &State) -> bool {
    s.better[0] > 0 || s.open() > 1 || !s.offers().is_empty()
}

fn chip(f: &mut Frame, area: Rect, cs: &mut ClickState, action: u16, text: &str, look: Style) {
    Clickable::new(Paragraph::new(text).alignment(Alignment::Center).style(look), action).render(f, area, cs);
}

fn header(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let back = Color::Rgb(26, 28, 34);
    let mut right = area.x + area.width;
    let mut place = |f: &mut Frame, cs: &mut ClickState, action: u16, text: String, tone: Color, lit: bool| {
        let w = Line::from(text.as_str()).width() as u16 + 2;
        right = right.saturating_sub(w);
        let look = if lit { Style::default().fg(Color::Rgb(16, 14, 18)).bg(tone) } else { Style::default().fg(tone).bg(back) };
        chip(f, Rect::new(right, area.y, w, 1), cs, action, &text, look);
        right = right.saturating_sub(1);
    };
    if s.sticker_count() > 1 {
        place(f, cs, ALBUM, format!("★{}", s.sticker_count()), GOLD, v.page == Page::Album || v.fresh_sticker);
    }
    if s.noren > 0 || s.noren_ready() > 0 {
        let more = if s.noren_ready() > 0 { format!("のれん+{}", s.noren_ready()) } else { format!("のれん{}", s.noren) };
        place(f, cs, NOREN, more, ALERT, v.page == Page::Noren);
    }
    if s.machines() >= 30 {
        let much = match v.bulk {
            0 => "段まで".to_string(),
            n => format!("×{n}"),
        };
        place(f, cs, BULK, much, TEXT, v.bulk != 1);
    }
    // 呼び名は、左の「戻る」と右のボタンの間に収まる時だけ出す。
    let room = right.saturating_sub(area.x + BACK);
    let title = s.title();
    if Line::from(title).width() as u16 <= room {
        ui::text(f, Rect::new(area.x + BACK, area.y, room, 1), Line::from(ui::span(title, QUIET)), Alignment::Left);
    }
    let fever = s.fever();
    let pace = if fever > 1.0 { ui::bold(format!("  ×{fever:.0} +{}/秒", yen(v.rate)), ALERT) } else { ui::span(format!("  +{}/秒", yen(v.rate)), GOOD) };
    ui::text(f, ui::row(area, 1), Line::from(vec![ui::bold(format!("¥{}", yen(v.money)), GOLD), pace]), Alignment::Center);
    ui::text(f, ui::row(area, 2), Line::from(ui::span(v.news.clone(), QUIET)), Alignment::Center);
}

/// 塔の面と、右の値札。
fn tower(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Rect {
    let side = if area.width >= 48 { 14 } else { 10 };
    let field = Rect::new(area.x, area.y, area.width - side, area.height);
    v.rows.set(field.height as i32);
    let mut dots = DotField::for_area(field);
    let (w, h) = (dots.width() as i32, dots.height() as i32);
    let unit = h / field.height as i32;
    let scroll = v.scroll.round() as i32;
    let shown = (s.open() + 2).min(s.limit().max(s.open()));
    let time = v.time;
    let mut top_of_tower = h;
    for k in 0..shown {
        let foot = field.height as i32 - k as i32 * ROWS + scroll;
        let (y0, y1) = ((foot - ROWS) * unit, foot * unit);
        top_of_tower = top_of_tower.min(y0);
        if y1 <= 0 || y0 >= h {
            continue;
        }
        let mut brush = Brush { field: &mut dots, clip: (0, y0, w, y1) };
        if s.count[k] > 0 {
            let scene = Scene {
                floor: k,
                count: s.count[k],
                rank: rank(s.count[k]),
                time: time + k as f32 * 13.0,
                town: s.town,
                fever: s.fever() > 1.0,
                fest: s.fest > 0.0,
                flash: v.flash[k],
                queue: s.queue.is_some_and(|q| q.0 == k),
            };
            art::floor(&mut brush, &scene);
            if k == FEST_FLOOR && s.charge > 0.0 {
                drum(&mut brush, s, time);
            }
        } else {
            let near = if k == s.open() { (s.money / s.price(k)).min(1.0) as f32 } else { 0.0 };
            art::shadow(&mut brush, k, s.known(k), near, time, s.town);
        }
        let tag = Rect::new(field.x + field.width, (area.y as i32 + foot - ROWS).max(0) as u16, side, ROWS as u16);
        if foot - ROWS >= 0 && foot <= field.height as i32 {
            price_tag(s, v, f, tag, cs, k);
        }
    }
    above(s, &mut dots, top_of_tower, time);
    if s.fest > 0.0 {
        fireworks(&mut dots, time);
    }
    if s.fever() > 1.0 {
        rain(&mut dots, time);
    }
    guest(s, &mut dots, time);
    for p in &v.pops {
        burst(&mut dots, p);
    }
    dots.present(f, field);
    if let Some((title, line, tone, _)) = &v.toast {
        ui::label(f, field, 1, Line::from(ui::bold(title.clone(), ui::color(mix(*tone, WHITE, 0.2)))));
        if !line.is_empty() {
            ui::label(f, field, 2, Line::from(ui::span(line.clone(), TEXT)));
        }
    }
    field
}

fn price_tag(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState, k: usize) {
    let tone = ui::color(mix(TOWER[k].tone, WHITE, 0.15));
    let known = s.known(k);
    let n = v.amount(s, k);
    let price = s.price_of(k, n);
    let ready = s.can_build(k) && v.money >= price;
    let name = if known { TOWER[k].item } else { "？？？" };
    let next = RANKS.iter().find(|&&r| r > s.count[k]);
    let middle = match (s.count[k], next) {
        (0, _) => ui::span("", FAINT),
        (c, Some(r)) => ui::span(format!("{c}/{r}"), if ready { TEXT } else { QUIET }),
        (c, None) => ui::span(format!("{c}"), TEXT),
    };
    let lines = vec![
        Line::from(if ready { ui::bold(name, tone) } else { ui::span(name, if known && s.count[k] > 0 { tone } else { FAINT }) }),
        Line::from(middle),
        Line::from(ui::span(format!("¥{}", yen(price)), if ready { GOLD } else if s.can_build(k) { QUIET } else { FAINT })),
    ];
    let edge = if ready { if s.count[k] == 0 { GOLD } else { tone } } else { FAINT };
    let mut block = frame(edge);
    if s.sale > 0.0 && s.can_build(k) {
        block = block.title(ui::bold("3割引", ALERT));
    } else if n > 1 {
        block = block.title(ui::span(format!("+{n}"), TEXT));
    }
    Clickable::new(Paragraph::new(lines).alignment(Alignment::Center).block(block), BUY + k as u16).render(f, area, cs);
}

fn frame(edge: Color) -> Block<'static> {
    Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::default().fg(edge))
}

/// 強化・祭り・問屋の荷。
fn tiles(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    if let Some(cargo) = &s.cargo {
        for (&c, (r, i)) in cargo.iter().zip(ui::split(area, 3).into_iter().zip(0..)) {
            let (title, line, tone) = match c {
                Crate::Boost(k, by) => (TOWER[k].item.to_string(), format!("稼ぎ+{:.0}%", by / s.boost[k] * 100.0), ui::color(TOWER[k].tone)),
                Crate::Cheap(k) => (TOWER[k].item.to_string(), "2割引き".into(), ui::color(TOWER[k].tone)),
                Crate::Cash => ("小銭の箱".into(), format!("¥{}", yen(s.calm_rate() * 5_400.0)), GOLD),
                Crate::Lure => ("猫の鈴".into(), "客+10%".into(), ui::color(Guest::Cat.tone())),
            };
            let lines = vec![Line::from(ui::bold(title, tone)), Line::from(ui::span(line, TEXT))];
            let block = frame(GOLD).title(ui::span(["問屋", "どれか", "1つ"][i as usize], GOLD));
            Clickable::new(Paragraph::new(lines).alignment(Alignment::Center).block(block), TAKE + i).render(f, r, cs);
        }
        return;
    }
    let slots = if area.width >= 48 { 6 } else { 4 };
    let mut rects = ui::split(area, slots).into_iter();
    if s.fest_open() && s.charge >= 1.0 {
        let lines = vec![Line::from(ui::bold("祭り", ALERT)), Line::from(ui::span("1分間", TEXT))];
        let block = frame(ALERT).title(ui::bold(format!("×{FEST_RUSH:.0}"), ALERT));
        Clickable::new(Paragraph::new(lines).alignment(Alignment::Center).block(block), FEST).render(f, rects.next().unwrap(), cs);
    }
    for (rect, (i, (what, price))) in rects.zip(s.offers().into_iter().enumerate()) {
        let ready = v.money >= price;
        let (name, effect, tone) = match what {
            Upgrade::Better(k) => (short_item(k), "×2".to_string(), ui::color(TOWER[k].tone)),
            Upgrade::Sign => ("看板", "全部+30%".into(), GOLD),
            Upgrade::Tap => ("手売り", "×4".into(), TEXT),
            Upgrade::Bait => ("鈴", "客+25%".into(), ui::color(Guest::Cat.tone())),
            Upgrade::Frame => ("額縁", "★+1%".into(), GOLD),
        };
        let effect: String = if rect.width < 10 { effect.replace("全部", "") } else { effect };
        let lines = vec![
            Line::from(if ready { ui::bold(name, tone) } else { ui::span(name, QUIET) }),
            Line::from(ui::span(squeeze(price, rect.width - 2), if ready { GOLD } else { FAINT })),
        ];
        let block = frame(if ready { tone } else { FAINT }).title(ui::span(effect, if ready { TEXT } else { QUIET }));
        Clickable::new(Paragraph::new(lines).alignment(Alignment::Center).block(block), UPGRADE + i as u16).render(f, rect, cs);
    }
}

/// 狭い札に収まる値段。
fn squeeze(price: f64, room: u16) -> String {
    let full = yen(price);
    let brief = full.replacen(".00", "", 1).replacen(".0", "", 1);
    [format!("¥{full}"), format!("¥{brief}"), brief.clone()].into_iter().find(|t| Line::from(t.as_str()).width() as u16 <= room).unwrap_or(brief)
}

fn short_item(k: usize) -> &'static str {
    match TOWER[k].item {
        "カップ麺" => "麺",
        "かみなり" => "雷",
        "わたぐも" => "わた",
        "月のもち" => "もち",
        "うらがわ" => "うら",
        "はじまり" => "始まり",
        name => name,
    }
}

/// 塔より上の、まだ何も無い空。
fn above(s: &State, d: &mut DotField, end: i32, time: f32) {
    let level = s.open() as f32 + 2.0;
    let (up, low) = art::sky(level, time, s.town);
    for y in 0..end.max(0) {
        let c = mix(up, low, y as f32 / end as f32).map(|v| v * 0.30);
        (0..d.width() as i32).for_each(|x| d.set(x, y, c));
    }
    for i in 0..(end.max(0) * d.width() as i32 / 120) as u32 {
        let (x, y) = (pen::hash(i * 3) * d.width() as f32, pen::hash(i * 3 + 1) * end as f32);
        d.add(x as i32, y as i32, [0.7, 0.78, 1.0], 0.4 + 0.3 * (time * 1.4 + i as f32).sin());
    }
}

/// 祭りの太鼓。支度が進むほど光り、満ちると鳴る。
fn drum(b: &mut Brush, s: &State, time: f32) {
    let (_, top, _, _) = b.clip;
    let ready = s.charge >= 1.0;
    let beat = if ready { (time * 6.0).sin().max(0.0) } else { 0.0 };
    let (x, y) = (9.0, top as f32 + 11.0);
    b.disc(x, y, 5.5 + beat, [0.46, 0.14, 0.12]);
    for a in 0..40 {
        let t = a as f32 / 40.0;
        let on = t < s.charge as f32;
        let a = t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        b.dot((x + a.cos() * 6.0) as i32, (y + a.sin() * 6.0) as i32, if on { [1.0, 0.72, 0.30] } else { [0.24, 0.16, 0.16] });
    }
    b.disc(x, y, 3.0 + beat, if ready { [1.0, 0.90, 0.70] } else { [0.70, 0.60, 0.48] });
    if ready {
        b.glow(x, y, 14.0, [1.0, 0.50, 0.30], 0.4 + 0.4 * beat);
    }
}

fn guest(s: &State, d: &mut DotField, time: f32) {
    let Some((g, x, y)) = Show::guest_at(s) else { return };
    let (w, h) = (d.width() as f32, d.height() as f32);
    let (cx, cy) = (x * w, y * h);
    let beat = 0.8 + 0.2 * (time * 5.0).sin();
    d.glow(cx, cy, 24.0, g.tone(), 0.75 * beat);
    for k in 0..10 {
        let a = k as f32 * 0.628 + time * 1.2;
        let far = 13.0 + 3.0 * (time * 3.0 + k as f32).sin();
        d.add((cx + a.cos() * far) as i32, (cy + a.sin() * far) as i32, WHITE, 0.8);
    }
    let pic = sprite::guest(g, (time * 5.0) as usize);
    let full = (0, 0, d.width() as i32, d.height() as i32);
    let mut b = Brush { field: d, clip: full };
    let foot = cy + pic.len() as f32 / 2.0;
    // 縁取って、どの階の前でも見分けがつくようにする。
    let dark = [0.03, 0.02, 0.05];
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        silhouette(&mut b, pic, cx + dx, foot + dy, dark, s.visit.is_some_and(|v| !v.left));
    }
    sprite::stand(&mut b, pic, cx, foot, g.tone(), 1.0, s.visit.is_some_and(|v| !v.left));
}

fn silhouette(b: &mut Brush, art: &[&str], cx: f32, foot: f32, c: Rgb, mirrored: bool) {
    let (w, h) = (art[0].len() as i32, art.len() as i32);
    let (left, top) = (cx.round() as i32 - w / 2, foot.round() as i32 - h);
    for (y, line) in art.iter().enumerate() {
        for (x, _) in line.bytes().enumerate().filter(|x| x.1 != b'.') {
            let x = if mirrored { w - 1 - x as i32 } else { x as i32 };
            b.dot(left + x, top + y as i32, c);
        }
    }
}

fn fireworks(d: &mut DotField, time: f32) {
    let (w, h) = (d.width() as f32, d.height() as f32);
    for i in 0..5u32 {
        let t = time * 0.7 + i as f32 * 0.2;
        let (n, t) = (t as u32 * 5 + i, t.fract());
        let (cx, cy) = (pen::hash(n * 3) * w, pen::hash(n * 3 + 1) * h);
        let c = art::rainbow(pen::hash(n * 3 + 2));
        for k in 0..26 {
            let a = k as f32 * std::f32::consts::TAU / 26.0;
            let far = 22.0 * (1.0 - (1.0 - t).powi(3)) * if k % 2 == 0 { 1.0 } else { 0.62 };
            d.add((cx + a.cos() * far) as i32, (cy + a.sin() * far + t * t * 6.0) as i32, c, 1.5 * (1.0 - t));
        }
        d.glow(cx, cy, 20.0, c, 0.35 * (1.0 - t));
    }
}

/// 客足が跳ねている間、降り続ける小銭。
fn rain(d: &mut DotField, time: f32) {
    let (w, h) = (d.width() as f32, d.height() as f32);
    for i in 0..(w / 2.4) as u32 {
        let t = (time * (0.5 + 0.4 * pen::hash(i)) + pen::hash(i + 70)).fract();
        let (x, y) = ((pen::hash(i + 200) * w) as i32, (t * h) as i32);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            d.cover(x + dx, y + dy, [1.0, 0.82, 0.36], 0.85);
        }
    }
}

fn burst(d: &mut DotField, p: &super::show::Pop) {
    let (x, y) = (p.x * d.width() as f32, p.y * d.height() as f32);
    let (n, reach, life) = if p.big { (34, 34.0, 1.2) } else { (7, 9.0, 0.6) };
    let t = p.age / life;
    for k in 0..n {
        let a = k as f32 * std::f32::consts::TAU / n as f32 + p.x * 9.0;
        let far = reach * (1.0 - (1.0 - t).powi(2)) * (0.6 + 0.4 * pen::hash(k));
        let (dx, dy) = ((x + a.cos() * far) as i32, (y + a.sin() * far + t * t * 10.0) as i32);
        d.add(dx, dy, p.tone, 1.3 * (1.0 - t));
        if p.big {
            d.add(dx + 1, dy, p.tone, 1.0 - t);
        }
    }
}

/// 図鑑。貼れた物は色がつき、まだの物は影だけが見える。
fn book(s: &State, v: &Show, f: &mut Frame, area: Rect) -> Rect {
    let field = Rect::new(area.x, area.y, area.width, area.height - 2);
    let mut d = DotField::for_area(field);
    let (w, h) = (d.width() as f32, d.height() as f32);
    let (cw, ch) = (w / album::GRID.0 as f32, h / album::GRID.1 as f32);
    let clip = (0, 0, d.width() as i32, d.height() as i32);
    let mut b = Brush { field: &mut d, clip };
    for i in 0..album::STICKERS {
        let (cx, cy) = (((i % album::GRID.0) as f32 + 0.5) * cw, ((i / album::GRID.0) as f32 + 0.5) * ch);
        let has = s.stickers >> i & 1 == 1;
        let (pic, tone, badge) = emblem(i);
        let (hw, hh) = (cw / 2.0 - 1.0, ch / 2.0 - 1.0);
        let paper = if has { mix(tone, [0.10, 0.10, 0.16], 0.78) } else { [0.045, 0.045, 0.06] };
        b.block(cx - hw, cy - hh, cx + hw, cy + hh, paper);
        if v.picked == i {
            let c = [0.9, 0.86, 0.76];
            for (x0, y0, x1, y1) in [(-hw, -hh, hw, 1.0 - hh), (-hw, hh - 1.0, hw, hh), (-hw, -hh, 1.0 - hw, hh), (hw - 1.0, -hh, hw, hh)] {
                b.block(cx + x0, cy + y0, cx + x1, cy + y1, c);
            }
        }
        if has {
            b.glow(cx, cy, ch * 0.6, tone, 0.22);
            sprite::stand(&mut b, pic, cx, cy + pic.len() as f32 / 2.0, tone, 0.95, false);
            for k in 0..badge {
                b.block(cx - badge as f32 * 1.5 + k as f32 * 3.0, cy + hh - 3.0, cx - badge as f32 * 1.5 + k as f32 * 3.0 + 2.0, cy + hh - 1.0, [1.0, 0.82, 0.40]);
            }
        } else {
            silhouette(&mut b, pic, cx, cy + pic.len() as f32 / 2.0, [0.13, 0.13, 0.17], false);
        }
    }
    d.present(f, field);
    let has = s.stickers >> v.picked & 1 == 1;
    let name = if has { ui::bold(album::name(v.picked), TEXT) } else { ui::span("？？？", FAINT) };
    ui::text(f, ui::row(area, area.height - 2), Line::from(name), Alignment::Center);
    let bonus = s.sticker_count() * (2 + s.frames as u32);
    ui::text(f, ui::row(area, area.height - 1), Line::from(ui::span(format!("★{}/{}  稼ぎ +{bonus}%", s.sticker_count(), album::STICKERS), GOLD)), Alignment::Center);
    field
}

/// 図鑑の絵と色、下に並ぶ点の数。
fn emblem(i: usize) -> (sprite::Art, Rgb, u32) {
    const ROW: sprite::Art = &[".999.999.", ".9#9.9#9.", ".9#9.9#9.", ".999.999.", ".979.979.", ".999.999."];
    const TOWER_PIC: sprite::Art = &["...#...", "..999..", "..979..", ".99999.", ".97979.", "9999999", "9797979"];
    const HAND: sprite::Art = &["..9....", "..9....", "..999..", "9.9999.", "999999.", ".99999.", "..999.."];
    const DRUM: sprite::Art = &[".99999.", "9#####9", "9#####9", "7999997", "7777777", ".77777."];
    const BOX: sprite::Art = &["9999999", "9..#..9", "999#999", "9..#..9", "9..#..9", "9999999"];
    const MOON: sprite::Art = &["..999..", ".999...", "999....", "999....", ".999..9", "..9999."];
    const NOREN: sprite::Art = &["#########", "99.999.99", "99.9#9.99", "99.999.99", "99.999.99"];
    const TRACK: sprite::Art = &[".9.9.", ".9.9.", "9.#.9", ".###.", ".###."];
    let warm = [1.0, 0.72, 0.42];
    match album::mark(i) {
        Mark::Floor(k) => (sprite::ITEMS[k], TOWER[k].tone, 0),
        Mark::Met(g) => (sprite::guest(g, 0), g.tone(), 0),
        Mark::Meetings(n) => (TRACK, [1.0, 0.82, 0.62], [7, 30, 100].iter().filter(|&&x| n >= x).count() as u32),
        Mark::Row(n) => (ROW, [0.50, 0.80, 1.0], rank(n).min(5) as u32),
        Mark::Tower(n) => (TOWER_PIC, [0.80, 0.70, 1.0], [30, 100, 250, 500, 1_000].iter().filter(|&&x| n >= x).count() as u32),
        Mark::Taps(n) => (HAND, [0.98, 0.80, 0.66], [30, 300, 3_000].iter().filter(|&&x| n >= x).count() as u32),
        Mark::Fests(n) => (DRUM, [1.0, 0.42, 0.34], if n > 1 { 2 } else { 1 }),
        Mark::Crates(n) => (BOX, [0.86, 0.66, 0.42], if n > 1 { 2 } else { 1 }),
        Mark::Fever => (DRUM, [1.0, 0.86, 0.36], 3),
        Mark::Away => (MOON, [0.96, 0.92, 0.66], 0),
        Mark::Towns(n) => (NOREN, warm, if n > 1 { 2 } else { 1 }),
    }
}

/// のれん分けの帳面。
fn noren(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let more = s.noren_ready();
    let mut y = area.y + 1;
    let now = Line::from(vec![ui::bold(format!("のれん {}枚", s.noren), ALERT), ui::span(format!("  稼ぎ +{}%", s.noren * 4), TEXT)]);
    ui::text(f, Rect::new(area.x, y, area.width, 1), now, Alignment::Center);
    y += 2;
    let (edge, line) = match (more, v.sure) {
        (0, _) => (FAINT, ui::span(format!("次の1枚まで {:.0}%", s.noren_progress() * 100.0), QUIET)),
        (n, false) => (ALERT, ui::bold(format!("塔をゆずる  +{n}枚"), ALERT)),
        (n, true) => (GOLD, ui::bold(format!("新しい町へ  +{n}枚"), GOLD)),
    };
    let sub = if v.sure { "もう一度押すと、塔は最初から" } else { "★と出会いは残る" };
    ui::button(f, Rect::new(area.x + 1, y, area.width - 2, 4), cs, MOVE, edge, vec![Line::from(line), Line::from(ui::span(sub, QUIET))]);
    y += 5;
    ui::text(f, Rect::new(area.x, y, area.width, 1), Line::from(ui::span(format!("持って行く物  あと{}枚", s.noren_free()), TEXT)), Alignment::Center);
    y += 1;
    let each = ((area.y + area.height).saturating_sub(y) / 4).min(4);
    if each < 3 {
        return;
    }
    for (row, pair) in PERKS.chunks(2).enumerate() {
        let line = Rect::new(area.x, y + row as u16 * each, area.width, each);
        for (col, (&(name, price), r)) in pair.iter().zip(ui::split(line, 2)).enumerate() {
            let i = row * 2 + col;
            let own = s.has(i);
            let can = s.clone().learn(i);
            let (edge, first, second) = if own {
                (GOOD, ui::bold(name, GOOD), ui::span("もらった", QUIET))
            } else if can {
                (GOLD, ui::bold(name, GOLD), ui::span(format!("{price}枚"), GOLD))
            } else {
                (FAINT, ui::span(name, QUIET), ui::span(format!("{price}枚"), FAINT))
            };
            let mut lines = vec![Line::from(first)];
            if each > 3 {
                lines.push(Line::from(second));
            }
            ui::button(f, r, cs, LEARN + i as u16, edge, lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::{backend::TestBackend, Terminal};

    fn draw(s: &State, v: &Show, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| {
            render(s, v, f, f.area(), &mut ClickState::new());
        })
        .unwrap();
        crate::tui_inspect::buffer_text(t.backend().buffer())
    }

    fn grown(open: usize, each: u32) -> State {
        let mut s = State::new(3);
        s.count[..open].fill(each);
        (s.money, s.earned, s.ever) = (1e6, 1e7, 1e16);
        s
    }

    #[test]
    fn every_stage_and_page_draws_at_any_size() {
        for (open, each) in [(1, 1), (3, 12), (7, 60), (15, 420)] {
            let mut s = grown(open, each);
            s.away(90_000.0);
            for step in 0..1_200 {
                if step % 200 == 100 {
                    s.next_visit = 0.0;
                }
                s.step(1.0 / 6.0);
            }
            s.start_fest();
            for page in [Page::Tower, Page::Album, Page::Noren] {
                let mut v = Show::new(&s);
                v.page = page;
                v.toast = Some(("題".into(), "ひとこと".into(), WHITE, 1.0));
                for (w, h) in [(24, 16), (33, 38), (65, 47), (163, 49)] {
                    v.rows.set(h as i32);
                    draw(&s, &v, w, h);
                }
            }
        }
    }

    #[test]
    fn the_next_floor_shows_its_price_but_hides_its_name_until_it_is_near() {
        let mut s = State::new(1);
        let v = Show::new(&s);
        let text = draw(&s, &v, 33, 38);
        assert!(text.contains("？？？") && text.contains("¥160") && !text.contains("お茶"), "{text}");
        assert!(!text.contains("看板") && !text.contains("のれん"), "まだ無い物は見せない");
        s.earned = 50.0;
        assert!(draw(&s, &v, 33, 38).contains("お茶"));
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_tower() {
        for (open, each) in [(1, 1), (4, 26), (12, 105)] {
            let s = grown(open, each);
            let mut v = Show::new(&s);
            v.scroll = 40.0;
            eprintln!("{}\n", draw(&s, &v, 33, 38));
        }
    }
}
