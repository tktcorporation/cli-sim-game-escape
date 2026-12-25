//! いくさ絵巻 — 描画 (読み取り専用)。上に合戦、下に必殺と兵。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::Color;
use ratzilla::ratatui::text::{Line, Span};
use ratzilla::ratatui::Frame;

use super::art::{self, Man};
use super::data::*;
use super::logic::{Phase, State};
use super::show::{Show, DEEP};
use super::{CAST, HIRE, SKIP, SKIPS};
use crate::dot_field::{mix, DotField};
use crate::games::proto::away::{short, spell};
use crate::games::proto::kit;
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

/// 戦場の奥の端と手前の端 (面の高さに対する割合)。
const FAR: f32 = 0.50;
const NEAR: f32 = 0.95;
const HORIZON: f32 = 0.40;

pub fn lane_of(y: f32) -> f32 {
    ((y - FAR) / (NEAR - FAR)).clamp(-1.0, 1.0)
}

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 60);
    let (cast, tile) = if area.height >= 30 { (3, 4) } else { (3, 3) };
    let rows = if s.allies() > 4 { 2 } else { 1 };
    let casting = cast * s.allies().div_ceil(5) as u16;
    let below = casting + tile * rows + 1;
    let field = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(2 + below).max(4));
    head(s, v, f, area);
    war(s, v, f, field);
    overlay(s, v, f, field);
    let mut y = field.y + field.height;
    casts(s, v, f, Rect::new(area.x, y, area.width, casting), cs);
    y += casting;
    for row in 0..rows as usize {
        tiles(s, v, f, Rect::new(area.x, y, area.width, tile), cs, row);
        y += tile;
    }
    ui::skip_bar(f, Rect::new(area.x, y, area.width, 1), cs, SKIP, &SKIPS.map(spell));
    Some(field)
}

fn head(s: &State, v: &Show, f: &mut Frame, area: Rect) {
    let land = realm(s.realm);
    let tone = ui::color(land.tone);
    let mut line = vec![ui::bold(format!("{} {} ", s.realm + 1, land.name), tone)];
    line.extend((0..BATTLES).map(|b| -> Span { if b == BATTLES - 1 { ui::span("城", ALERT) } else if b < s.battle { ui::span("●", tone) } else { ui::span("○", if b == s.battle { TEXT } else { FAINT }) } }));
    ui::text(f, ui::row(area, 0), Line::from(line), Alignment::Right);
    let men: u32 = s.count.iter().sum();
    ui::text(f, ui::row(area, 1), Line::from(vec![ui::bold(format!("米 {}", short(v.rice)), GOLD), ui::span(format!("   兵 {men}"), TEXT)]), Alignment::Center);
}

fn war(s: &State, v: &Show, f: &mut Frame, field: Rect) {
    let mut d = DotField::for_area(field);
    let (w, h) = (d.width() as f32, d.height() as f32);
    let unit = w / 100.0;
    let scale = unit.round().max(1.0) as i32;
    let sc = scale as f32;
    let jolt = v.fx.jolt(v.time);
    let at = |x: f32, lane: f32| (x * unit + jolt.0, h * (FAR + (NEAR - FAR) * lane) + jolt.1);
    let land = s.realm as usize % REALMS.len();
    let tone = realm(s.realm).tone;
    let castle = s.battle == BATTLES - 1;
    art::scenery(&mut d, land, v.walk, v.time, (h * HORIZON) as i32, castle, sc);
    let front = s.units.iter().filter(|u| u.ours).map(|u| u.x).fold(0.0, f32::max);
    // ぶつかる所に土けむり。
    if s.phase == Phase::Clash && s.units.iter().any(|u| !u.ours && u.x < front + 14.0) {
        for i in 0..22 {
            let q = (v.time * 0.9 + kit::hash(i)).fract();
            let (x, y) = at(front + 3.0 + (kit::hash(i * 3) - 0.5) * 16.0, kit::hash(i * 5));
            d.glow(x, y - q * 12.0 * sc, (3.0 + q * 6.0) * sc, [0.86, 0.76, 0.62], 0.22 * (1.0 - q));
        }
    }
    if let Some(x) = s.cart {
        let (x, y) = at(x, 0.98);
        cart(&mut d, x, y, v.time, sc);
    }
    let marching: Vec<super::logic::Unit>;
    let units: &[super::logic::Unit] = if s.phase == Phase::Clash {
        &s.units
    } else {
        // 進む・立て直す間は、最後にいた顔ぶれがそのまま歩く。
        marching = parade(s, v);
        &marching
    };
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|&a, &b| units[a].lane.total_cmp(&units[b].lane));
    for i in order {
        let u = &units[i];
        let (x, y) = at(u.x, u.lane);
        let size = scale * if u.chief { 2 } else { 1 };
        let man = Man { kind: u.kind, ours: u.ours, rank: u.rank, chief: u.chief, moving: u.moving, lunge: u.lunge, hurt: u.hurt, id: u.id };
        art::man(&mut d, &man, x, y, v.time, tone, size);
        if u.stun > 0.0 {
            for k in 0..3 {
                let a = v.time * 6.0 + k as f32 * 2.1;
                d.glow(x + a.cos() * 5.0 * sc, y - 13.0 * sc * size as f32 / sc + a.sin() * 2.0, 2.0 * sc, [0.8, 0.7, 1.0], 0.9);
            }
        }
    }
    for a in &s.arrows {
        let (p, q) = (at(a.from.0, a.from.1), at(a.to.0, a.to.1));
        let arc = |t: f32| {
            let high = match a.kind {
                1 => 34.0,
                6 => 44.0,
                _ => 0.0,
            } * sc;
            (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t - 5.0 * sc - (t * (1.0 - t) * 4.0) * high)
        };
        let (head, tail) = (arc(a.t.min(1.0)), arc((a.t - 0.07).max(0.0)));
        match a.kind {
            6 => art_ball(&mut d, head, sc),
            9 => {
                for k in 0..7 {
                    let t = (a.t - k as f32 * 0.04).max(0.0);
                    let (x, y) = arc(t);
                    d.glow(x, y - 20.0 * sc * (1.0 - t), (7.0 - k as f32) * sc, [1.0, 0.5, 0.2], 0.8);
                }
            }
            _ => kit::line(&mut d, tail, head, if a.ours { [1.0, 0.96, 0.8] } else { [1.0, 0.5, 0.42] }, 1.0),
        }
    }
    for &(kind, ours, left) in &v.skills {
        art::skill(&mut d, kind, ours, 1.0 - left, v.time, h * FAR - 6.0 * sc, sc);
    }
    v.fx.draw(&mut d, |(x, y)| (x * unit + jolt.0, h * (NEAR - (NEAR - FAR) * y / DEEP) + jolt.1));
    tide(&mut d, s, v, w, sc);
    d.present(f, field);
}

