//! 自販機 — 描画 (読み取り専用)。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::dot_field::{self, mix, DotField, Rgb};
use crate::games::proto::ui::{self, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::games::proto::away;
use crate::input::ClickState;

use super::art::{self, bubble, can, coin, dweller, heart, omen, person, steam, tiny, Air, Land, Brush, Clip, Look, COIN, FRESH, RED, WHITE};
use super::goods::{GOODS, PEOPLE, SHELF, SITES, TILES};
use super::logic::{
    cabinet, hour, shelf_gap, slot_at, slot_under, tile, tray_at, tray_height, Buy, State, Truck, View, Walker, BAND, BORED_MAX, DOCK, HAUL_STEPS, LIFT, SPIN_SHOW, STAND, STREAK_MAX, WALK,
};
use super::{BUY_GOOD, BUY_HERE, BUY_SITE, BUY_TRUCK, MOVE_ON, SKIP, TO_TOWN};

const HEADER: u16 = 2;
const FOOTER: u16 = 5;
/// 「町」へ戻るボタンの幅。
const BACK: u16 = 6;
/// 自販機と缶の棚が重ならずに入る高さ。横向きの電話では足りない。
const MIN_ROWS: u16 = 17;
const MIN_COLS: u16 = 24;
/// 予報に並べる空の数 (いまの空を含む)。
const OUTLOOK: u32 = 4;

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 40);
    if area.height < HEADER + MIN_ROWS + FOOTER || area.width < MIN_COLS {
        dot_field::hide();
        ui::text(f, ui::row(area, area.height / 2), Line::from(ui::bold("縦に長い画面で", TEXT)), Alignment::Center);
        return None;
    }
    header(s, f, area);
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - FOOTER);
    let mut dots = DotField::for_area(field);
    let view = (dots.width() as f32, dots.height() as f32);
    s.size.set(view);
    match s.view {
        View::Town => town(s, &mut dots, view),
        View::At(site) => corner(s, site, &mut dots, view),
    }
    dots.present(f, field);
    let cell = |x: f32, y: f32| ((x / view.0 * field.width as f32) as u16, (y / view.1 * field.height as f32).round() as u16);
    match s.view {
        View::Town => town_words(s, f, field, view, &cell),
        View::At(site) => corner_words(s, site, f, field, view, &cell),
    }
    let foot = Rect::new(area.x, field.y + field.height, area.width, FOOTER);
    controls(s, f, Rect::new(foot.x, foot.y, foot.width, FOOTER - 1), cs);
    ui::skip_bar(f, ui::row(foot, FOOTER - 1), cs, SKIP, &["8時間".into(), "3日".into(), "町".into()]);
    Some(field)
}

/// 桁の大きい金額は万・億で読ませる。
fn yen(n: u64) -> String {
    if n >= 1_000_000 {
        return away::short(n as f64);
    }
    if n >= 1_000 { format!("{},{:03}", n / 1_000, n % 1_000) } else { n.to_string() }
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let site = if let View::At(p) = s.view { Some(p) } else { None };
    // 左上は「戻る」のぶんを空ける。
    let rate = vec![ui::span("毎分", QUIET), ui::bold(format!("◎{}", yen(s.rate(site))), GOOD)];
    ui::text(f, Rect::new(area.x + 8, area.y, area.width - 8, 1), Line::from(rate), Alignment::Left);
    ui::text(f, ui::row(area, 0), Line::from(ui::bold(format!("◎{} ", yen(s.shown_money())), GOLD)), Alignment::Right);
    if let Some(h) = s.haul {
        let word = vec![ui::span(format!("{}で ", away::spell(h.secs)), QUIET), ui::bold(format!("+◎{} ", yen(h.total())), GOLD)];
        ui::text(f, ui::row(area, 1), Line::from(word), Alignment::Right);
    }
    let chosen = s.held.map(|h| h.item).or(s.chosen);
    match (site, chosen) {
        (Some(p), Some(i)) if s.machines[p].is_some() => {
            let g = &SHELF[i];
            let tone = if s.known[i] { ui::color(mix(g.color(), WHITE, 0.25)) } else { QUIET };
            let mut words = vec![ui::bold(format!(" {}", g.name), tone), ui::span(format!(" ◎{}", yen(s.gain(i))), GOLD)];
            if s.haul.is_none() && s.machines[p].as_ref().is_some_and(|m| m.stale[i] > 2.5) {
                words.push(ui::span(" 見飽き気味", QUIET));
            }
            ui::text(f, ui::row(area, 1), Line::from(words), Alignment::Left);
        }
        (None, _) => ui::text(f, ui::row(area, 1), Line::from(ui::span(format!(" {}", s.place().name), QUIET)), Alignment::Left),
        _ => {}
    }
}

