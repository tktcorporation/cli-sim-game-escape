//! 西へ、コンビニ — 描画 (読み取り専用)。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use super::art::{self, fill, Look, BRAND};
use super::data::*;
use super::logic::State;
use super::show::{Mood, Pick, Show, View, HAUL, MAP, RIDE, SIGN, SLOT, TRIP};
use super::{ADVANCE, BRANCH, SKIP, SKIPS};
use crate::dot_field::{self, mix, DotField};
use crate::games::proto::away::{short, spell};
use crate::games::proto::kit::{self, GOLD, WHITE};
use crate::games::proto::ui::{self, FAINT, GOOD, QUIET, TEXT};
use crate::input::ClickState;

/// 運んでいる商品を、指に隠れないよう持ち上げる高さ。
pub const LIFT: f32 = 9.0;
const FOOT: u16 = 5;
const MIN: (u16, u16) = (24, 24);

/// 桁の大きい金額は万・億で読ませる。
pub fn yen(n: f64) -> String {
    let n = n.floor();
    match n {
        n if n >= 1e5 => format!("¥{}", short(n)),
        n if n >= 1e3 => format!("¥{},{:03}", n as u64 / 1000, n as u64 % 1000),
        n => format!("¥{}", n as u64),
    }
}

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 40);
    if area.width < MIN.0 || area.height < MIN.1 {
        dot_field::hide();
        ui::text(f, ui::row(area, area.height / 2), Line::from(ui::bold("縦に長い画面で", TEXT)), Alignment::Center);
        return None;
    }
    let field = Rect::new(area.x, area.y + 1, area.width, area.height - 1 - FOOT);
    let mut d = DotField::for_area(field);
    v.view.set((d.width() as f32, d.height() as f32));
    if let Some(trip) = v.trip {
        ride(s, trip.to, trip.t, &mut d, v.time);
        d.present(f, field);
        if trip.t > RIDE {
            let line = Line::from(vec![ui::bold(CITIES[trip.to].name, TEXT), ui::bold(format!(" {}店", s.stores(trip.to)), ui::GOLD)]);
            ui::label(f, field, 2, line);
            ui::label(f, field, 6, Line::from(ui::bold(specialty(trip.to).name(), TEXT)));
        }
        return Some(field);
    }
    let l = v.layout(s);
    scene(s, v, l, &mut d);
    d.present(f, field);
    words(s, v, l, f, area, field);
    buttons(s, v, f, Rect::new(area.x, field.y + field.height, area.width, FOOT), cs);
    Some(field)
}

