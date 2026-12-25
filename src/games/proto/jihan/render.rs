//! 自販機 — 描画 (読み取り専用)。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::dot_field::{self, mix, DotField, Rgb};
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

use super::art::{self, bubble, can, coin, dweller, heart, omen, person, steam, tiny, Brush, Clip, Look, COIN, FRESH, RED, WHITE};
use super::goods::{Sky, GOODS, PEOPLE, PLACES, SHELF, TOWN};
use super::logic::{cabinet, slot_at, tile, tray_at, State, View, Visit, BAND, BORED_MAX, DAY_STEPS, LIFT, SLOTS, STAND, TRAY, TRIPS, WALK};
use super::{BUY, HURRY, LEARN, OPEN, REFILL, SKIP, TO_TOWN};

const HEADER: u16 = 2;
const FOOTER: u16 = 4;
/// 「町」へ戻るボタンの幅。
const BACK: u16 = 6;
/// 自販機と缶の棚が重ならずに入る高さ。横向きの電話では足りない。
const MIN_ROWS: u16 = 20;
/// 道ばたに見せておく缶の列。
const PILE_ROWS: usize = 3;
const WEEK: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 40);
    header(s, f, area);
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - FOOTER);
    if field.height < MIN_ROWS {
        dot_field::hide();
        ui::text(f, ui::row(area, area.height / 2), Line::from(ui::bold("画面を縦にする", TEXT)), Alignment::Center);
        return None;
    }
    let mut dots = DotField::for_area(field);
    let view = (dots.width() as f32, dots.height() as f32);
    s.size.set(view);
    match s.view {
        View::Town => town(s, &mut dots, view),
        View::At(place) => corner(s, place, &mut dots, view),
    }
    dots.present(f, field);
    let cell = |x: f32, y: f32| ((x / view.0 * field.width as f32) as u16, (y / view.1 * field.height as f32).round() as u16);
    match s.view {
        View::Town => town_words(s, f, field, view, &cell),
        View::At(place) => corner_words(s, place, f, field, view, &cell),
    }
    let foot = Rect::new(area.x, field.y + field.height, area.width, FOOTER);
    controls(s, f, Rect::new(foot.x, foot.y, foot.width, FOOTER - 1), cs);
    ui::skip_bar(f, ui::row(foot, FOOTER - 1), cs, SKIP, &["1日".into(), "2週間".into()]);
    Some(field)
}

fn yen(n: u32) -> String {
    let digits = n.to_string();
    let head = digits.len() % 3;
    let mut out = digits[..head].to_string();
    for part in digits.as_bytes()[head..].chunks(3) {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(std::str::from_utf8(part).unwrap_or_default());
    }
    out
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let playing = s.playing.is_some();
    // 早回しの間は、もう次の日へ進んだ暦を1日戻して見せる。
    let day = if playing { s.day.saturating_sub(1) } else { s.day };
    let date = vec![ui::bold(format!("{}日目", day + 1), TEXT), ui::span(format!(" {}", WEEK[day as usize % 7]), if State::weekend(day) { ALERT } else { QUIET })];
    // 左上は「戻る」のぶんを空ける。
    ui::text(f, Rect::new(area.x + 8, area.y, area.width - 8, 1), Line::from(date), Alignment::Left);
    ui::text(f, ui::row(area, 0), Line::from(ui::bold(format!("◎{} ", yen(s.shown_money())), GOLD)), Alignment::Right);
    if !playing {
        let left = s.trips_left();
        let trips = vec![ui::span(" 軽トラ ", QUIET), ui::bold("●".repeat(left as usize), GOLD), ui::span("○".repeat((TRIPS - left) as usize), FAINT)];
        ui::text(f, ui::row(area, 1), Line::from(trips), Alignment::Left);
    }
    let t = s.tally(if let View::At(p) = s.view { Some(p) } else { None }, s.board_time());
    if playing || t.sold + t.missed > 0 {
        let word = vec![ui::bold(format!("売れた{}", t.sold), GOOD), ui::span("  ", QUIET), ui::bold(format!("買えず{} ", t.missed), if t.missed > 0 { ALERT } else { QUIET })];
        ui::text(f, ui::row(area, 1), Line::from(word), Alignment::Right);
    }
}

