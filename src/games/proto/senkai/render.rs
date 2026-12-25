//! 千回目の勇者 — 描画 (読み取り専用)。上に群れ、下に札と、生まれ変わっても残る力。

use std::cell::Cell;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::Color;
use ratzilla::ratatui::text::{Line, Span};
use ratzilla::ratatui::Frame;

use super::art::{self, Look, Mob};
use super::data::*;
use super::logic::{Phase, State, WAIT};
use super::show::Show;
use super::{PERM, PICK, SKIP, SKIPS};
use crate::dot_field::{mix, DotField};
use crate::games::proto::away::{short, spell};
use crate::games::proto::kit;
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

thread_local! {
    /// 面の縦横比。指の向きを読むために、描いた時の値を覚えておく。
    static TALL: Cell<f32> = const { Cell::new(1.0) };
}

/// 勇者 (面の中央) から指への向き。近すぎる時は止まる。
pub fn toward(x: f32, y: f32) -> Option<(f32, f32)> {
    let (dx, dy) = (x - 0.5, (y - 0.5) * TALL.get());
    let d = dx.hypot(dy);
    Some(if d < 0.05 { (0.0, 0.0) } else { (dx / d, dy / d) })
}

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 60);
    let (cards, perm) = if area.height >= 30 { (6, 4) } else { (5, 3) };
    let below = 1 + cards + perm + 1;
    let field = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(2 + below).max(4));
    head(s, v, f, area);
    fray(s, v, f, field);
    overlay(s, v, f, field);
    let mut y = field.y + field.height;
    build(s, v, f, Rect::new(area.x, y, area.width, 1));
    y += 1;
    hand(s, v, f, Rect::new(area.x, y, area.width, cards), cs);
    y += cards;
    perms(s, f, Rect::new(area.x, y, area.width, perm), cs);
    y += perm;
    ui::skip_bar(f, Rect::new(area.x, y, area.width, 1), cs, SKIP, &SKIPS.map(spell));
    Some(field)
}

fn head(s: &State, v: &Show, f: &mut Frame, area: Rect) {
    let w = world(s.world);
    ui::text(f, ui::row(area, 0), Line::from(vec![ui::bold(format!("{}回目", s.lives + 1), TEXT), ui::span(format!("  {} {}", s.world + 1, w.name), ui::color(w.foe))]), Alignment::Right);
    // 主が来るまでの道のり。赤い印が節目。
    let wide = 16.min(area.width as usize / 2);
    let at = ((s.age / LORD_AT) * wide as f32) as usize;
    let mut line = vec![ui::bold(format!("魂 {}  ", short(v.souls)), Color::Rgb(170, 200, 255))];
    for i in 0..wide {
        let mark = HERALD_AT.iter().any(|h| (h / LORD_AT * wide as f32) as usize == i);
        let c = if i < at { GOLD } else { FAINT };
        line.push(if mark { ui::span("◆", if i < at { GOLD } else { ALERT }) } else { ui::span("─", c) });
    }
    line.push(ui::bold("♛", if s.lord { ALERT } else { QUIET }));
    ui::text(f, ui::row(area, 1), Line::from(line), Alignment::Center);
}

