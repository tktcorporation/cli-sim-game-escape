//! 拾う剣 — 描画 (読み取り専用)。上に戦い、下に武器・印・育てる。

use std::cell::Cell;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::{Color, Style};
use ratzilla::ratatui::text::{Line, Span};
use ratzilla::ratatui::widgets::Paragraph;
use ratzilla::ratatui::Frame;

use super::art;
use super::data::*;
use super::logic::{Phase, State, HERO_X};
use super::show::Show;
use super::{BOSS, HOLD, SKIP, SKIPS, TRAIN, WEAR};
use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::away::{short, spell};
use crate::games::proto::kit;
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;
use crate::widgets::Clickable;

const GROUND: f32 = 0.78;
thread_local! {
    /// 面の縦横比。押した所を遊びの座標へ戻すために、描いた時の値を覚えておく。
    static TALL: Cell<f32> = const { Cell::new(1.0) };
}

/// 面の中の割合を、遊びの座標 (横 0..100, 地面からの高さ) に直す。
pub fn world(x: f32, y: f32) -> (f32, f32) {
    (x * 100.0, (GROUND - y) * TALL.get() * 100.0)
}

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 60);
    let roomy = area.height >= 30;
    let (arms, marks, train) = if roomy { (3, 6, 4) } else { (3, if area.height >= 24 { 6 } else { 0 }, 3) };
    let known = Mark::ALL.iter().any(|&m| s.marks[m as usize] > 0);
    let marks = if known { marks } else { 0 };
    let below = arms + marks + train + 1;
    let field = Rect::new(area.x, area.y + 2, area.width, area.height - 2 - below);
    head(s, v, f, area, cs);
    battle(s, v, f, field);
    overlay(s, v, f, field);
    let mut y = field.y + field.height;
    let mut take = |h: u16| {
        y += h;
        Rect::new(area.x, y - h, area.width, h)
    };
    arsenal(s, v, f, take(arms), cs);
    if marks > 0 {
        seals(s, v, f, take(marks), cs);
    }
    training(s, f, take(train), cs);
    ui::skip_bar(f, take(1), cs, SKIP, &SKIPS.map(spell));
    Some(field)
}

fn head(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let land = land_of(s.region);
    let pips: Vec<Span> = (1..=WAVES)
        .map(|w| {
            let lit = w < s.wave || (w == s.wave && s.phase == Phase::Fight);
            let c = if w == WAVES { ALERT } else if lit { ui::color(land.tone) } else { FAINT };
            ui::span(if w == WAVES { "♛" } else if lit { "●" } else { "○" }, c)
        })
        .collect();
    let mut line = vec![ui::bold(format!("{} {} ", s.region + 1, land.name), ui::color(land.tone))];
    line.extend(pips);
    ui::text(f, ui::row(area, 0), Line::from(line), Alignment::Right);
    let power = s.attack();
    let room = Rect { width: area.width - if s.eager { 0 } else { 8.min(area.width) }, ..ui::row(area, 1) };
    ui::text(f, room, Line::from(vec![ui::bold(format!("◆{}", short(v.dust)), GOLD), ui::span(format!("   攻 {}", short(power)), TEXT)]), Alignment::Center);
    // 主に負けた後は、自分の間で挑み直せる。強くなるほど赤く灯る。
    if !s.eager && s.boss().is_none() {
        let ready = (power / (s.beaten * 1.35)).min(1.0) as f32;
        let look = Style::default().fg(Color::Rgb(20, 12, 14)).bg(ui::color(mix([0.42, 0.20, 0.20], [1.0, 0.44, 0.36], ready)));
        let at = Rect::new(area.x + area.width.saturating_sub(8), area.y + 1, 8.min(area.width), 1);
        Clickable::new(Paragraph::new("♛挑む").alignment(Alignment::Center).style(look), BOSS).render(f, at, cs);
    }
}