fn controls(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let away = |f: &mut Frame, cs: &mut ClickState| {
        ui::button(f, Rect::new(area.x, area.y, BACK, area.height), cs, TO_TOWN, FAINT, vec![Line::from(ui::bold("町", TEXT))]);
        Rect::new(area.x + BACK, area.y, area.width - BACK, area.height)
    };
    if s.playing.is_some() {
        let area = if s.view != View::Town && s.owned() > 1 { away(f, cs) } else { area };
        ui::button(f, area, cs, HURRY, if s.hurry { GOLD } else { FAINT }, vec![Line::from(ui::bold("▶▶", if s.hurry { GOLD } else { TEXT }))]);
        return;
    }
    let row = |on: bool, word: String, tone| (if on { tone } else { FAINT }, vec![Line::from(ui::bold(word, if on { TEXT } else { QUIET }))]);
    let open = if s.ready > 0 { row(s.can_open(), "あける ▶".into(), GOOD) } else { row(false, "また明日".into(), QUIET) };
    let View::At(place) = s.view else {
        ui::button(f, area, cs, OPEN, open.0, open.1);
        return;
    };
    let alone = s.owned() == 1 && s.money < TOWN[1].price && s.day < 2;
    let parts = ui::split(if alone { area } else { away(f, cs) }, 2);
    let locked = s.chosen.filter(|&i| !s.known[i]);
    let (action, (edge, words)) = match (&s.machines[place], locked) {
        (None, _) => (BUY, row(s.money >= TOWN[place].price, format!("◎{}", yen(TOWN[place].price)), GOLD)),
        (_, Some(i)) => (LEARN, row(s.money >= SHELF[i].unlock, format!("◎{}", yen(SHELF[i].unlock)), GOLD)),
        _ => {
            let cost = s.refill_cost(place);
            (REFILL, row(cost > 0 && s.reachable(place), if cost > 0 { format!("補充◎{}", yen(cost)) } else { "補充".into() }, GOLD))
        }
    };
    ui::button(f, parts[0], cs, action, edge, words);
    ui::button(f, parts[1], cs, OPEN, open.0, open.1);
}

type ToCell<'a> = &'a dyn Fn(f32, f32) -> (u16, u16);

fn town_words(s: &State, f: &mut Frame, field: Rect, view: (f32, f32), cell: ToCell) {
    if s.playing.is_none() {
        for (i, r) in ui::split(ui::row(field, 0), 3).into_iter().enumerate() {
            let day = s.day + i as u32;
            let name = if i == 0 { "つぎ ".to_string() } else { String::new() } + WEEK[day as usize % 7];
            ui::text(f, r, Line::from(ui::bold(name, if State::weekend(day) { ALERT } else if i == 0 { TEXT } else { QUIET })), Alignment::Center);
        }
    }
    for (i, place) in TOWN.iter().enumerate() {
        let (x, y, w, _) = tile(view, i);
        let (cx, cy) = cell(x, y + 2.0);
        let width = cell(w, 0.0).0;
        let at = Rect::new(field.x + cx + 1, field.y + cy.min(field.height - 1), width.saturating_sub(1), 1);
        let owned = s.machines[i].is_some();
        ui::text(f, at, Line::from(ui::bold(place.name, if owned { TEXT } else { QUIET })), Alignment::Left);
        if !owned && at.y + 2 < field.y + field.height {
            let price = ui::bold(format!("◎{}", yen(place.price)), if s.money >= place.price { GOLD } else { FAINT });
            ui::text(f, Rect { y: at.y + 2, ..at }, Line::from(price), Alignment::Center);
        }
    }
}

fn corner_words(s: &State, place: usize, f: &mut Frame, field: Rect, view: (f32, f32), cell: ToCell) {
    let name = Rect::new(field.x + 1, field.y, field.width - 2, 1);
    ui::text(f, name, Line::from(ui::bold(TOWN[place].name, TEXT)), Alignment::Right);
    if s.playing.is_some() || s.machines[place].is_none() {
        return;
    }
    let row = cell(0.0, view.1 - TRAY - 4.0).1;
    if let Some(i) = s.held.map(|h| h.item).or(s.chosen) {
        let g = &SHELF[i];
        let tone = if s.known[i] { ui::color(mix(g.color(), WHITE, 0.25)) } else { QUIET };
        ui::label(f, field, row, Line::from(vec![ui::bold(g.name, tone), ui::span(format!("  ◎{}", g.price), GOLD), ui::span(format!(" 仕入{}", g.cost), QUIET)]));
        if s.machines[place].as_ref().is_some_and(|m| m.stale[i] >= 3) && row > 0 {
            ui::label(f, field, row - 1, Line::from(ui::span("見飽きられている", QUIET)));
        }
    } else if s.machines[place].as_ref().is_some_and(|m| m.slots.iter().all(|x| x.item.is_none())) {
        ui::label(f, field, row, Line::from(ui::bold("缶を棚へ", TEXT)));
    } else if s.complete() {
        ui::label(f, field, row, Line::from(ui::bold("町じゅうに灯りがついた", GOLD)));
    }
}