fn fray(s: &State, v: &Show, f: &mut Frame, field: Rect) {
    let mut d = DotField::for_area(field);
    let (w, h) = (d.width() as f32, d.height() as f32);
    TALL.set(h / w);
    let unit = w / 100.0;
    let scale = unit.round().max(1.0) as i32;
    let sc = scale as f32;
    let jolt = v.fx.jolt(v.time);
    let at = |x: f32, y: f32| ((x - s.x) * unit + w / 2.0 + jolt.0, (y - s.y) * unit + h / 2.0 + jolt.1);
    let land = s.world as usize % WORLDS.len();
    let look = world(s.world);
    art::floor(&mut d, land, look, (s.x * unit / sc - w / sc / 2.0, s.y * unit / sc - h / sc / 2.0), v.time, sc);
    for q in &s.pools {
        let (x, y) = at(q.x, q.y);
        art::pool(&mut d, x, y, q.r * unit, q.left, v.time, s.awake(6));
    }
    for z in &s.falls {
        let (x, y) = at(z.x, z.y);
        kit::ring(&mut d, x, y, z.r * unit * (1.0 - z.left), DECK[7].tone, 0.7);
    }
    for g in &s.gems {
        let (x, y) = at(g.x, g.y);
        art::gem(&mut d, x, y, g.worth, v.time, sc);
    }
    if let Some((r, t)) = v.nova {
        let (x, y) = at(s.x, s.y - 4.0);
        let r = r * unit * (1.0 - t * t);
        d.glow(x, y, r, DECK[5].tone, 0.35 * t);
        for k in 0..26 {
            let a = k as f32 / 26.0 * std::f32::consts::TAU;
            kit::line(&mut d, (x + a.cos() * r * 0.8, y + a.sin() * r * 0.8), (x + a.cos() * r, y + a.sin() * r), [0.8, 0.98, 1.0], 1.4 * t);
        }
    }
    // 手前の物ほど後に描く。
    let mut order: Vec<usize> = (0..s.foes.len()).collect();
    order.sort_by(|&a, &b| s.foes[a].y.total_cmp(&s.foes[b].y));
    let mut hero_drawn = false;
    let draw_hero = |d: &mut DotField| {
        let (x, y) = at(s.x, s.y);
        match s.phase {
            Phase::Dying(_) => art::tomb(d, x, y, sc),
            _ => {
                let rise = if let Phase::Rising(left) = s.phase { (3.4 - left) * 34.0 * sc } else { 0.0 };
                let look = Look { world: s.world, level: s.level, hurt: v.hurt, walking: s.moving, time: v.time, ghost: false };
                if s.cards[8] > 0 && s.phase == Phase::Alive {
                    for k in 0..if s.awake(8) { 2 } else { 1 } {
                        let side = if k == 0 { -1.0 } else { 1.0 };
                        art::hero(d, x + side * 10.0 * sc, y + (v.time * 3.0).sin() * sc, &Look { ghost: true, ..look }, s.face < 0.0, scale);
                    }
                }
                if rise > 0.0 {
                    crate::games::proto::hirou::art::beam(d, x, y, kit::GOLD, 0.7, 7.0 * sc);
                }
                art::hero(d, x, y - rise, &look, s.face < 0.0, scale);
            }
        }
    };
    for i in order {
        let m = &s.foes[i];
        if !hero_drawn && m.y > s.y {
            draw_hero(&mut d);
            hero_drawn = true;
        }
        let (x, y) = at(m.x, m.y);
        if x < -30.0 * sc || y < -10.0 || x > w + 30.0 * sc || y > h + 40.0 * sc {
            continue;
        }
        art::mob(&mut d, &Mob { breed: m.breed, hurt: m.hurt, cold: m.cold > 0.0, sick: m.venom > 0.0, id: m.id }, x, y, v.time, look.foe, m.x > s.x, scale);
    }
    if !hero_drawn {
        draw_hero(&mut d);
    }
    let (hx, hy) = at(s.x, s.y - 5.0);
    if s.phase == Phase::Alive {
        let (n, r) = s.ring();
        for k in 0..n {
            let a = s.spin + k as f32 / n as f32 * std::f32::consts::TAU;
            art::blade(&mut d, hx + a.cos() * r * unit, hy + a.sin() * r * unit, a, s.awake(2), sc);
        }
    }
    for &(a, r, full, left) in &v.slashes {
        art::slash(&mut d, hx, hy, a, r * unit, 1.0 - left, full, sc);
    }
    for q in &s.whirls {
        let (x, y) = at(q.x, q.y);
        art::whirl(&mut d, x, y, q.r * unit, v.time, s.paired(2));
    }
    for q in &s.shots {
        let (x, y) = at(q.x, q.y - 4.0);
        if q.kind == 1 {
            let r = if q.big { 7.0 } else { 4.0 } * sc;
            for k in 1..5 {
                d.glow(x - q.go.0 * unit * 0.018 * k as f32, y - q.go.1 * unit * 0.018 * k as f32, r * (1.0 - k as f32 * 0.16), [1.0, 0.36, 0.12], 0.6);
            }
            d.glow(x, y, r, [1.0, 0.74, 0.34], 1.8);
        } else {
            kit::line(&mut d, (x - q.go.0 * unit * 0.09, y - q.go.1 * unit * 0.09), (x, y), if q.big { [1.0, 0.98, 0.76] } else { DECK[3].tone }, 1.3);
            d.glow(x, y, 3.0 * sc, DECK[3].tone, 0.7);
        }
    }
    for z in &s.falls {
        let (x, y) = at(z.x, z.y);
        let k = z.left / 0.55;
        let (sx, sy) = (x + 34.0 * sc * k, y - 90.0 * sc * k);
        kit::line(&mut d, (sx + 12.0 * sc, sy - 30.0 * sc), (sx, sy), DECK[7].tone, 0.9);
        d.glow(sx, sy, 8.0 * sc, [1.0, 0.9, 0.7], 1.5);
    }
    for &(p, left) in &v.strikes {
        let (x, y) = at(p.0, p.1);
        kit::bolt(&mut d, (x + 14.0 * sc, -4.0), (x, y), DECK[4].tone, left * 1.7, (p.0 * 7.0) as u32);
        d.glow(x, y, 9.0 * sc, WHITE_BLUE, left);
    }
    v.fx.draw(&mut d, |(x, y)| at(x, -y));
    if s.phase == Phase::Alive {
        kit::bar(&mut d, hx, hy + 8.0 * sc, (16.0 * sc) as i32, (2.0 * sc) as i32, (s.hp / s.max_hp()) as f32, [0.46, 0.92, 0.50]);
        // 次の札までの光。面の一番下を端から端まで使う。
        let fill = s.xp / s.need();
        for x in 0..w as i32 {
            (0..(3.0 * sc) as i32).for_each(|t| d.set(x, h as i32 - 1 - t, if x as f32 / w < fill { [0.36, 0.80, 1.0] } else { [0.08, 0.12, 0.17] }));
        }
    }
    if let Some(b) = s.boss() {
        kit::bar(&mut d, w / 2.0, 3.0, (w * 0.86) as i32, 3 * scale, (b.hp / b.max) as f32, [1.0, 0.30, 0.30]);
    }
    if let Phase::Dying(left) = s.phase {
        d.dim(0.45 + 0.35 * (left / 2.8));
    }
    d.present(f, field);
}