fn controls(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let pay = |f: &mut Frame, cs: &mut ClickState, r: Rect, action: u16, name: String, what: Buy| {
        let on = s.affords(what);
        let price = format!("◎{}", yen(s.price(what).unwrap_or(0)));
        let lines = vec![Line::from(ui::bold(name, if on { TEXT } else { QUIET })), Line::from(ui::bold(price, if on { GOLD } else { FAINT }))];
        ui::button(f, r, cs, action, if on { GOLD } else { FAINT }, lines);
    };
    let View::At(site) = s.view else {
        if s.complete() {
            let words = if s.leaving > 0 { ("町をゆずって出発 ▶▶", GOLD) } else { ("次の町へ ▶", TEXT) };
            let next = super::goods::TOWNS[(s.town as usize + 1) % super::goods::TOWNS.len()].name;
            ui::button(f, area, cs, MOVE_ON, GOLD, vec![Line::from(ui::bold(words.0, words.1)), Line::from(ui::span(next, QUIET))]);
            return;
        }
        for (what, r) in s.next_buys().into_iter().zip(ui::split(area, 3)) {
            match what {
                Some(b @ Buy::Good(_)) => pay(f, cs, r, BUY_GOOD, "新しい缶".into(), b),
                Some(b @ Buy::Site(p)) => pay(f, cs, r, BUY_SITE, SITES[p].name.into(), b),
                Some(b @ Buy::Truck) => pay(f, cs, r, BUY_TRUCK, "軽トラ".into(), b),
                None => {}
            }
        }
        return;
    };
    ui::button(f, Rect::new(area.x, area.y, BACK, area.height), cs, TO_TOWN, TEXT, vec![Line::from(ui::bold("町", TEXT))]);
    let rest = Rect::new(area.x + BACK, area.y, area.width - BACK, area.height);
    match s.offer(site) {
        Some(b @ Buy::Good(g)) => pay(f, cs, rest, BUY_HERE, SHELF[g].name.into(), b),
        Some(b) => pay(f, cs, rest, BUY_HERE, SITES[site].name.into(), b),
        None => {}
    }
}

type ToCell<'a> = &'a dyn Fn(f32, f32) -> (u16, u16);

/// 「いま」「25分後」「2時間後」。
fn when(secs: f64) -> String {
    match secs {
        s if s <= 0.0 => "いま".into(),
        s if s < 5_400.0 => format!("{}分後", (s / 60.0).ceil() as u32),
        s => format!("{}時間後", (s / 3_600.0).round() as u32),
    }
}

fn town_words(s: &State, f: &mut Frame, field: Rect, view: (f32, f32), cell: ToCell) {
    for (i, r) in ui::split(ui::row(field, 0), OUTLOOK as u16).into_iter().enumerate() {
        ui::text(f, r, Line::from(ui::bold(when(s.forecast(i as u32).1), if i == 0 { TEXT } else { QUIET })), Alignment::Center);
    }
    for (i, &site) in s.place().sites.iter().enumerate() {
        let (x, y, w, _) = tile(view, i);
        let (cx, cy) = cell(x, y + 2.0);
        let width = cell(w, 0.0).0;
        let at = Rect::new(field.x + cx + 1, field.y + cy.min(field.height - 1), width.saturating_sub(1), 1);
        let owned = s.machines[site].is_some();
        ui::text(f, at, Line::from(ui::bold(SITES[site].name, if owned { TEXT } else { QUIET })), Alignment::Left);
        if at.y + 2 >= field.y + field.height {
            continue;
        }
        if let Some(price) = s.price(Buy::Site(site)) {
            let tone = if s.money >= price { GOLD } else { FAINT };
            ui::text(f, Rect { y: at.y + 2, ..at }, Line::from(ui::bold(format!("◎{}", yen(price)), tone)), Alignment::Center);
        } else if let Some(h) = s.haul.filter(|h| h.by[site] > 0) {
            ui::text(f, Rect { y: at.y + 1, ..at }, Line::from(ui::bold(format!("+{}", yen(h.by[site])), GOLD)), Alignment::Left);
        }
    }
}