// ── 点描 ──────────────────────────────────────────────

/// 画面の時刻 (0=夜明け, 1=夜) と天気。並べている間は、夜の店先。
fn hour(s: &State) -> (f32, Sky) {
    match s.playing {
        Some(p) => (p as f32 / (DAY_STEPS + 2 * WALK + STAND) as f32, s.sky(s.day.saturating_sub(1))),
        None => (1.0, Sky::Mild),
    }
}

/// 客の歩み。
enum Gait {
    Coming(f32),
    Standing(f32),
    Leaving(f32),
}

fn gait(v: &Visit, playing: u32) -> Option<Gait> {
    let t = playing as f32 - v.at * DAY_STEPS as f32;
    let (walk, stand) = (WALK as f32, STAND as f32);
    match t {
        t if t < 0.0 => None,
        t if t < walk => Some(Gait::Coming(t / walk)),
        t if t < walk + stand => Some(Gait::Standing((t - walk) / stand)),
        t if t < 2.0 * walk + stand => Some(Gait::Leaving((t - walk - stand) / walk)),
        _ => None,
    }
}

fn whole(view: (f32, f32)) -> Clip {
    (0, 0, view.0 as i32, view.1 as i32)
}

fn town(s: &State, dots: &mut DotField, view: (f32, f32)) {
    let time = s.clock as f32 / 60.0;
    let (t, sky) = hour(s);
    let mut b = Brush { field: dots, clip: (0, 0, view.0 as i32, BAND as i32) };
    art::heaven(&mut b, t, sky, time, 7);
    if s.playing.is_none() {
        for i in 0..3 {
            omen(&mut b, view.0 * (i as f32 * 2.0 + 1.0) / 6.0, 15.5, s.forecast(i), [1.0, 0.72, 0.48][i as usize], time);
        }
    }
    for i in 0..PLACES {
        window(s, i, &mut b, view, t, sky, time);
    }
}