fn words(s: &State, v: &Show, l: View, f: &mut Frame, area: Rect, field: Rect) {
    if v.sold {
        // 左上は「戻る」のぶんを空ける。
        let line = vec![ui::bold(yen(s.money), ui::GOLD), ui::span("  ", QUIET), ui::bold(format!("+{}/秒", yen(s.rate())), GOOD)];
        ui::text(f, Rect::new(area.x + 8, area.y, area.width - 8, 1), Line::from(line), Alignment::Left);
    }
    let row = |y: f32| (y / l.h * field.height as f32) as u16;
    if v.sold {
        for (c, city) in CITIES.iter().enumerate() {
            let tone = match c {
                c if c == s.here => TEXT,
                c if c < s.shops.len() => ui::GOLD,
                c if Some(c) == s.frontier() => QUIET,
                _ => FAINT,
            };
            let wide = field.width / 4;
            let mid = (l.station(c).0 / l.w * field.width as f32) as u16;
            let at = Rect::new((field.x + mid).saturating_sub(wide / 2).max(field.x), field.y + row(MAP - 1.0), wide, 1);
            ui::text(f, at, Line::from(ui::bold(city.name, tone)), Alignment::Center);
        }
    }
    let floor = row(l.tray_top()).saturating_sub(1);
    let held = v.hold.map(|h| h.good).or(match v.pick {
        Some(Pick::Good(g)) => Some(g),
        Some(Pick::Slot(i)) => s.shop().shelf[i],
        None => None,
    });
    if let Some(h) = s.haul.filter(|_| v.haul_age < HAUL) {
        ui::label(f, field, floor, Line::from(vec![ui::span(format!("{}で ", spell(h.secs)), TEXT), ui::bold(format!("+{}", yen(h.coins)), ui::GOLD)]));
    } else if let Some((n, _)) = v.change.filter(|n| v.sold && n.0.abs() >= 1.0) {
        let (mark, tone) = if n > 0.0 { ('▲', GOOD) } else { ('▼', ui::ALERT) };
        ui::label(f, field, floor, Line::from(ui::bold(format!("{mark}{}/秒", yen(n.abs())), tone)));
    } else if let Some(g) = held.or(v.news.filter(|n| n.0 == Gift::Good).and_then(|_| s.known(s.here).last().map(|k| k.0))) {
        ui::label(f, field, floor, Line::from(vec![ui::bold(g.name(), TEXT), ui::bold(format!(" ¥{}", g.price()), ui::GOLD)]));
    }
    if let Some((_, n)) = s.next_gift(s.here).filter(|_| v.sold && s.shop().branches > 1) {
        let i = s.known(s.here).len();
        let (x, y) = l.tray(i.min(11));
        let left = ((x / l.w * field.width as f32) as u16).saturating_sub(2).min(field.width - 5);
        let at = Rect::new(field.x + left, field.y + row(y + 6.0), 5, 1);
        ui::text(f, at, Line::from(ui::bold(format!("あと{n}"), QUIET)), Alignment::Center);
    }
}

fn buttons(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    if !v.sold {
        return;
    }
    let pair = ui::split(Rect::new(area.x, area.y, area.width, FOOT - 1), 2);
    let mut pay = |r: Rect, action: u16, name: String, cost: f64| {
        let on = s.money >= cost;
        let lines = vec![Line::from(ui::bold(name, if on { TEXT } else { QUIET })), Line::from(ui::bold(yen(cost), if on { ui::GOLD } else { FAINT }))];
        ui::button(f, r, cs, action, if on { ui::GOLD } else { FAINT }, lines);
    };
    pay(pair[0], BRANCH, format!("{} +{}店", CITIES[s.here].name, CITIES[s.here].unit), s.branch_cost(s.here));
    if let Some(next) = s.frontier().filter(|_| s.all_stores() > 1) {
        pay(pair[1], ADVANCE, format!("{}へ ▶", CITIES[next].name), CITIES[next].entry);
    }
    if s.all_stores() > 2 {
        ui::skip_bar(f, ui::row(area, FOOT - 1), cs, SKIP, &SKIPS.map(spell));
    }
}

// ── 点描 ───────────────────────────────────────────────

fn scene(s: &State, v: &Show, l: View, d: &mut DotField) {
    let day = art::daylight(v.time);
    let (left, right) = l.store();
    let (shelf, floor, tray) = (l.shelf_top(), l.floor_top(), l.tray_top());
    art::sky(d, 0.0, floor, day, v.time);
    let ground = floor - SLOT.1;
    fill(d, 0.0, ground, l.w, floor, mix([0.065, 0.072, 0.14], [0.27, 0.36, 0.48], day));
    art::skyline(d, s.here, ground, ground - MAP - 4.0, day, v.time);
    if v.sold {
        map(s, v, l, d);
    }
    // 歩道。
    for y in floor as i32..tray as i32 {
        let k = (y as f32 - floor) / (tray - floor);
        let c = mix([0.13, 0.13, 0.18], [0.36, 0.37, 0.42], day * 0.8).map(|c| c * (1.05 - 0.35 * k));
        d.row_mut(y as usize).iter_mut().enumerate().for_each(|(x, p)| *p = if (x as i32 + y / 5 * 7) % 14 == 0 || y % 5 == 0 { c.map(|v| v * 0.88) } else { c });
    }
    store(s, v, l, d, (left, right, shelf, floor), day);
    // 店の明かりが歩道へこぼれる。
    d.glow(l.w / 2.0, floor + 4.0, 46.0, [1.0, 0.94, 0.80], 0.30 * (1.0 - 0.7 * day));
    guests(v, l, d, floor);
    tray_goods(s, v, l, d);
    v.fx.draw(d, |(x, y)| (x, -y));
    if let Some((g, slot, age)) = v.hint {
        hint(s, l, d, g, slot, age);
    }
    if let Some(h) = v.hold.filter(|h| h.moved) {
        d.glow(h.at.0, h.at.1 - LIFT, 14.0, GOLD, 0.35);
        art::good(d, h.good, h.at.0, h.at.1 - LIFT, Look::Plain);
    }
}