fn corner_words(s: &State, site: usize, f: &mut Frame, field: Rect, view: (f32, f32), cell: ToCell) {
    let name = Rect::new(field.x + 1, field.y, field.width - 2, 1);
    ui::text(f, name, Line::from(ui::bold(SITES[site].name, TEXT)), Alignment::Right);
    let Some(m) = &s.machines[site] else { return };
    ui::text(f, Rect { width: 6, ..name }, Line::from(ui::span("つぎ", QUIET)), Alignment::Left);
    if m.empty() && s.held.is_none() {
        ui::label(f, field, cell(0.0, view.1 - tray_height(view.1) - 6.0).1, Line::from(ui::bold("缶を棚へ", TEXT)));
    }
}

// ── 点描 ──────────────────────────────────────────────

/// いまの時刻と空。
struct Scene {
    t: f32,
    air: Air,
    time: f32,
}

fn scene(s: &State) -> Scene {
    let (now, before, turn) = s.air();
    Scene { t: hour(s.time), air: Air { now, before, turn }, time: s.clock as f32 / 60.0 }
}

/// 客の歩み。
enum Gait {
    Coming(f32),
    Standing(f32),
    Leaving(f32),
}

fn gait(w: &Walker) -> Gait {
    match w.t {
        t if t < WALK => Gait::Coming(t / WALK),
        t if t < WALK + STAND => Gait::Standing((t - WALK) / STAND),
        t => Gait::Leaving(((t - WALK - STAND) / WALK).min(1.0)),
    }
}

/// 軽トラのいる所。停まる所を 0、画面の外の左を -1、右を 1 とする。
fn lorry(t: &Truck) -> Option<f32> {
    let (dock, loaded, gone) = DOCK;
    let ease = |k: f32| 1.0 - (1.0 - k).powi(2);
    match t.t {
        t if t < dock => Some(ease(t / dock) - 1.0),
        t if t < loaded => Some(0.0),
        t if t < gone => Some(((t - loaded) / (gone - loaded)).powi(2)),
        _ => None,
    }
}

fn whole(view: (f32, f32)) -> Clip {
    (0, 0, view.0 as i32, view.1 as i32)
}

fn town(s: &State, dots: &mut DotField, view: (f32, f32)) {
    let sc = scene(s);
    let mut b = Brush { field: dots, clip: (0, 0, view.0 as i32, BAND as i32) };
    b.block(0.0, 0.0, view.0, BAND, [0.055, 0.060, 0.095]);
    for i in 0..OUTLOOK {
        omen(&mut b, view.0 * (i as f32 * 2.0 + 1.0) / (2.0 * OUTLOOK as f32), 15.5, s.forecast(i).0, [1.0, 1.0, 0.72, 0.50][i as usize], sc.time);
    }
    for i in 0..TILES {
        window(s, i, &mut b, view, &sc);
    }
}