/// 町の小窓1つ。
fn window(s: &State, place: usize, b: &mut Brush, view: (f32, f32), t: f32, sky: Sky, time: f32) {
    let (x, y, w, h) = tile(view, place);
    b.clip = (x as i32 + 1, y as i32 + 1, (x + w) as i32 - 1, (y + h) as i32 - 1);
    let ground = y + h - 7.0;
    art::heaven(b, t, sky, time, place as u32 + 20);
    art::street(b, place, t, time, ground);
    let Some(m) = &s.machines[place] else {
        let (l, top, r, bottom) = b.clip;
        for py in top..bottom {
            (l..r).for_each(|px| b.veil(px, py, [0.03, 0.03, 0.06], 0.66));
        }
        return;
    };
    let shown_day = if s.playing.is_some() { s.day.saturating_sub(1) } else { s.day };
    if s.festival(shown_day) == Some(place) {
        art::lanterns(b, y + 10.0, time);
    }
    // 自販機。6つの小さな灯りが棚で、売り切れると赤くなる。
    let (mx, top) = (x + w * 0.68, ground - 17.0);
    let night = 1.0 - 0.6 * art::daylight(t);
    b.glow(mx, ground - 8.0, 20.0, [0.72, 0.84, 1.0], 0.55 * night);
    b.block(mx - 7.0, top, mx + 7.0, ground + 1.0, [0.80, 0.22, 0.24]);
    b.block(mx - 6.0, top + 1.0, mx + 6.0, top + 12.0, [0.88, 0.93, 1.0]);
    b.block(mx - 4.0, ground - 3.0, mx + 4.0, ground - 1.0, [0.16, 0.07, 0.09]);
    for (i, slot) in s.shown_slots(place).iter().enumerate() {
        let (cx, cy) = (mx - 4.0 + 4.0 * (i % 3) as f32, top + 3.0 + 5.0 * (i / 3) as f32);
        let c = match slot.item {
            Some(item) if slot.left > 0 => SHELF[item].color(),
            Some(_) => [0.75, 0.16, 0.14],
            None => [0.62, 0.66, 0.74],
        };
        b.block(cx - 1.0, cy - 1.0, cx + 2.0, cy + 3.0, c);
    }
    (0..m.fans()).for_each(|k| b.block(mx - 6.0 + 3.0 * k as f32, top - 3.0, mx - 4.0 + 3.0 * k as f32, top - 1.0, [1.0, 0.45, 0.55]));
    match s.playing {
        Some(p) => {
            for (i, v) in m.visits.iter().enumerate() {
                let Some(g) = gait(v, p) else { continue };
                let (edge, stop, feet) = (x - 3.0, mx - 12.0 - (i % 3) as f32 * 3.0, ground + 2.0 + (i % 3) as f32 * 1.5);
                match g {
                    Gait::Coming(k) => dweller(b, edge + (stop - edge) * k, feet, v.person, k * 8.0),
                    Gait::Standing(k) => {
                        dweller(b, stop, feet, v.person, 0.0);
                        if v.got.is_some() {
                            coin(b, stop, feet - 11.0 - 5.0 * k, 1.2);
                        }
                    }
                    Gait::Leaving(k) => {
                        let at = stop + (edge - stop) * k;
                        dweller(b, at, feet, v.person, k * 8.0);
                        match v.got {
                            Some(item) => b.block(at + 2.0, feet - 5.0, at + 4.0, feet - 2.0, SHELF[item].color()),
                            None => tiny(b, at, feet - 13.0, v.want),
                        }
                    }
                }
            }
        }
        None => {
            // 明日の人出を、待っている人影の数で見せる。
            let crowd = s.crowd(place, s.day);
            let n = (crowd / 11.0).round().clamp(0.0, 9.0) as usize;
            for i in 0..n {
                dweller(b, x + 5.0 + (i % 5) as f32 * 4.5, ground + 1.0 + (i / 5) as f32 * 3.0, passer(place, (i as f32 + 0.5) / n as f32), 0.0);
            }
            for (i, item) in wants(s, place).into_iter().take(3).enumerate() {
                let (wx, wy) = (x + 6.0 + 8.0 * i as f32, ground - 15.0 + (time * 2.0 + i as f32).sin());
                b.disc(wx, wy, 4.2, [0.16, 0.17, 0.25]);
                tiny(b, wx, wy, item);
            }
            if s.visited[place] {
                truck(b, x + w - 9.0, ground + 5.0);
            }
        }
    }
    art::weather(b, sky, time, place as u32 + 40);
}

/// 客層の比を並べた帯の、`at` (0..1) の所にいる人。
fn passer(place: usize, at: f32) -> usize {
    let mix = &TOWN[place].mix;
    let mut share = at * mix.iter().sum::<f32>();
    (0..PEOPLE)
        .find(|&k| {
            share -= mix[k];
            share < 0.0
        })
        .unwrap_or(0)
}

fn truck(b: &mut Brush, x: f32, y: f32) {
    b.block(x - 6.0, y - 6.0, x + 2.0, y - 1.0, [0.62, 0.66, 0.72]);
    b.block(x + 2.0, y - 5.0, x + 6.0, y - 1.0, WHITE);
    b.block(x + 4.0, y - 5.0, x + 6.0, y - 3.0, [0.30, 0.44, 0.60]);
    b.block(x - 4.0, y - 1.0, x - 2.0, y + 1.0, [0.08; 3]);
    b.block(x + 2.0, y - 1.0, x + 4.0, y + 1.0, [0.08; 3]);
}

/// 昨日買えずに帰った客の欲しい物。人数の多い順に、重ねずに。
fn wants(s: &State, place: usize) -> Vec<usize> {
    let Some(m) = &s.machines[place] else { return vec![] };
    let count = |i: usize| m.wishes.iter().filter(|w| w.1 == i).count();
    let mut all: Vec<usize> = (0..GOODS).filter(|&i| count(i) > 0).collect();
    all.sort_by_key(|&i| std::cmp::Reverse(count(i)));
    all
}