fn map(s: &State, v: &Show, l: View, d: &mut DotField) {
    art::coast(d, MAP, v.time);
    let last = s.shops.len() - 1;
    for c in 0..CITIES.len() - 1 {
        let (a, b) = (l.station(c), l.station(c + 1));
        kit::line(d, a, b, if c < last { [0.95, 0.80, 0.50] } else { [0.34, 0.38, 0.46] }, if c < last { 0.55 } else { 0.35 });
    }
    // 開いた街のあいだを、列車が行き来する。
    if last > 0 {
        let (a, b) = (l.station(0), l.station(last));
        let t = (v.time * 0.09).fract() * 2.0;
        let k = 1.0 - (t - 1.0).abs();
        art::train(d, (a.0 + (b.0 - a.0) * k, a.1), (if t < 1.0 { -1.0 } else { 1.0 }, 0.0), 8);
    }
    for (c, city) in CITIES.iter().enumerate() {
        let (x, y) = l.station(c);
        if c <= last {
            art::lights(d, (x, y), s.stores(c), 6.5, v.time, c as u32);
            continue;
        }
        if c > last + 1 {
            kit::ring(d, x, y, 3.0, [0.28, 0.31, 0.38], 0.9);
            continue;
        }
        // 次の街は、名物の絵で待っている。お金が貯まるほど下から色づく。
        let full = (s.money / city.entry).min(1.0) as f32;
        if full >= 1.0 {
            d.glow(x, y, 13.0, GOLD, 0.6 + 0.3 * (v.time * 5.0).sin());
        }
        art::filling(d, specialty(c), x, y, full);
    }
    let (x, _) = l.station(s.here);
    let bob = (v.time * 3.0).sin().round();
    (0..3).for_each(|k| fill(d, x - 2.0 + k as f32, 0.0 + k as f32 + bob, x + 3.0 - k as f32, 1.0 + k as f32 + bob, WHITE));
}