/// 町の小窓1つ。
fn window(s: &State, i: usize, b: &mut Brush, view: (f32, f32), sc: &Scene) {
    let (x, y, w, h) = tile(view, i);
    let site = s.place().sites[i];
    b.clip = (x as i32 + 1, y as i32 + 1, (x + w) as i32 - 1, (y + h) as i32 - 1);
    let ground = y + h - 7.0;
    let land = Land::of(s.town);
    art::heaven(b, sc.t, sc.air, sc.time, site as u32 + 20);
    art::street(b, site, land, sc.t, sc.air, sc.time, ground);
    let Some(m) = &s.machines[site] else {
        let (l, top, r, bottom) = b.clip;
        for py in top..bottom {
            (l..r).for_each(|px| b.veil(px, py, [0.03, 0.03, 0.06], 0.66));
        }
        return;
    };
    if s.festival(s.now()) == Some(site) {
        art::lanterns(b, y + 10.0, sc.time);
    }
    // 自販機。6つの小さな灯りが棚で、売り切れると赤くなる。
    let (mx, top) = (x + w * 0.68, ground - 17.0);
    b.glow(mx, ground - 8.0, 20.0, [0.72, 0.84, 1.0], 0.55 * (1.0 - 0.6 * art::daylight(sc.t)));
    b.block(mx - 7.0, top, mx + 7.0, ground + 1.0, land.body());
    b.block(mx - 6.0, top + 1.0, mx + 6.0, top + 12.0, [0.88, 0.93, 1.0]);
    b.block(mx - 4.0, ground - 3.0, mx + 4.0, ground - 1.0, [0.16, 0.07, 0.09]);
    for (k, slot) in m.slots.iter().enumerate() {
        let (cx, cy) = (mx - 4.0 + 4.0 * (k % 3) as f32, top + 3.0 + 5.0 * (k / 3) as f32);
        let c = match slot.item {
            Some(item) if slot.left > 0 => SHELF[item].color(),
            Some(_) => [0.75, 0.16, 0.14],
            None => [0.62, 0.66, 0.74],
        };
        b.block(cx - 1.0, cy - 1.0, cx + 2.0, cy + 3.0, c);
    }
    (0..m.fans()).for_each(|k| b.block(mx - 6.0 + 3.0 * k as f32, top - 3.0, mx - 4.0 + 3.0 * k as f32, top - 1.0, [1.0, 0.45, 0.55]));
    // 買えずに待つ客は、欲しい缶を頭に浮かべて台の脇に立つ。
    for (k, &(who, item)) in m.wishes.iter().enumerate() {
        let (wx, wy) = (x + 6.0 + 8.0 * k as f32, ground - 13.0 + (sc.time * 2.0 + k as f32).sin());
        dweller(b, wx, ground + 1.0, who, 0.0);
        b.disc(wx, wy, 4.2, [0.16, 0.17, 0.25]);
        tiny(b, wx, wy, item);
    }
    for w in &m.walkers {
        let lane = (w.lane % 3) as f32;
        let (edge, stop) = if w.right { (x + w_edge(view), mx + 10.0) } else { (x - 3.0, mx - 11.0 - lane * 3.0) };
        let feet = ground + 2.5 + lane * 1.5;
        match gait(w) {
            Gait::Coming(k) => dweller(b, edge + (stop - edge) * k, feet, w.guest.person, k * 8.0),
            Gait::Standing(k) => {
                dweller(b, stop, feet, w.guest.person, 0.0);
                if w.got.is_some() {
                    coin(b, stop, feet - 11.0 - 5.0 * k, 1.2);
                }
            }
            Gait::Leaving(k) => {
                let at = stop + (edge - stop) * k;
                dweller(b, at, feet, w.guest.person, k * 8.0);
                match w.got {
                    Some(item) => b.block(at + 2.0, feet - 5.0, at + 4.0, feet - 2.0, SHELF[item].color()),
                    None => tiny(b, at, feet - 13.0, w.guest.want),
                }
            }
        }
    }
    for t in s.trucks.iter().filter(|t| t.site == site) {
        if let Some(k) = lorry(t) {
            let stop = mx - 14.0;
            art::truck(b, if k < 0.0 { stop + (stop - x + 8.0) * k } else { stop + (w + 8.0) * k }, ground + 6.0, 1.0, sc.t > 0.6);
        }
    }
    if let Some(h) = s.haul.filter(|h| h.by[site] > 0) {
        fountain(b, (mx, top), h.age, 26.0, 1.2, site as u32);
    }
    art::weather(b, sc.air, sc.time, site as u32 + 40);
}