fn art_ball(d: &mut DotField, at: (f32, f32), s: f32) {
    crate::games::proto::hirou::art::disc(d, at.0, at.1, 2.2 * s, [0.12, 0.12, 0.15]);
    d.glow(at.0, at.1, 4.0 * s, [1.0, 0.6, 0.3], 0.5);
}

fn cart(d: &mut DotField, x: f32, y: f32, time: f32, s: f32) {
    d.glow(x, y - 7.0 * s, 17.0 * s, kit::GOLD, 0.6);
    for (i, (ox, oy)) in [(-5.0, 4.0), (0.0, 4.0), (5.0, 4.0), (-2.5, 8.0), (2.5, 8.0), (0.0, 12.0)].into_iter().enumerate() {
        crate::games::proto::hirou::art::disc(d, x + ox * s, y - oy * s, 2.7 * s, if i % 2 == 0 { [1.0, 0.86, 0.48] } else { [0.92, 0.74, 0.36] });
    }
    for ox in [-5.0, 5.0] {
        kit::ring(d, x + ox * s, y - 0.5 * s + (time * 9.0).sin() * 0.4, 2.4 * s, [0.8, 0.6, 0.4], 1.0);
    }
}

/// 上の帯。赤が敵、兵の色が味方で、押している側が伸びる。
fn tide(d: &mut DotField, s: &State, v: &Show, w: f32, sc: f32) {
    let (x0, wide) = (w * 0.05, w * 0.90);
    let cut = v.tide.clamp(0.02, 0.98);
    for k in 0..wide as i32 {
        let ours = (k as f32 / wide) < cut;
        let c = if ours { [0.98, 0.80, 0.40] } else { [0.72, 0.18, 0.22] };
        (0..(3.0 * sc) as i32).for_each(|t| d.set(x0 as i32 + k, (2.0 * sc) as i32 + t, c));
    }
    d.glow(x0 + wide * cut, 3.5 * sc, 5.0 * sc, kit::WHITE, 0.9);
    if let Some(c) = s.chief() {
        kit::bar(d, w / 2.0, 7.0 * sc, (wide * 0.8) as i32, (2.0 * sc) as i32, (c.hp / c.max) as f32, [1.0, 0.36, 0.60]);
    }
}

/// 戦の合間に歩く味方。
fn parade(s: &State, v: &Show) -> Vec<super::logic::Unit> {
    let back = matches!(s.phase, Phase::Retreat(_));
    let mut list = super::logic::roster(s);
    for u in &mut list {
        u.moving = !matches!(s.phase, Phase::Join(_));
        let left = match s.phase {
            Phase::Retreat(t) => t,
            _ => 0.0,
        };
        u.x += if back { -10.0 + 14.0 * left / 2.6 } else { (v.time * 2.0 + u.id as f32).sin() };
    }
    if let Phase::Join(left) = s.phase {
        // 仲間になった将が、敵の側から歩いて来て隣に並ぶ。
        let k = s.realm as usize % KINDS;
        let mut u = list[0].clone();
        (u.kind, u.chief, u.ours, u.lane, u.id) = (k, true, true, 0.62, 3);
        (u.x, u.moving) = (52.0 + 8.0 * left, true);
        list.push(u);
    }
    list
}