fn store(s: &State, v: &Show, l: View, d: &mut DotField, (left, right, shelf, floor): (f32, f32, f32, f32), day: f32) {
    let n = s.shop().branches;
    let night = 1.0 - day;
    // 看板。店が増えるほど、灯りと飾りが足されていく。
    d.glow(l.w / 2.0, shelf - 5.0, 40.0 + 2.0 * n.min(20) as f32, mix(BRAND[0], WHITE, 0.4), (0.10 + 0.020 * n.min(20) as f32) * (0.35 + 0.65 * night));
    let top = shelf - SIGN;
    for (k, c) in [(0.0, BRAND[0]), (3.0, BRAND[1]), (7.0, BRAND[2])].into_iter() {
        fill(d, left - 2.0, top + k, right + 2.0, shelf, c.map(|v| v * (0.80 + 0.2 * night)));
    }
    // 看板の印は、三日月。
    let mx = l.w / 2.0;
    for y in -4i32..=4 {
        for x in -4i32..=4 {
            let (a, b) = (((x * x + y * y) as f32).sqrt(), (((x - 2) * (x - 2) + (y + 1) * (y + 1)) as f32).sqrt());
            if a <= 4.2 {
                d.set(mx as i32 + x, (top + 4.5) as i32 + y, if b > 3.2 { [1.0, 0.86, 0.36] } else { [0.24, 0.16, 0.52] });
            }
        }
    }
    if n >= 7 {
        for i in 0..((right - left) / 6.0) as i32 {
            let on = (i + (v.time * 2.5) as i32) % 3 == 0;
            let x = left + 2.0 + i as f32 * 6.0;
            fill(d, x, top - 2.0, x + 2.0, top, if on { [1.0, 0.92, 0.60] } else { [0.62, 0.44, 0.24] });
            if on {
                d.glow(x + 1.0, top - 1.0, 4.0, GOLD, 0.5 * night);
            }
        }
    }
    if n >= 13 {
        // 屋上の大きな看板。
        let up = (top - 13.0).max(MAP + 1.0);
        if top - up > 6.0 {
            fill(d, mx - 15.0, up, mx + 15.0, top - 2.0, [0.16, 0.11, 0.30]);
            let hue = kit::rainbow(v.time * 0.12);
            for (i, x) in [-10.0, -3.5, 3.5, 10.0].into_iter().enumerate() {
                let on = (v.time * 2.0 + i as f32 * 0.25).fract() < 0.7;
                fill(d, mx + x - 2.0, up + 2.0, mx + x + 2.0, top - 4.0, hue.map(|c| c * if on { 1.0 } else { 0.35 }));
            }
            d.glow(mx, (up + top) / 2.0, 22.0, hue, 0.30 * (0.3 + 0.7 * night));
        }
    }
    if n >= 4 {
        // のぼり。
        let flags = if n >= 10 { 2 } else { 1 };
        for i in 0..flags {
            for side in [-1.0, 1.0] {
                // 店が画面いっぱいになったら、歩道の両端に立てる。
                let x = if side < 0.0 { (left - 6.0 - 6.0 * i as f32).max(0.0) } else { (right + 5.0 + 6.0 * i as f32).min(l.w - 6.0) };
                fill(d, x, floor - 17.0, x + 1.0, floor + 1.0, [0.5, 0.52, 0.6]);
                for y in 0..13 {
                    let wave = ((v.time * 4.0 + y as f32 * 0.6 + side).sin() * 0.8).round();
                    fill(d, x + 1.0 + wave, floor - 17.0 + y as f32, x + 5.0 + wave, floor - 16.0 + y as f32, BRAND[(i + (y as usize / 5)) % 3]);
                }
            }
        }
    }
    // 棚。
    fill(d, left, shelf, right, floor, [0.13, 0.15, 0.22]);
    let target = v.hold.filter(|h| h.moved).and_then(|h| l.drop_at(h.at));
    let placing = matches!(v.pick, Some(Pick::Good(_)));
    let best = best(s);
    for i in 0..l.slots {
        let (x, y) = l.slot(i);
        let (hw, hh) = (SLOT.0 / 2.0 - 1.0, SLOT.1 / 2.0);
        let new = v.news.is_some_and(|w| w.0 == Gift::Slot) && i + 1 == l.slots;
        let ring = target == Some(i) || v.pick == Some(Pick::Slot(i)) || new || (placing && kit::blink(v.time) > 0.5);
        for py in (y - hh) as i32..(y + hh) as i32 {
            let k = (py as f32 - y + hh) / SLOT.1;
            let c = mix([0.46, 0.53, 0.66], [0.27, 0.32, 0.43], k);
            ((x - hw) as i32..(x + hw) as i32).for_each(|px| d.set(px, py, c));
        }
        fill(d, x - hw, y + hh - 1.0, x + hw, y + hh, [0.80, 0.83, 0.90]);
        if ring {
            for (a, b, c, e) in [(-hw, -hh, hw, 1.0 - hh), (-hw, hh - 1.0, hw, hh), (-hw, -hh, 1.0 - hw, hh), (hw - 1.0, -hh, hw, hh)] {
                fill(d, x + a, y + b, x + c, y + e, GOLD);
            }
        }
        let Some(g) = s.shop().shelf[i] else {
            if v.idle_slot(s) == Some(i) {
                d.glow(x, y, 12.0, GOLD, 0.25 + 0.25 * (v.time * 4.0).sin());
            }
            continue;
        };
        let lifted = v.hold.is_some_and(|h| h.moved && h.slot == Some(i));
        let hop = (v.thud[i] * std::f32::consts::PI).sin().max(0.0) * 4.0;
        art::good(d, g, x, y - 1.5 - hop, if lifted { Look::Out } else { Look::Plain });
        coins(d, x, y + hh - 3.0, s.shop().heat[g as usize] / best, GOLD);
    }
    fill(d, left - 2.0, shelf, left, floor, [0.70, 0.73, 0.80]);
    fill(d, right, shelf, right + 2.0, floor, [0.70, 0.73, 0.80]);
}