fn w_edge(view: (f32, f32)) -> f32 {
    view.0 / 2.0 + 3.0
}

/// 留守に貯まった金が台から湧き、上の財布へ飛んでいく。
fn fountain(b: &mut Brush, (x, y): (f32, f32), age: u32, rise: f32, size: f32, salt: u32) {
    if age >= HAUL_STEPS {
        return;
    }
    for k in 0..14 {
        let t = (age as f32 - k as f32 * 6.0) / 42.0;
        if (0.0..1.0).contains(&t) {
            let side = art::hash(salt * 31 + k) * 2.0 - 1.0;
            coin(b, x + side * rise * 0.7 * t, y + 4.0 - rise * (2.0 * t - t * t) * (0.7 + 0.5 * art::hash(salt * 17 + k)), size);
        }
    }
}

/// 客層の比を並べた帯の、`at` (0..1) の所にいる人。
fn passer(site: usize, at: f32) -> usize {
    let mix = &SITES[site].mix;
    let mut share = at * mix.iter().sum::<f32>();
    (0..PEOPLE)
        .find(|&k| {
            share -= mix[k];
            share < 0.0
        })
        .unwrap_or(0)
}

fn corner(s: &State, site: usize, dots: &mut DotField, view: (f32, f32)) {
    let sc = scene(s);
    let time = sc.time;
    let frame = cabinet(view);
    let (left, top, _, tall) = frame;
    let ground = top + tall;
    let floor = view.1 - tray_height(view.1);
    let owned = s.machines[site].as_ref();
    let mut b = Brush { field: dots, clip: (0, 0, view.0 as i32, if owned.is_none() { view.1 as i32 } else { floor as i32 }) };
    art::heaven(&mut b, sc.t, sc.air, time, site as u32 + 20);
    art::street(&mut b, site, Land::of(s.town), sc.t, sc.air, time, ground);
    if s.festival(s.now()) == Some(site) {
        art::lanterns(&mut b, 9.0, time);
    }
    machine(s, site, &mut b, view, art::daylight(sc.t), time);
    let Some(m) = owned else {
        for py in 0..view.1 as i32 {
            (0..view.0 as i32).for_each(|px| b.veil(px, py, [0.03, 0.03, 0.06], 0.55));
        }
        // どんな客が来る場所かを、台を置く前に見せる。
        for i in 0..5 {
            person(&mut b, view.0 * (0.14 + 0.18 * i as f32), ground + 26.0 + (i % 2) as f32 * 5.0, passer(site, (i as f32 + 0.5) / 5.0), i % 2 == 0, 0.0, false);
        }
        return;
    };
    for y in 0..25 {
        (0..25).for_each(|x| b.veil(x, y, [0.03, 0.04, 0.09], 0.72));
    }
    omen(&mut b, 12.0, 15.0, s.forecast(1).0, 1.0, time);
    waiting(&m.wishes, &mut b, left, ground, time);
    crowd(&m.walkers, &mut b, frame);
    for t in s.trucks.iter().filter(|t| t.site == site) {
        let Some(k) = lorry(t) else { continue };
        let stop = left - 16.0;
        let x = if k < 0.0 { stop + (stop + 26.0) * k } else { stop + (view.0 - stop + 26.0) * k };
        art::truck(&mut b, x, ground + 11.0, 3.0, sc.t > 0.6);
        // 積み荷が棚へ跳ねて入る。
        let load = (t.t - DOCK.0) / (DOCK.1 - DOCK.0);
        if (0.0..1.0).contains(&load) {
            for (i, item) in m.slots.iter().enumerate().filter_map(|(i, x)| x.item.map(|item| (i, item))) {
                let k = load * 2.2 - i as f32 * 0.2;
                if (0.0..1.0).contains(&k) {
                    let to = slot_at(view, i);
                    let from = (stop, ground - 8.0);
                    can(&mut b, from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k - 14.0 * (k * std::f32::consts::PI).sin(), item, FRESH);
                }
            }
        }
    }
    if let Some(h) = s.haul.filter(|h| h.by[site] > 0) {
        fountain(&mut b, (left + 30.0, top + 6.0), h.age, 40.0, 2.2, 5);
    }
    art::weather(&mut b, sc.air, time, 3);
    b.clip = whole(view);
    tray(s, site, &mut b, view, time);
    hint(s, site, &mut b, view, time);
    spin(s, &mut b, view, time);
    if let Some(h) = s.held.filter(|h| h.moved) {
        b.glow(h.x, h.y - LIFT, 13.0, SHELF[h.item].color(), 0.35);
        can(&mut b, h.x, h.y - LIFT, h.item, FRESH);
    }
}