fn battle(s: &State, v: &Show, f: &mut Frame, field: Rect) {
    let mut d = DotField::for_area(field);
    let (w, h) = (d.width() as f32, d.height() as f32);
    TALL.set(h / w);
    let unit = w / 100.0;
    let scale = (unit * 1.2).round().max(1.0) as i32;
    let sc = scale as f32;
    let jolt = v.fx.jolt(v.time);
    let ground = (h * GROUND).round();
    let to = |(x, y): (f32, f32)| (x * unit + jolt.0, ground - y * unit + jolt.1);
    let land = s.region as usize % LANDS.len();
    let tone = land_of(s.region).tone;
    art::scenery(&mut d, land, s.region / LANDS.len() as u32, v.walk, v.time, ground as i32, sc);
    for &(x, left, rarity) in &v.beams {
        let (x, y) = to((x, 0.0));
        art::beam(&mut d, x, y, RARITY[rarity].2, (left / 1.3).min(1.0) * (0.35 + 0.16 * rarity as f32), (1.0 + rarity as f32) * sc);
    }
    for &(x, left) in &s.fires {
        for k in 0..9 {
            let a = kit::hash(k * 7 + (v.time * 9.0) as u32 * 13 + x as u32);
            let (fx, fy) = to((x + (a - 0.5) * 12.0, 0.0));
            let tall = (3.0 + 9.0 * kit::hash(k + (v.time * 11.0) as u32 * 5)) * sc * left.min(1.0);
            kit::line(&mut d, (fx, fy), (fx, fy - tall), [1.0, 0.42, 0.14], 0.7);
        }
    }
    for foe in s.foes.iter().rev() {
        let (x, foot) = to((foe.x - foe.lunge * 5.0, foe.y));
        let sz = if foe.boss { scale * 2 } else { scale };
        let sway = if foe.body == Body::Fly { (v.time * 4.0 + foe.id as f32).sin() * 2.0 * sc } else { 0.0 };
        let shake = if foe.hurt > 0.3 { (v.time * 90.0).sin() * sc } else { 0.0 };
        let hue = mix(tone, kit::rainbow(kit::hash(foe.id)), 0.16);
        art::foe(&mut d, foe.body, hue, x + shake, foot + sway, v.time + foe.id as f32 * 0.37, foe.hurt, foe.slow > 0.0, sz, foe.boss);
        let top = foot + sway - art::foe_height(foe.body) * sz as f32 - 4.0 * sc;
        if foe.boss {
            continue;
        }
        if foe.hp < foe.max {
            kit::bar(&mut d, x, top, (10.0 * sc) as i32, scale, (foe.hp / foe.max) as f32, [1.0, 0.42, 0.36]);
        }
    }
    let (hx, foot) = to((HERO_X, 0.0));
    let gap = s.held.swing().0.min(0.45);
    let shadow = s.has(Mark::Shadow);
    let look = |swing: f32| art::Hero {
        kind: s.held,
        rarity: s.arm().rarity,
        mail: s.mail.rarity,
        swing: swing.min(1.0),
        walking: matches!(s.phase, Phase::Stroll(_) | Phase::Triumph(_)),
        time: v.time,
        hurt: v.hurt,
        down: matches!(s.phase, Phase::Fallen(_)),
    };
    if shadow > 0 {
        // 影は一拍遅れて、同じ振りをまねる。
        let mut ghost = DotField::for_area(field);
        art::hero(&mut ghost, hx - 11.0 * sc, foot, &art::Hero { hurt: 0.0, ..look((s.since - 0.09).max(0.0) / gap) }, scale);
        let (x0, y0) = ((hx - 30.0 * sc) as i32, (foot - 40.0 * sc) as i32);
        for y in y0.max(0)..foot as i32 + 2 {
            for x in x0.max(0)..(hx + 26.0 * sc) as i32 {
                let c = ghost.get(x, y);
                if c[0] + c[1] + c[2] > 0.12 {
                    d.cover(x, y, mix([0.52, 0.30, 0.86], c, 0.25), 0.55);
                }
            }
        }
    }
    art::hero(&mut d, hx, foot, &look(s.since / gap), scale);
    let blade = s.has(Mark::Blade);
    if blade > 0 {
        art::blades(&mut d, hx, foot - 9.0 * sc, (2 + blade).min(8), v.time, sc);
    }
    for shot in &s.shots {
        let (x, y) = to((shot.x, shot.y));
        if s.held == Kind::Sword {
            for i in -10..=10 {
                let k = i as f32 / 10.0;
                for t in 0..4 {
                    d.add((x - k * k * 6.0 * sc) as i32 - t, (y + k * 13.0 * sc) as i32, mix(RARITY[s.arm().rarity].2, [1.0; 3], 0.4), 1.0 - t as f32 * 0.22);
                }
            }
            continue;
        }
        let (gx, gy) = (shot.go.0 / 170.0 * 9.0 * sc, -shot.go.1 / 170.0 * 9.0 * sc);
        kit::line(&mut d, (x - gx, y - gy), (x, y), mix(RARITY[s.arm().rarity].2, [1.0; 3], 0.5), 1.0);
        d.glow(x, y, 3.0 * sc, RARITY[s.arm().rarity].2, 0.6);
    }
    for (i, &(a, b, left)) in v.zaps.iter().enumerate() {
        kit::bolt(&mut d, to(a), to(b), [0.66, 0.84, 1.0], left / 0.16 * 1.6, i as u32 + (v.time * 30.0) as u32);
    }
    if let Some(x) = s.twister {
        let (x, y) = to((x, 0.0));
        art::twister(&mut d, x, y, v.time, sc);
    }
    if let Some((x, left)) = s.star {
        let (x, y) = to((x + left * 46.0, left * 130.0));
        kit::line(&mut d, (x + 14.0 * sc, y - 30.0 * sc), (x, y), [1.0, 0.86, 0.5], 0.8);
        d.glow(x, y, 9.0 * sc, [1.0, 0.92, 0.6], 1.4);
    }
    if let Some(x) = s.hare_x() {
        let (x, y) = to((x, 0.0));
        art::hare(&mut d, x, y + 5.0 * sc, v.time, scale);
    }
    v.fx.draw(&mut d, to);
    // 主人公の体力は、頭の上の細い帯だけで見せる。
    if s.hp < s.max_hp() * 0.995 && s.hp > 0.0 {
        kit::bar(&mut d, hx, foot - 23.0 * sc, (16.0 * sc) as i32, scale, (s.hp / s.max_hp()) as f32, [0.46, 0.92, 0.56]);
    }
    if let Some(b) = s.boss() {
        kit::bar(&mut d, w / 2.0, 3.0, (w * 0.86) as i32, 3 * scale, (b.hp / b.max) as f32, [1.0, 0.30, 0.28]);
    }
    d.present(f, field);
}