const WHITE_BLUE: crate::dot_field::Rgb = [0.84, 0.90, 1.0];

fn overlay(s: &State, v: &Show, f: &mut Frame, field: Rect) {
    let y = field.height / 6;
    if let Phase::Dying(_) = s.phase {
        let e = s.last;
        let mut line = vec![ui::bold(format!("{}秒", e.secs as u32), if v.record { GOLD } else { TEXT }), ui::span(format!("  {}体", e.kills), QUIET)];
        if v.record {
            line.push(ui::bold(" 最長", GOLD));
        }
        ui::label(f, field, y, Line::from(line));
        ui::label(f, field, y + 1, Line::from(ui::bold(format!("魂 +{}", short(e.souls)), Color::Rgb(170, 200, 255))));
    }
    if let Some(b) = v.banners.first() {
        let tone = ui::color(b.tone.map(|c| c * (b.left / 0.3).min(1.0)));
        ui::label(f, field, y + 3, Line::from(vec![ui::bold(format!("【{}】", b.mark), tone), ui::bold(format!(" {}", b.text), TEXT)]));
    }
    if let Some(h) = s.haul.filter(|_| v.haul_age < 6.0) {
        ui::label(f, field, y + 5, Line::from(vec![ui::span(format!("{}で{}回生きた ", spell(h.secs), h.lives), QUIET), ui::bold(format!("魂 +{}", short(h.souls)), Color::Rgb(170, 200, 255))]));
    }
}