fn machine(s: &State, place: usize, b: &mut Brush, view: (f32, f32), day: f32, time: f32) {
    let (x, y, w, h) = cabinet(view);
    b.glow(x + w / 2.0, y + h * 0.45, w * 0.95, [0.72, 0.84, 1.0], 0.40 * (1.0 - 0.6 * day));
    let land = Land::of(s.town);
    let body = land.body();
    for py in 0..h as i32 {
        for px in 0..w as i32 {
            let round = if px == 0 || px == w as i32 - 1 { 0.62 } else if py == 0 { 1.2 } else { 1.0 - 0.18 * py as f32 / h };
            b.dot(x as i32 + px, y as i32 + py, body.map(|c: f32| (c * round).min(1.0)));
        }
    }
    if land == Land::North {
        // 屋根に積もった雪。
        for px in 0..w as i32 {
            let deep = 1.6 + 0.9 * (px as f32 * 0.31).sin() + 0.5 * (px as f32 * 0.9).sin();
            b.block(x + px as f32, y - deep, x + px as f32 + 1.0, y + 1.0, WHITE.map(|v| v * (0.62 + 0.36 * day)));
        }
    }
    let gap = shelf_gap((x, y, w, h));
    let glass = y + 7.0 + gap * 2.0;
    b.block(x + 3.0, y + 2.0, x + w - 3.0, y + 5.0, [1.0, 0.95, 0.86]);
    b.block(x + 3.0, y + 7.0, x + w - 3.0, glass + 1.0, [0.70, 0.77, 0.86]);
    b.block(x + 4.0, y + 8.0, x + w - 4.0, glass, [0.90, 0.95, 1.0]);
    b.block(x + 12.0, y + h - 9.0, x + w - 12.0, y + h - 2.0, [0.15, 0.07, 0.09]);
    b.block(x, y + h, x + w, y + h + 2.0, [0.20, 0.09, 0.11]);
    let slots = s.machines[place].as_ref().map(|m| m.slots).unwrap_or_default();
    let stale = s.machines[place].as_ref().map(|m| m.stale);
    let depth = s.machines[place].as_ref().map_or(1, |m| m.depth());
    let target = s.held.filter(|h| h.moved).and_then(|h| slot_under(view, h.x, h.y - LIFT));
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
        let faded = stale.map_or(0.0, |v| v[item] / BORED_MAX);
        can(b, cx, cy - 2.0 - drop, item, Look { faded, ..FRESH });
        if SHELF[item].hot {
            steam(b, cx, cy - 7.0, time + i as f32 * 0.4, -0.35);
        }
    }
}