fn corner(s: &State, place: usize, dots: &mut DotField, view: (f32, f32)) {
    let time = s.clock as f32 / 60.0;
    let (t, sky) = hour(s);
    let (left, top, width, tall) = cabinet(view);
    let ground = top + tall;
    let floor = view.1 - TRAY;
    let owned = s.machines[place].is_some();
    let mut b = Brush { field: dots, clip: (0, 0, view.0 as i32, if s.playing.is_some() || !owned { view.1 as i32 } else { floor as i32 }) };
    art::heaven(&mut b, t, sky, time, place as u32 + 20);
    art::street(&mut b, place, t, time, ground);
    let shown_day = if s.playing.is_some() { s.day.saturating_sub(1) } else { s.day };
    if s.festival(shown_day) == Some(place) {
        art::lanterns(&mut b, 9.0, time);
    }
    machine(s, place, &mut b, view, art::daylight(t), time);
    if !owned {
        for py in 0..view.1 as i32 {
            (0..view.0 as i32).for_each(|px| b.veil(px, py, [0.03, 0.03, 0.06], 0.55));
        }
        // どんな客が来る場所かを、台を置く前に見せる。
        for i in 0..5 {
            person(&mut b, view.0 * (0.14 + 0.18 * i as f32), ground + 22.0 + (i % 2) as f32 * 5.0, passer(place, (i as f32 + 0.5) / 5.0), i % 2 == 0, 0.0, false);
        }
        return;
    }
    match s.playing {
        Some(p) => {
            pile(s.machines[place].as_ref().map_or(&[], |m| &m.visits), s.shown_time(), &mut b, view);
            crowd(s, place, p, &mut b, (left, ground, width));
            art::weather(&mut b, sky, time, 3);
        }
        None => {
            for y in 0..25 {
                (0..25).for_each(|x| b.veil(x, y, [0.03, 0.04, 0.09], 0.72));
            }
            omen(&mut b, 12.0, 12.0, s.forecast(0), 1.0, time);
            waiting(s, place, &mut b, left, ground, time);
            b.clip = whole(view);
            tray(s, place, &mut b, view, time);
            hint(s, place, &mut b, view, time);
            if let Some(h) = s.held.filter(|h| h.moved) {
                b.glow(h.x, h.y - LIFT, 13.0, SHELF[h.item].color(), 0.35);
                can(&mut b, h.x, h.y - LIFT, h.item, FRESH);
            }
        }
    }
}

fn machine(s: &State, place: usize, b: &mut Brush, view: (f32, f32), day: f32, time: f32) {
    let (x, y, w, h) = cabinet(view);
    b.glow(x + w / 2.0, y + h * 0.45, w * 0.95, [0.72, 0.84, 1.0], 0.40 * (1.0 - 0.6 * day));
    let red = [0.82, 0.23, 0.25];
    for py in 0..h as i32 {
        for px in 0..w as i32 {
            let round = if px == 0 || px == w as i32 - 1 { 0.62 } else if py == 0 { 1.2 } else { 1.0 - 0.18 * py as f32 / h };
            b.dot(x as i32 + px, y as i32 + py, red.map(|c: f32| (c * round).min(1.0)));
        }
    }
    let gap = (h - 14.0) / 5.0 * 2.0;
    let glass = y + 7.0 + gap * 2.0;
    b.block(x + 3.0, y + 2.0, x + w - 3.0, y + 5.0, [1.0, 0.95, 0.86]);
    b.block(x + 3.0, y + 7.0, x + w - 3.0, glass + 1.0, [0.70, 0.77, 0.86]);
    b.block(x + 4.0, y + 8.0, x + w - 4.0, glass, [0.90, 0.95, 1.0]);
    b.block(x + 12.0, y + h - 8.0, x + w - 12.0, y + h - 2.0, [0.15, 0.07, 0.09]);
    b.block(x, y + h, x + w, y + h + 2.0, [0.20, 0.09, 0.11]);
    let slots = s.shown_slots(place);
    let stale = s.machines[place].as_ref().map(|m| m.stale);
    let depth = s.machines[place].as_ref().map_or(1, |m| m.depth());
    let target = s.held.filter(|h| h.moved).and_then(|h| (0..SLOTS).find(|&i| {
        let at = slot_at(view, i);
        (h.x - at.0).abs() < 9.5 && (h.y - LIFT - at.1).abs() < 11.5
    }));
    for (i, slot) in slots.iter().enumerate() {
        let (cx, cy) = slot_at(view, i);
        let base = cy + gap / 2.0 - 3.0;
        let drop = s.thud.filter(|t| t.0 == i).map_or(0.0, |t| (t.1 as f32 / 14.0).powi(2) * 5.0);
        if target == Some(i) {
            b.block(cx - 8.5, cy - gap / 2.0 + 1.0, cx + 8.5, base + 2.0, [1.0, 0.90, 0.58]);
        }
        // 残りの本数。空になると赤い灯り。
        b.block(cx - 6.0, base, cx + 7.0, base + 2.0, if slot.item.is_some() && slot.left == 0 { RED } else { [0.60, 0.67, 0.76] });
        let Some(item) = slot.item else { continue };
        let full = 13.0 * (slot.left as f32 / depth as f32).min(1.0);
        b.block(cx - 6.0, base, cx - 6.0 + full, base + 2.0, if SHELF[item].hot { [0.98, 0.48, 0.30] } else { [0.26, 0.60, 1.0] });
        if slot.left == 0 {
            can(b, cx, cy - 2.0, item, Look { level: 0.86, faded: 1.0, shadow: false });
            continue;
        }
        let faded = stale.map_or(0.0, |v| v[item] as f32 / BORED_MAX as f32);
        can(b, cx, cy - 2.0 - drop, item, Look { faded, ..FRESH });
        if SHELF[item].hot {
            steam(b, cx, cy - 7.0, time + i as f32 * 0.4, -0.35);
        }
    }
}