/// 今の一生で持っている札。
fn build(s: &State, v: &Show, f: &mut Frame, area: Rect) {
    let mut line: Vec<Span> = vec![];
    for (c, card) in DECK.iter().enumerate().filter(|(c, _)| s.cards[*c] > 0) {
        let tone = ui::color(mix(card.tone, kit::WHITE, v.took[c]));
        let level = if s.awake(c) { "★".to_string() } else { s.cards[c].to_string() };
        line.push(ui::bold(card.name, tone));
        line.push(ui::span(format!("{level} "), if s.awake(c) { GOLD } else { QUIET }));
    }
    ui::text(f, area, Line::from(line), Alignment::Center);
}

fn hand(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let slots = ui::split(area, 3);
    if s.offer.is_empty() {
        for (i, r) in slots.into_iter().enumerate() {
            let hint = if s.phase == Phase::Alive && i == 1 { "光を拾う" } else { "" };
            let mut lines = vec![Line::default(); (area.height as usize).saturating_sub(3) / 2];
            lines.push(Line::from(ui::span(hint, FAINT)));
            ui::button(f, r, cs, PICK + i as u16, Color::Rgb(34, 36, 42), lines);
        }
        return;
    }
    let soon = s.favorite();
    for (i, r) in slots.into_iter().enumerate() {
        let Some(&c) = s.offer.get(i) else { continue };
        let card = &DECK[c];
        // 放っておくと取る札は、枠がだんだん明るくなる。
        let urge = if i == soon { (s.offer_age / WAIT).min(1.0) } else { 0.0 };
        let edge = ui::color(mix(card.tone.map(|x| x * 0.72), kit::WHITE, urge * (0.5 + 0.3 * (v.time * 8.0).sin())));
        let have = s.cards[c];
        let dots: String = (0..TOP).map(|k| if k < have { '●' } else if k == have { '◎' } else { '・' }).collect();
        let mate = PAIRS.iter().find(|p| have == 0 && ((p.0 == c && s.cards[p.1] > 0) || (p.1 == c && s.cards[p.0] > 0)));
        let mut lines = vec![Line::from(ui::bold(format!("【{}】", card.name), ui::color(card.tone))), Line::from(ui::span(card.hint, TEXT))];
        let news = match mate {
            Some(p) => Some(Line::from(ui::bold(format!("＋{}!", p.2), GOOD))),
            None if have + 1 == TOP && c < SKILLS => Some(Line::from(ui::bold("覚醒!", GOLD))),
            None => None,
        };
        // 低い画面では、特別なことが起きる時だけ段の印と入れ替える。
        if area.height > 5 || news.is_none() {
            lines.push(Line::from(ui::span(dots, ui::color(card.tone))));
        }
        lines.extend(news);
        ui::button(f, r, cs, PICK + i as u16, edge, lines);
    }
}

/// 生まれ変わっても残る力。
fn perms(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    for (i, r) in ui::split(area, 3).into_iter().enumerate() {
        let price = s.price(i);
        let full = i == 2 && s.perm[2] >= 12;
        let can = s.souls >= price && !full;
        let tone = [Color::Rgb(255, 130, 100), Color::Rgb(130, 220, 140), Color::Rgb(255, 214, 120)][i];
        let mut lines = vec![Line::from(vec![ui::bold(["力", "命", "才"][i], if can { TEXT } else { QUIET }), ui::span(format!(" {}", s.perm[i]), QUIET)])];
        if area.height > 3 {
            let cost = if full { "満".to_string() } else { format!("魂{}", short(price)) };
            lines.push(Line::from(ui::span(cost, if can { Color::Rgb(170, 200, 255) } else { FAINT })));
        }
        ui::button(f, r, cs, PERM + i as u16, if can { tone } else { Color::Rgb(52, 54, 62) }, lines);
    }
}