/// いま一番欲しがられている物の大きさ。棒の長さの基準にする。
fn best(s: &State) -> f32 {
    s.known(s.here).iter().map(|k| s.shop().heat[k.0 as usize]).fold(1.0, f32::max)
}

/// 稼ぎの硬貨。1枚から4枚で、棚の物も置き場の物も同じ物差しで比べられる。
fn coins(d: &mut DotField, x: f32, y: f32, k: f32, c: dot_field::Rgb) {
    let n = if k < 0.06 { 0 } else { (k * 4.0).ceil().min(4.0) as i32 };
    for i in 0..n {
        let left = (x - (n * 4 - 1) as f32 / 2.0).round() as i32 + i * 4;
        for (dx, dy) in (0..9).map(|p| (p % 3, p / 3)) {
            let edge = dx != 1 && dy != 1;
            d.set(left + dx, y as i32 + dy, c.map(|v| v * if edge { 0.45 } else { 1.0 }));
        }
    }
}

fn guests(v: &Show, l: View, d: &mut DotField, floor: f32) {
    let base = l.tray_top() - 5.0;
    // 棚へ置く間は、吹き出しが棚を隠さないようにする。
    let clear = v.hold.is_some_and(|h| h.moved);
    let mut order: Vec<_> = v.guests.iter().collect();
    order.sort_by(|a, b| a.lane.total_cmp(&b.lane));
    for g in order {
        let foot = base + g.lane;
        let walking = !matches!(g.mood, Mood::Looking(_));
        let failed = g.got.is_none() && matches!(g.mood, Mood::Leaving);
        art::guest(d, g.face, g.x, foot, g.walked, walking, failed);
        match (g.got, g.mood) {
            (None, _) if clear => {}
            (None, _) => art::bubble(d, g.x, (foot - 25.0).max(floor - 4.0), g.want, failed),
            (Some(got), Mood::Looking(t)) => {
                // 棚から手元へ跳ぶ。
                let k = ((t - 0.25) / 0.4).clamp(0.0, 1.0);
                let from = g.from.map_or((g.x, floor), |i| l.slot(i.min(l.slots - 1)));
                let (tx, ty) = (g.x + 4.0, foot - 8.0);
                art::good(d, got, from.0 + (tx - from.0) * k, from.1 + (ty - from.1) * k - 7.0 * (k * std::f32::consts::PI).sin(), Look::Plain);
            }
            (Some(got), _) => {
                art::good(d, got, g.x + 4.0, foot - 8.0, Look::Plain);
                if got == g.want {
                    art::heart(d, g.x, foot - 21.0 - (g.walked * 0.2).sin());
                }
            }
        }
    }
}