/// 昨日買えずに帰った客が、欲しい物を思い浮かべて待っている。
fn waiting(s: &State, place: usize, b: &mut Brush, left: f32, ground: f32, time: f32) {
    let Some(m) = &s.machines[place] else { return };
    let room = ((left - 2.0) / 18.0) as usize;
    for (i, item) in wants(s, place).into_iter().take(room.min(4)).enumerate() {
        let joy = m.slots.iter().any(|x| x.item == Some(item) && x.left > 0);
        let who = m.wishes.iter().find(|w| w.1 == item).map_or(0, |w| w.0);
        let x = left - 10.0 - 18.0 * i as f32;
        let sway = (time * 2.2 + i as f32 * 1.7).sin();
        person(b, x, ground + 1.0, who, true, if joy { time * 2.0 } else { 0.0 }, !joy);
        bubble(b, x, ground - 35.0 + sway, item, joy);
        let n = m.wishes.iter().filter(|w| w.1 == item).count();
        (0..n).for_each(|k| b.block(x - 4.0 + 3.0 * k as f32, ground - 48.0 + sway, x - 2.0 + 3.0 * k as f32, ground - 46.0 + sway, if joy { COIN } else { RED }));
    }
}

fn tray(s: &State, place: usize, b: &mut Brush, view: (f32, f32), time: f32) {
    let floor = view.1 - TRAY;
    b.block(0.0, floor, view.0, view.1, [0.075, 0.078, 0.115]);
    b.block(0.0, floor, view.0, floor + 1.0, [0.22, 0.23, 0.32]);
    let stale = s.machines[place].as_ref().map_or([0; GOODS], |m| m.stale);
    for (item, &bored) in stale.iter().enumerate() {
        let (x, y) = tray_at(view, item);
        if s.chosen == Some(item) {
            b.block(x - 7.0, y - 11.0, x + 8.0, y + 10.0, [0.24, 0.22, 0.16]);
            b.block(x - 7.0, y + 9.0, x + 8.0, y + 10.0, COIN);
        }
        if !s.known[item] {
            let near = s.money >= SHELF[item].unlock;
            can(b, x, y, item, Look { shadow: true, level: if near { 2.2 } else { 1.0 }, faded: 0.0 });
            if near {
                b.glow(x, y, 9.0, COIN, 0.30 + 0.15 * (time * 3.0).sin());
            }
            continue;
        }
        can(b, x, y, item, Look { faded: bored as f32 / BORED_MAX as f32, ..FRESH });
        if SHELF[item].hot {
            steam(b, x, y - 5.0, time + item as f32 * 0.3, 0.5);
        }
    }
}