/// 「当たり」の灯り。的の棚は金の枠で光り、灯りが棚から棚へ跳ぶ。
fn spin(s: &State, b: &mut Brush, view: (f32, f32), time: f32) {
    let Some(p) = &s.spin else { return };
    let frame = cabinet(view);
    let half = shelf_gap(frame) / 2.0;
    let ring = |b: &mut Brush, i: usize, c: Rgb, thick: f32| {
        let (cx, cy) = slot_at(view, i);
        let (l, t, r, u) = (cx - 9.0, cy - half, cx + 10.0, cy + half + 1.0);
        for (x0, y0, x1, y1) in [(l, t, r, t + thick), (l, u - thick, r, u), (l, t, l + thick, u), (r - thick, t, r, u)] {
            b.block(x0, y0, x1, y1, c);
        }
    };
    let (gx, gy) = slot_at(view, p.goal);
    match p.shown {
        None => {
            // 台の頭の灯りも、一緒に色を変える。
            let (x, y, w, _) = frame;
            for k in 0..9 {
                let on = (k + (time * 9.0) as i32) % 3 == 0;
                b.block(x + 4.0 + k as f32 * (w - 8.0) / 9.0, y + 2.0, x + 9.0 + k as f32 * (w - 8.0) / 9.0, y + 5.0, if on { COIN } else { [0.98, 0.45, 0.35] });
            }
            b.glow(gx, gy, 15.0, COIN, 0.30 + 0.12 * (time * 8.0).sin());
            ring(b, p.goal, [1.0, 0.72, 0.20], 1.0);
            let (lx, ly) = slot_at(view, p.lit());
            b.glow(lx, ly, 14.0, if p.lit() == p.goal { COIN } else { [0.35, 0.65, 1.0] }, 0.55);
            ring(b, p.lit(), if p.lit() == p.goal { [1.0, 0.86, 0.30] } else { [0.22, 0.50, 1.0] }, 2.0);
            if !s.lucky {
                // 灯りが的に来た時に、指が台を押す。
                let press = if p.lit() == p.goal { 0.0 } else { 5.0 };
                let ink: Rgb = [1.0, 0.86, 0.72];
                b.block(gx + 2.0, gy + 5.0 + press, gx + 5.0, gy + 15.0 + press, ink);
                b.block(gx + 1.0, gy + 11.0 + press, gx + 10.0, gy + 19.0 + press, ink.map(|c| c * 0.92));
            }
        }
        Some((t, true)) => {
            let k = t / SPIN_SHOW;
            b.glow(gx, gy, 16.0 + 26.0 * k, COIN, 0.8 * (1.0 - k));
            ring(b, p.goal, if (t * 10.0) as i32 % 2 == 0 { WHITE } else { COIN }, 2.0);
            for n in 0..(8 + 4 * s.streak) {
                let a = n as f32 * 2.4;
                let (out, fall) = ((14.0 + 22.0 * art::hash(n + 40)) * (1.0 - (1.0 - k).powi(2)), 16.0 * k * k);
                let (px, py) = (gx + a.cos() * out, gy + a.sin() * out + fall);
                let hue = [COIN, [1.0, 0.45, 0.55], [0.45, 0.80, 1.0], WHITE][n as usize % 4];
                b.block(px, py, px + 2.0, py + 2.0, hue.map(|c| c * (1.0 - 0.6 * k)));
            }
        }
        Some((t, false)) => {
            let c = [0.46, 0.50, 0.58];
            if t < SPIN_SHOW * 0.6 {
                ring(b, p.lit(), c, 2.0);
            }
        }
    }
    // 続けて当てた数だけ、台の上に星が並ぶ。
    let (x, y, ..) = frame;
    for k in 0..s.streak.min(STREAK_MAX) {
        b.disc(x + 7.0 + 6.0 * k as f32, y - 5.0, 1.9, COIN);
        b.glow(x + 7.0 + 6.0 * k as f32, y - 5.0, 5.0, COIN, 0.5);
    }
}

/// 買えずに待っている客。欲しい物を思い浮かべて、台の脇に立つ。
fn waiting(wishes: &[(usize, usize)], b: &mut Brush, left: f32, ground: f32, time: f32) {
    let room = ((left + 8.0) / 17.0) as usize;
    for (i, &(who, item)) in wishes.iter().take(room).enumerate() {
        let x = left - 9.0 - 17.0 * i as f32;
        let sway = (time * 2.2 + i as f32 * 1.7).sin();
        person(b, x, ground + 1.0, who, true, 0.0, true);
        bubble(b, x, ground - 35.0 + sway, item);
    }
}