fn tray_goods(s: &State, v: &Show, l: View, d: &mut DotField) {
    let top = l.tray_top();
    for y in top as i32..l.h as i32 {
        d.row_mut(y as usize).iter_mut().for_each(|p| *p = if y == top as i32 { [0.30, 0.31, 0.42] } else { [0.070, 0.074, 0.110] });
    }
    let (known, best) = (s.known(s.here), best(s));
    for (i, &(g, _)) in known.iter().enumerate() {
        let (x, y) = l.tray(i);
        let glow = v.glow[g as usize];
        if glow > 0.0 {
            d.glow(x, y, 13.0, [1.0, 0.56, 0.30], 0.6 * glow.min(1.0));
        }
        if v.pick == Some(Pick::Good(g)) {
            fill(d, x - 8.0, y - 9.0, x + 8.0, y + 9.0, [0.27, 0.24, 0.16]);
        }
        let shelved = s.shop().has(g);
        let hop = (glow.min(1.0) * std::f32::consts::PI).sin().max(0.0) * 3.0;
        art::good(d, g, x, y - 1.5 - hop, if shelved { Look::Out } else { Look::Plain });
        if !shelved {
            coins(d, x, y + 6.5, s.shop().heat[g as usize] / best, [1.0, 0.52, 0.28]);
        }
    }
    let Some((gift, _)) = s.next_gift(s.here).filter(|_| v.sold && s.shop().branches > 1 && known.len() < 12) else { return };
    let (x, y) = l.tray(known.len());
    match gift {
        Gift::Good => art::good(d, CITIES[s.here].goods[known.len()].0, x, y - 2.5, Look::Shadow),
        Gift::Slot => {
            // 次に増えるのは、棚。
            fill(d, x - 7.0, y - 8.0, x + 7.0, y + 3.0, [0.20, 0.23, 0.31]);
            fill(d, x - 7.0, y + 2.0, x + 7.0, y + 3.0, [0.42, 0.45, 0.54]);
            fill(d, x - 1.0, y - 6.0, x + 1.0, y, [0.52, 0.56, 0.66]);
            fill(d, x - 3.0, y - 4.0, x + 3.0, y - 2.0, [0.52, 0.56, 0.66]);
        }
    }
}

/// 手本。指が商品を棚へ運んで見せる。
fn hint(s: &State, l: View, d: &mut DotField, g: Good, slot: usize, age: f32) {
    let Some(i) = s.known(s.here).iter().position(|k| k.0 == g) else { return };
    let t = (age * 0.5).fract();
    let k = ((t - 0.15) / 0.45).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let (a, b) = (l.tray(i), l.slot(slot));
    let (x, y) = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
    if t < 0.90 {
        d.glow(b.0, b.1, 16.0, GOLD, 0.35);
        if t > 0.12 {
            art::good(d, g, x, y - 2.0, Look::Plain);
        }
        art::hand(d, x, y + 1.0);
    }
}