/// 最初の1本だけ、指の動きで置き方を見せる。
fn hint(s: &State, place: usize, b: &mut Brush, view: (f32, f32), time: f32) {
    let empty = s.machines[place].as_ref().is_some_and(|m| m.slots.iter().all(|x| x.item.is_none()));
    if !empty || s.day > 0 || s.held.is_some() || s.chosen.is_some() {
        return;
    }
    let t = (time * 0.45).fract();
    let k = ((t - 0.15) / 0.55).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let (a, z) = (tray_at(view, 2), slot_at(view, 1));
    let (x, y) = (a.0 + (z.0 - a.0) * k, a.1 + (z.1 - a.1) * k);
    let ink: Rgb = [1.0, 0.86, 0.72];
    if t < 0.86 {
        can(b, x, y, 2, FRESH);
        b.block(x + 2.0, y + 3.0, x + 5.0, y + 13.0, ink);
        b.block(x + 1.0, y + 9.0, x + 10.0, y + 17.0, ink.map(|c| c * 0.92));
    }
}

/// 道ばたに並んでいく、その日売れた缶。買えなかった物は赤い影で混ざる。
/// 自販機に被らないよう、多い日は新しい列だけを残して送る。
fn pile(visits: &[Visit], now: f32, b: &mut Brush, view: (f32, f32)) {
    let per_row = (((view.0 - 6.0) / 5.0) as usize).max(1);
    let seen = visits.iter().filter(|v| v.at <= now).count();
    let first = seen.div_ceil(per_row).saturating_sub(PILE_ROWS);
    for (i, v) in visits.iter().take(seen).enumerate().skip(first * per_row) {
        let x = 5.0 + 5.0 * (i % per_row) as f32;
        let y = view.1 - 5.0 - 7.0 * (PILE_ROWS - 1 - (i / per_row - first)) as f32;
        match v.got {
            Some(item) => tiny(b, x, y, item),
            None => {
                b.block(x - 1.0, y - 3.0, x + 2.0, y + 3.0, SHELF[v.want].color().map(|c| c * 0.22));
                b.block(x - 1.0, y + 2.0, x + 2.0, y + 3.0, RED);
            }
        }
    }
}

/// 早回しの客。買えた人は缶を持って、買えなかった人は欲しい物を浮かべて帰る。
fn crowd(s: &State, place: usize, playing: u32, b: &mut Brush, (left, ground, width): (f32, f32, f32)) {
    let Some(m) = &s.machines[place] else { return };
    for (i, v) in m.visits.iter().enumerate() {
        let Some(g) = gait(v, playing) else { continue };
        // 奥から手前へ3列に散らし、重なっても1人ずつ見えるようにする。
        let lane = (i * 2 % 3) as f32;
        let feet = ground + 4.0 + lane * 11.0;
        let right = i % 4 == 3;
        let stop = if right { left + width * 0.72 - lane * 9.0 } else { left - 5.0 + lane * 9.0 };
        let edge = if right { b.clip.2 as f32 + 8.0 } else { -8.0 };
        match g {
            Gait::Coming(k) => {
                let x = edge + (stop - edge) * k;
                person(b, x, feet, v.person, !right, k * 7.0, false);
                if v.again {
                    heart(b, x, feet - 25.0, [1.0, 0.45, 0.55]);
                }
            }
            Gait::Standing(k) => {
                person(b, stop, feet, v.person, !right, 0.0, v.got.is_none() && k > 0.4);
                if let Some(item) = v.got {
                    let port = left + width / 2.0;
                    if k < 0.6 {
                        can(b, port, ground - 12.0 + 7.0 * k, item, FRESH);
                    }
                    for n in 0..if v.again { 2 } else { 1 } {
                        coin(b, stop + n as f32 * 6.0, feet - 24.0 - 12.0 * k, 2.2);
                    }
                } else if k > 0.3 {
                    bubble(b, stop, feet - 36.0, v.want, false);
                }
            }
            Gait::Leaving(k) => {
                let x = stop + (edge - stop) * k;
                person(b, x, feet, v.person, right, k * 7.0, v.got.is_none());
                match v.got {
                    Some(item) => {
                        can(b, x + if right { 5.0 } else { -5.0 }, feet - 8.0, item, FRESH);
                        if v.happy() {
                            heart(b, x, feet - 25.0 - 3.0 * k, [1.0, 0.45, 0.55]);
                        }
                    }
                    // 帰り道では小さくして、前の客を隠さない。
                    None => {
                        b.disc(x, feet - 28.0, 4.4, [0.16, 0.17, 0.25]);
                        tiny(b, x, feet - 28.0, v.want);
                    }
                }
            }
        }
    }
}