fn tray(s: &State, place: usize, b: &mut Brush, view: (f32, f32), time: f32) {
    let floor = view.1 - tray_height(view.1);
    b.block(0.0, floor, view.0, view.1, [0.075, 0.078, 0.115]);
    b.block(0.0, floor, view.0, floor + 1.0, [0.22, 0.23, 0.32]);
    let stale = s.machines[place].as_ref().map_or([0.0; GOODS], |m| m.stale);
    for (i, &item) in s.place().goods.iter().enumerate() {
        let ((x, y), bored) = (tray_at(view, i), stale[item]);
        if s.chosen == Some(item) {
            b.block(x - 7.0, y - 11.0, x + 8.0, y + 10.0, [0.24, 0.22, 0.16]);
            b.block(x - 7.0, y + 9.0, x + 8.0, y + 10.0, COIN);
        }
        if !s.known[item] {
            let near = s.affords(Buy::Good(item));
            can(b, x, y, item, Look { shadow: true, level: if near { 2.2 } else { 1.0 }, faded: 0.0 });
            if near {
                b.glow(x, y, 9.0, COIN, 0.30 + 0.15 * (time * 3.0).sin());
            }
            continue;
        }
        can(b, x, y, item, Look { faded: bored / BORED_MAX, ..FRESH });
        if SHELF[item].hot {
            steam(b, x, y - 5.0, time + item as f32 * 0.3, 0.5);
        }
    }
}

/// 最初の1本だけ、指の動きで置き方を見せる。
fn hint(s: &State, place: usize, b: &mut Brush, view: (f32, f32), time: f32) {
    let empty = s.machines[place].as_ref().is_some_and(|m| m.slots.iter().all(|x| x.item.is_none()));
    if !empty || s.town > 0 || s.held.is_some() || s.chosen.is_some() {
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

/// 道を行く客。買えた人は缶を持って、買えなかった人は欲しい物を浮かべて帰る。
fn crowd(walkers: &[Walker], b: &mut Brush, (left, top, width, tall): (f32, f32, f32, f32)) {
    let (ground, port) = (top + tall, left + width / 2.0);
    for w in walkers {
        // 棚を隠さない高さの中で3列に散らし、重なっても1人ずつ見えるようにする。
        let lane = (w.lane % 3) as f32;
        let feet = ground + 4.0 + lane * 3.0;
        let stop = if w.right { port + 15.0 + lane * 4.0 } else { port - 15.0 - lane * 5.0 };
        let edge = if w.right { b.clip.2 as f32 + 8.0 } else { -8.0 };
        let (who, love) = (w.guest.person, [1.0, 0.45, 0.55]);
        match gait(w) {
            Gait::Coming(k) => {
                let x = edge + (stop - edge) * k;
                person(b, x, feet, who, !w.right, k * 7.0, false);
                if w.again {
                    heart(b, x, feet - 25.0, love);
                }
            }
            Gait::Standing(k) => {
                person(b, stop, feet, who, !w.right, 0.0, w.got.is_none() && k > 0.3);
                if let Some(item) = w.got {
                    if k < 0.7 {
                        can(b, port, ground - 13.0 + 8.0 * k, item, FRESH);
                    }
                    for n in 0..if w.again { 6 } else { 1 } {
                        coin(b, stop + (n % 3) as f32 * 6.0, feet - 24.0 - 12.0 * k - 6.0 * (n / 3) as f32, 2.2);
                    }
                } else if k > 0.3 {
                    thought(b, stop, feet, w.guest.want);
                }
            }
            Gait::Leaving(k) => {
                let x = stop + (edge - stop) * k;
                person(b, x, feet, who, w.right, k * 7.0, w.got.is_none());
                match w.got {
                    Some(item) => {
                        can(b, x + if w.right { 5.0 } else { -5.0 }, feet - 8.0, item, FRESH);
                        if w.again || item == w.guest.want {
                            heart(b, x, feet - 25.0 - 3.0 * k, love);
                        }
                    }
                    None => thought(b, x, feet, w.guest.want),
                }
            }
        }
    }
}

fn thought(b: &mut Brush, x: f32, feet: f32, item: usize) {
    b.disc(x, feet - 28.0, 5.4, RED);
    b.disc(x, feet - 28.0, 4.4, [0.16, 0.17, 0.25]);
    tiny(b, x, feet - 28.0, item);
}