fn overlay(s: &State, v: &Show, f: &mut Frame, field: Rect) {
    let y = field.height / 6;
    if let Some(b) = v.banners.first() {
        let tone = ui::color(b.tone.map(|c| c * kit::coarse((b.left / 0.3).min(1.0))));
        ui::label(f, field, y, Line::from(vec![ui::bold(format!("【{}】", b.mark), tone), ui::bold(format!(" {}", b.text), TEXT)]));
    }
    if let Some(h) = s.haul.filter(|_| v.haul_age < 6.0) {
        ui::label(f, field, y + 2, Line::from(vec![ui::span(format!("{}の留守 ", spell(h.secs)), QUIET), ui::bold(format!("米 {}", short(h.rice)), GOLD)]));
    }
}

/// 必殺の札。たまると光り、続けて押すと連携になる。
fn casts(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let n = s.allies().clamp(3, 5) as u16;
    let lines = s.allies().div_ceil(5) as u16;
    let tall = area.height / lines;
    let slots = (0..lines).flat_map(|i| ui::split(Rect::new(area.x, area.y + i * tall, area.width, tall), n));
    for (k, r) in slots.enumerate() {
        if k >= s.allies() {
            ui::button(f, r, cs, CAST + k as u16, Color::Rgb(34, 36, 42), vec![Line::from(ui::span("？", FAINT))]);
            continue;
        }
        let full = s.charge[k] >= 1.0;
        let pulse = if s.usable(k) { 0.5 * kit::blink(v.time) } else { 0.0 };
        let tone = mix(ARMY[k].tone, kit::WHITE, pulse + kit::coarse(v.lit[k]) * 0.5);
        let c = ui::color(tone.map(|x| x * if full { 1.0 } else { 0.30 + 0.25 * kit::coarse(s.charge[k]) }));
        // 細い札には1文字、余裕があれば技の名を出す。
        let name = if r.width as usize >= ARMY[k].skill.chars().count() * 2 + 2 { ARMY[k].skill } else { ARMY[k].name };
        let label = if full || r.width < 6 { ui::bold(name, c) } else { ui::span("▁▂▃▄▅▆▇"[..3 * ((s.charge[k] * 7.0) as usize + 1).min(7)].to_string(), c) };
        ui::button(f, r, cs, CAST + k as u16, c, vec![Line::from(label)]);
    }
}

/// 狭い札に収まる値段。入らない時は小数を落とし、それでも入らなければ位だけを出す。
fn snug(n: f64, room: usize) -> String {
    let fits = |text: &str| Span::raw(text.to_owned()).width() <= room;
    let long = short(n);
    if fits(&long) {
        return long;
    }
    let (whole, rest) = long.split_once('.').unwrap_or((&long, ""));
    let unit: String = long.chars().filter(|c| !c.is_ascii_digit() && *c != '.').collect();
    let brief = if rest.is_empty() { whole.to_owned() } else { format!("{whole}{unit}") };
    if fits(&brief) { brief } else { format!("{unit}+") }
}

/// 兵を雇う札。今の敵に強い兵種に▲。
fn tiles(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState, row: usize) {
    let foes = realm(s.realm).foes;
    for (i, r) in ui::split(area, 5).into_iter().enumerate() {
        let k = row * 5 + i;
        if k >= s.allies() {
            // 次に仲間になる将だけ、影が見える。
            let next = k == s.allies();
            let c = if next { ui::color(ARMY[k].tone.map(|x| x * 0.45)) } else { FAINT };
            ui::button(f, r, cs, HIRE + k as u16, if next { c } else { Color::Rgb(34, 36, 42) }, vec![Line::from(ui::span(if next { ARMY[k].name } else { "？" }, c)), Line::from(ui::span(if next { "城に" } else { "" }, FAINT))]);
            continue;
        }
        let (n, price) = s.offer(k);
        let can = s.rice >= price;
        let edge = foes.iter().map(|&b| against(k, b)).sum::<f64>() / foes.len() as f64;
        let sign = if edge > 1.15 { ui::span("▲", GOOD) } else if edge < 0.88 { ui::span("▼", ALERT) } else { ui::span("", TEXT) };
        let tone = ui::color(mix(ARMY[k].tone, kit::WHITE, kit::coarse(v.lit[k]) * 0.6));
        // 3桁の兵数が入らない細い札では、名と▲を残して数を省く。
        let count = Some(s.count[k].to_string()).filter(|n| 2 + n.len() + sign.width() <= r.width.saturating_sub(2) as usize);
        let mut lines = vec![Line::from(vec![ui::bold(ARMY[k].name, tone), ui::span(count.unwrap_or_default(), TEXT), sign])];
        if area.height > 3 {
            let cost = snug(price, r.width.saturating_sub(2) as usize);
            let more = if n > 1 { format!("+{n}") } else { cost };
            lines.push(Line::from(ui::span(more, if can { GOLD } else { FAINT })));
        }
        ui::button(f, r, cs, HIRE + k as u16, if can { tone } else { Color::Rgb(52, 54, 62) }, lines);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_price_never_loses_its_unit() {
        assert_eq!(super::snug(346e16, 4), "京+");
        assert_eq!(super::snug(6.4e12, 4), "6兆");
        assert_eq!(super::snug(281.0, 4), "281");
    }
}