fn overlay(s: &State, v: &Show, f: &mut Frame, field: Rect) {
    if let Some(b) = v.banners.first() {
        let tone = ui::color(b.tone.map(|c| c * kit::coarse((b.left / 0.4).min(1.0))));
        let mut line = vec![ui::bold(format!("【{}】", b.mark), tone)];
        if !b.text.is_empty() {
            line.push(ui::bold(format!(" {}", b.text), TEXT));
        }
        ui::label(f, field, field.height / 5, Line::from(line));
    }
    if let Some(h) = s.haul.filter(|_| v.haul_age < 6.0) {
        ui::label(f, field, field.height / 5 + 2, Line::from(vec![ui::span(format!("{}の留守 ", spell(h.secs)), QUIET), ui::bold(format!("◆{}", short(h.dust)), GOLD), ui::bold(format!("  拾い物{}", h.found), GOOD)]));
    }
}

/// 武器の棚。今いる土地の敵によく通る物に▲を付ける。
fn arsenal(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let land = land_of(s.region);
    let top = s.arms.iter().flatten().map(|a| a.power).fold(0.0, f64::max);
    for (k, r) in Kind::ALL.into_iter().zip(ui::split(area, KINDS as u16)) {
        let Some(arm) = s.arms[k as usize] else {
            ui::button(f, r, cs, HOLD + k as u16, Color::Rgb(40, 42, 48), vec![Line::from(ui::span("？", FAINT))]);
            continue;
        };
        let tone = ui::color(mix(RARITY[arm.rarity].2, [1.0; 3], kit::coarse(v.lit[k as usize]) * 0.6));
        let held = s.held == k;
        let foes = if s.boss().is_some() { vec![land.boss] } else { land.foes.to_vec() };
        let fit = foes.iter().map(|&b| k.against(b)).sum::<f64>() / foes.len() as f64;
        let sign = if fit > 1.25 { ui::span("▲", GOOD) } else if fit < 0.7 { ui::span("▼", ALERT) } else { ui::span(" ", TEXT) };
        let weak = arm.power < top * 0.25;
        let name = ui::bold(k.name(), if weak { FAINT } else { tone });
        ui::button(f, r, cs, HOLD + k as u16, if held { tone } else { Color::Rgb(56, 58, 66) }, vec![Line::from(vec![name, sign])]);
    }
}

fn seals(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    for (line, group) in Mark::ALL.chunks(6).enumerate() {
        let r = Rect::new(area.x, area.y + line as u16 * 3, area.width, 3);
        for (&m, r) in group.iter().zip(ui::split(r, 6)) {
            let i = m as usize;
            if s.marks[i] == 0 {
                ui::button(f, r, cs, WEAR + i as u16, Color::Rgb(34, 36, 42), vec![Line::from(ui::span("・", FAINT))]);
                continue;
            }
            let worn = s.worn.contains(&m);
            let tone: Rgb = mix(m.tone(), [1.0; 3], kit::coarse(v.lit_mark[i]) * 0.7);
            let c = ui::color(if worn { tone } else { tone.map(|c| c * 0.42) });
            let level = if s.marks[i] > 1 { s.marks[i].to_string() } else { String::new() };
            ui::button(f, r, cs, WEAR + i as u16, if worn { c } else { Color::Rgb(44, 46, 54) }, vec![Line::from(vec![ui::bold(m.name(), c), Span::styled(level, Style::default().fg(QUIET))])]);
        }
    }
}

fn training(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    for (i, r) in ui::split(area, 3).into_iter().enumerate() {
        let (n, price) = s.offer(i);
        let can = s.dust >= price;
        let name = ["⚔ 攻", "♥ 守", "☘ 運"][i];
        let more = if n > 1 { format!("+{n}") } else { format!("{}", s.level[i]) };
        let edge = if can { [Color::Rgb(255, 150, 100), Color::Rgb(110, 190, 255), Color::Rgb(220, 220, 120)][i] } else { FAINT };
        let mut lines = vec![Line::from(vec![ui::bold(name, if can { TEXT } else { QUIET }), ui::span(format!(" {more}"), QUIET)])];
        if area.height > 3 {
            lines.push(Line::from(ui::span(format!("◆{}", short(price)), if can { GOLD } else { FAINT })));
        }
        ui::button(f, r, cs, TRAIN + i as u16, edge, lines);
    }
}