/// 街へ進む場面。列車が次の街へ着いて灯りがともり、地図が日本じゅうへ引く。
fn ride(s: &State, to: usize, t: f32, d: &mut DotField, time: f32) {
    let (a, b) = (CITIES[to - 1].at, CITIES[to].at);
    let gap = (a.0 - b.0).hypot(a.1 - b.1);
    let ease = |k: f32| {
        let k = k.clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let near = art::Cam { at: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), k: d.width() as f32 * 0.52 / gap };
    let far = art::Cam { at: (137.6, 38.0), k: (d.width() as f32 / 17.5).min(d.height() as f32 / 18.5) };
    let out = ease((t - RIDE - 0.7) / (TRIP - RIDE - 1.6));
    let k = near.k * (far.k / near.k).powf(out);
    // 寄り引きは、街が画面の外へ流れないよう、倍率に合わせて中心を動かす。
    let slide = if near.k > far.k * 1.01 { (near.k / k - 1.0) / (near.k / far.k - 1.0) } else { out };
    let cam = art::Cam { at: (near.at.0 + (far.at.0 - near.at.0) * slide, near.at.1 + (far.at.1 - near.at.1) * slide), k };
    art::japan(d, cam, time);
    let rode = ease(t / (RIDE - 0.2));
    for c in 0..to {
        let (p, q) = (cam.to(d, CITIES[c].at), cam.to(d, CITIES[c + 1].at));
        let k = if c + 1 == to { rode } else { 1.0 };
        kit::line(d, p, (p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k), [1.0, 0.86, 0.56], 0.8);
    }
    let reach = 4.0 + 6.0 * (1.0 - out);
    for (c, city) in CITIES[..to].iter().enumerate() {
        art::lights(d, cam.to(d, city.at), s.stores(c), reach, time, c as u32);
    }
    let (p, q) = (cam.to(d, a), cam.to(d, b));
    if t < RIDE {
        let long = (q.0 - p.0).hypot(q.1 - p.1).max(1.0);
        art::train(d, (p.0 + (q.0 - p.0) * rode, p.1 + (q.1 - p.1) * rode), ((q.0 - p.0) / long, (q.1 - p.1) / long), 13);
        kit::ring(d, q.0, q.1, 4.0 + (time * 4.0).sin(), WHITE, 0.6);
    } else {
        art::lights(d, q, s.stores(to), reach * 1.2, time, to as u32);
        let k = ((t - RIDE) / 0.9).min(1.0);
        kit::ring(d, q.0, q.1, 50.0 * k, GOLD, 1.2 * (1.0 - k));
        d.glow(q.0, q.1, 26.0, GOLD, 1.1 * (1.0 - k));
        // 着いた街の名物が、大きく現れる。
        let (x, y) = (d.width() as f32 / 2.0, 27.0 - 5.0 * (k * std::f32::consts::PI).sin());
        d.glow(x, y, 20.0, GOLD, 0.5);
        art::good(d, specialty(to), x, y, Look::Plain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::{backend::TestBackend, Terminal};

    fn draw(s: &State, v: &Show, w: u16, h: u16) -> (String, ClickState) {
        let mut cs = ClickState::new();
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| {
            render(s, v, f, f.area(), &mut cs);
        })
        .unwrap();
        (crate::tui_inspect::buffer_text(t.backend().buffer()), cs)
    }

    #[test]
    fn money_and_shops_appear_only_after_the_first_sale() {
        let mut s = State::new(1);
        let mut v = Show::new(&s);
        assert!(!draw(&s, &v, 33, 30).0.contains('¥'));
        s.pay(0, Good::Onigiri);
        v.sold = true;
        let text = draw(&s, &v, 33, 30).0;
        assert!(text.contains("¥150") && text.contains("東京 +1店") && text.contains("大阪"), "{text}");
    }

    #[test]
    fn every_scene_draws_at_every_size() {
        let mut s = State::new(1);
        s.money = 1e12;
        for city in 0..CITIES.len() {
            for n in [1, 9, 40] {
                s.shops[city].branches = n;
                let v = Show::new(&s);
                for (w, h) in [(33, 30), (33, 38), (24, 24), (120, 40), (40, 60)] {
                    draw(&s, &v, w, h);
                }
            }
            if city + 1 < CITIES.len() {
                let mut v = Show::new(&s);
                v.advance(&mut s);
                for t in [0.1, 1.5, 2.5, 4.0, 5.1] {
                    v.trip.as_mut().unwrap().t = t;
                    draw(&s, &v, 33, 30);
                }
            }
        }
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_store() {
        let mut s = State::new(1);
        s.shops[0].branches = 14;
        for (i, k) in s.known(0).iter().take(6).enumerate() {
            s.put(i, k.0);
        }
        let mut v = Show::new(&s);
        (0..600).for_each(|_| v.step(&mut s, Default::default()));
        eprintln!("{}", draw(&s, &v, 33, 38).0);
    }
}
