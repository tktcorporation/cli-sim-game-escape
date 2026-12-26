//! ひろがる街 — 描画 (読み取り専用)。上に街、下に客と、性質どうしの響き合いの表。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::{Color, Style};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::widgets::Paragraph;
use ratzilla::ratatui::Frame;

use super::art::{self, Pose, Veil};
use super::data::*;
use super::logic::{State, Wish, BLOOM};
use super::show::{Hint, Show, View, LIFT, PITCH};
use super::{SKIP, SKIPS, ZOOM};
use crate::dot_field::{DotField, Rgb};
use crate::games::proto::away::spell;
use crate::games::proto::kit::{self, brief, digits, GOLD, WHITE};
use crate::games::proto::ui::{self, GOOD, QUIET, TEXT};
use crate::input::ClickState;
use crate::widgets::Clickable;

/// 一度に見せる相性の景色の数。
const SCENES: f32 = 7.0;
/// 下の帯の高さ (点)。ふだんは客が並び、駒を持つと合う相手を見せる。
const STRIP: i32 = 18;

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 60);
    head(s, v, f, area, cs);
    let field = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(3).max(4));
    let mut d = DotField::for_area(field);
    let (w, all) = (d.width() as f32, d.height() as f32);
    // 横に広くても高さが足りない画面では、大きくしない。
    let scale = if w >= 120.0 && all >= 150.0 { 2.0 } else { 1.0 };
    let map = (all - STRIP as f32 * scale).max(all * 0.5);
    v.view.set(View { w, map, all, scale });
    town(s, v, &mut d);
    strip(s, v, &mut d, map as i32, scale as i32);
    d.present(f, field);
    if let Some(b) = v.banners.first() {
        ui::label(f, field, 1, Line::from(ui::bold(format!(" {} ", b.mark), ui::color(b.tone.map(|c| c * kit::coarse((b.left / 0.3).min(1.0)))))));
    }
    if let Some(h) = s.haul.filter(|_| v.haul_age < 5.0) {
        ui::label(f, field, 3, Line::from(vec![ui::span(format!("{} ", spell(h.secs)), QUIET), ui::bold(format!("+¥{}", brief(h.coins)), ui::GOLD)]));
    }
    if s.opened() > LESSONS.len() {
        ui::skip_bar(f, Rect::new(area.x, area.y + area.height - 1, area.width, 1), cs, SKIP, &SKIPS.map(spell));
    }
    Some(field)
}

fn head(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    if s.wide {
        let text = if v.far { " 寄る " } else { " 引く " };
        let r = Rect::new(area.x + area.width - 6, area.y, 6, 1);
        Clickable::new(Paragraph::new(text).style(Style::default().fg(TEXT).bg(Color::Rgb(40, 44, 54))), ZOOM).render(f, r, cs);
    }
    // 稼ぎの話は、最初の相性が稼いでから。
    if s.found == 0 {
        return;
    }
    let line = vec![ui::bold(format!("¥{}", brief(v.money)), ui::GOLD), ui::span(format!("  +{}/秒", brief(v.rate)), GOOD)];
    ui::text(f, ui::row(area, 1), Line::from(line), Alignment::Center);
}

// ── 街 ─────────────────────────────────────────────────

fn town(s: &State, v: &Show, d: &mut DotField) {
    let mut cam = v.cam;
    (cam.w, cam.h) = (v.view.get().w, v.view.get().map);
    let jolt = v.fx.jolt(v.time);
    (cam.x, cam.y) = (cam.x - jolt.0 / cam.c, cam.y - jolt.1 / cam.c);
    let c = cam.c;
    let rich = s.money >= s.price();
    let sale: Vec<bool> = (0..PLOTS).map(|p| s.for_sale(p)).collect();
    let veil: Vec<Veil> = (0..CELLS)
        .map(|cell| match plot(cell) {
            Some(p) if s.open[p] => Veil::Open,
            Some(p) if sale[p] => Veil::Sale { rich },
            // まだ買えない土地は、あることも見せない。
            _ if !s.wide => Veil::Hidden,
            _ => Veil::Far,
        })
        .collect();
    let sea = |cell: usize| if s.is_open(cell) { s.ground[cell] == Some(Kind::Sea) } else { piece(cell) == Some(Kind::Sea) };
    // 夕暮れと夜を行き来する。灯りが映えるよう、真昼にはしない。
    let dusk = 0.5 + 0.5 * (v.time * 0.05).sin();
    art::ground(d, &cam, &veil, &sea, v.time, dusk);
    for &(at, t, tone) in &v.waves {
        ripple(d, &cam, at, t, tone);
    }
    for cell in (0..CELLS).filter(|&c| v.flash[c] > 0.0 && art::visible(&cam, c)) {
        let (x, y) = cam.cell(cell);
        d.glow(x, y, c * 0.9, WHITE, v.flash[cell] * 0.8);
    }
    let held = v.hold.filter(|h| h.moved);
    // 手本が駒を運んで見せている間、元の駒は抜け殻にする。
    let leaving = v.hint.filter(|h| held.is_none() && carrying(h.1)).and_then(|h| if let Hint::Carry { from, .. } = h.0 { Some(from) } else { None });
    if let Some(from) = held.map(|h| h.from).or(v.pick) {
        spots(s, v, d, &cam, from);
    }
    if let (Some(h), Some(to)) = (held, held.and_then(|h| h.target())) {
        let ok = s.can_drop(h.from, to);
        frame(d, cam.cell(to), c, if ok { GOLD } else { [0.8, 0.3, 0.3] });
    }
    for cell in (0..CELLS).filter(|&cell| art::visible(&cam, cell)) {
        let (x, y) = cam.cell(cell);
        match veil[cell] {
            Veil::Open => {
                let Some(k) = s.ground[cell].filter(|_| held.is_none_or(|h| h.from != cell)) else { continue };
                if s.pips[cell] >= BLOOM {
                    art::halo(d, x, y, c, v.time);
                }
                let up = if v.pick == Some(cell) { c * (0.14 + 0.04 * (v.time * 6.0).sin()) } else { 0.0 };
                art::piece(d, k, x, y, c, v.time, Pose { lean: leaning(v, cell, c), hop: v.hop[cell], ghost: leaving == Some(cell), lift: up });
            }
            Veil::Sale { rich } => {
                if let Some(k) = piece(cell) {
                    art::silhouette(d, k, x, y, c, rich);
                }
            }
            Veil::Far if c > 5.0 && plot(cell).is_some() => {
                if let Some(k) = piece(cell) {
                    art::silhouette(d, k, x, y, c, false);
                }
            }
            _ => {}
        }
    }
    walkers(v, d, &cam);
    // 全部の相性を描くと駒が埋もれる。1つの駒につき景色は1つまでにし、街が混んできたら
    // 代わる代わる見せる。
    let mut links: Vec<_> = s.links.iter().filter(|l| art::visible(&cam, l.a) && held.is_none_or(|h| h.from != l.a && h.from != l.b)).collect();
    links.sort_by_key(|l| (s.count_links(l.law), l.a * 7919 % 101));
    let mut busy = [false; CELLS];
    links.retain(|l| {
        let free = !busy[l.a] && !busy[l.b];
        (busy[l.a], busy[l.b]) = (true, true);
        free
    });
    let share = (SCENES / links.len().max(1) as f32).min(1.0);
    for l in links {
        let salt = (l.a * 31 + l.b) as u32;
        if (v.time * 0.12 + kit::hash(salt)).fract() < share {
            art::scene(d, l.law, cam.cell(l.a), cam.cell(l.b), c, v.time, salt);
        }
    }
    hearts(s, v, d, &cam);
    called(s, v, d, &cam);
    if v.pull <= 0.4 {
        tags(s, v, d, &cam, rich);
    }
    if let Some(h) = held {
        if let Some(k) = s.ground[h.from] {
            kin(s, v, d, &cam, k, h.from);
            let (x, y) = cam.to(h.spot().0, h.spot().1 - LIFT);
            art::piece(d, k, x, y, c * 1.12, v.time, Pose { lift: c * 0.12, ..Pose::default() });
        }
    }
    v.fx.draw(d, |(x, y)| cam.to(x / PITCH, -y / PITCH));
    if let Some((h, age)) = v.hint.filter(|_| held.is_none()) {
        guide(s, v, d, &cam, h, age);
    }
}

/// 駒を持っている間、置けるマスの四隅を光らせる。
fn spots(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam, from: usize) {
    let k = 0.55 + 0.25 * (v.time * 5.0).sin();
    let (h, arm) = ((cam.c * 0.36) as i32, (cam.c * 0.14) as i32);
    for cell in (0..CELLS).filter(|&c| s.can_drop(from, c) && s.ground[c].is_none() && art::visible(cam, c)) {
        let (x, y) = cam.cell(cell);
        for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            for i in 0..=arm {
                d.add(x as i32 + sx * (h - i), y as i32 + sy * h, WHITE, k);
                d.add(x as i32 + sx * h, y as i32 + sy * (h - i), WHITE, k);
            }
        }
    }
}

/// 客に呼ばれた性質の印を、それを持つ駒の頭の上に出す。
fn called(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam) {
    let Some((with, _)) = v.called.filter(|_| cam.c >= 10.0) else { return };
    let u = cam.unit().round().max(1.0) as i32;
    for c in (0..CELLS).filter(|&c| art::visible(cam, c) && s.ground[c].is_some_and(|k| k.traits().contains(&with))) {
        let (x, y) = cam.cell(c);
        let (x, y) = (x as i32 - 4 * u, (y - cam.c * 0.45) as i32 - 4 * u);
        art::plate(d, x, y, 9 * u, 9 * u, [0.06, 0.05, 0.10], 0.85);
        art::mark(d, with, x + u, y + u, with.tone(), u);
    }
}

/// 響き合っている2つの間の印。起きた時に浮かび、駒を選ぶとその駒の分がまた見える。
fn hearts(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam) {
    if cam.c < 10.0 {
        return;
    }
    let u = cam.unit().round().max(1.0) as i32;
    let mut put = |a: usize, b: usize, up: f32| {
        let (p, q) = (cam.cell(a), cam.cell(b));
        let (x, y) = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0 - up * cam.c);
        art::plate(d, x as i32 - 4 * u, y as i32 - 4 * u, 8 * u, 8 * u, [0.06, 0.05, 0.10], 0.7);
        art::heart(d, x as i32 - 2 * u, y as i32 - 2 * u, u);
    };
    for &(a, b, t) in &v.hearts {
        put(a, b, 0.25 * (1.0 - t).max(0.0));
    }
    if let Some(p) = v.pick {
        s.links.iter().filter(|l| l.a == p || l.b == p).for_each(|l| put(l.a, l.b, 0.0));
    }
}

fn leaning(v: &Show, cell: usize, c: f32) -> f32 {
    if let Some((_, t)) = v.shrug.filter(|s| s.0 == cell) {
        return (t * 38.0).sin() * c * 0.30 * (t * 3.0).min(1.0);
    }
    v.lean
        .iter()
        .filter(|l| l.0 == cell || l.1 == cell)
        .map(|&(a, b, t)| {
            let other = if a == cell { b } else { a };
            let dx = (other % SIDE) as f32 - (cell % SIDE) as f32;
            // 真上や真下の相手には、左右に揺れて応える。
            let to = if dx == 0.0 { (t * 16.0).sin() } else { dx.signum() * (0.6 + 0.4 * (t * 16.0).sin()) };
            to * c * 0.24 * (t / 1.1).min(1.0)
        })
        .fold(0.0, |a, b| if b.abs() > a { b } else { a })
}

fn ripple(d: &mut DotField, cam: &art::Cam, at: (f32, f32), t: f32, tone: Rgb) {
    let (x, y) = cam.to(at.0, at.1);
    let r = t * cam.w * 0.9;
    let k = (1.0 - t / 1.4).max(0.0);
    for i in 0..3 {
        kit::ring(d, x, y, (r - i as f32 * 2.0).max(1.0), tone, 0.8 * k / (i + 1) as f32);
    }
}

fn frame(d: &mut DotField, (x, y): (f32, f32), c: f32, tone: Rgb) {
    let h = (c / 2.0) as i32;
    for i in -h..=h {
        for (dx, dy) in [(i, -h), (i, h), (-h, i), (h, i)] {
            d.set(x as i32 + dx, y as i32 + dy, tone);
        }
    }
}

/// つまんでいる間、もう知っている相性で響き合う相手を光らせる。
fn kin(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam, k: Kind, from: usize) {
    for cell in (0..CELLS).filter(|&c| c != from && s.is_open(c) && art::visible(cam, c)) {
        let Some(o) = s.ground[cell] else { continue };
        let knows = k.traits().iter().any(|&a| o.traits().iter().any(|&b| law_of(a, b).is_some_and(|l| s.knows(l))));
        if knows {
            let (x, y) = cam.cell(cell);
            d.glow(x, y, cam.c * 0.7, WHITE, 0.22 + 0.10 * (v.time * 6.0).sin());
        }
    }
}

fn walkers(v: &Show, d: &mut DotField, cam: &art::Cam) {
    for w in &v.walkers {
        let (x, y) = cam.to(w.at.0, w.at.1);
        if cam.c < 10.0 {
            d.add(x as i32, y as i32, kit::rainbow(kit::hash(w.id)), 0.9);
        } else {
            art::person(d, x, y, w.id >> 7, (v.time * 7.0 + x * 0.1).sin() * 0.5, false, cam.unit());
        }
    }
}

/// 土地の値札。お金が貯まるほど金色で満ち、買えるようになると弾む。引いて見ている
/// 時は、方角ごとに1枚へまとめる。
fn tags(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam, rich: bool) {
    let far = v.far;
    let text = brief(s.price());
    let n = if far { v.view.get().scale as i32 } else { cam.unit().round().max(1.0) as i32 };
    let wide = (text.len() as i32 * 4 + 9) * n;
    let tall = 9 * n;
    let full = (s.money / s.price()).clamp(0.0, 1.0) as f32;
    let mut lots: Vec<(usize, Vec<usize>)> = vec![];
    for p in (0..PLOTS).filter(|&p| s.for_sale(p)) {
        let cells: Vec<usize> = (0..CELLS).filter(|&c| plot(c) == Some(p)).collect();
        match lots.iter_mut().find(|l| far && biome(l.1[0]) == biome(cells[0])) {
            Some(l) => l.1.extend(cells),
            None => lots.push((p, cells)),
        }
    }
    let mut signs = vec![];
    for (p, cells) in lots {
        let gift = biome(cells[0]).gift();
        // 端に少しでも覗いている土地の札は、画面の内側へ寄せて見せる。
        let seen = |&(x, y): &(f32, f32)| x > -cam.c * 0.5 && y > -cam.c * 0.5 && x < cam.w + cam.c * 0.5 && y < cam.h + cam.c * 0.5;
        let spots: Vec<(f32, f32)> = cells.into_iter().map(|c| cam.cell(c)).filter(seen).collect();
        if spots.is_empty() {
            continue;
        }
        let mid = spots.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0 / spots.len() as f32, a.1 + b.1 / spots.len() as f32));
        // 重心がよその土地に落ちる形でも、自分の土地の上に札を立てる。
        let far_from = |a: &(f32, f32)| (a.0 - mid.0).hypot(a.1 - mid.1);
        let (x, y) = spots.iter().copied().min_by(|a, b| far_from(a).total_cmp(&far_from(b))).unwrap_or(mid);
        let shy = if v.refuse > 0.0 { (v.refuse * 30.0).sin() * 2.0 * n as f32 } else { 0.0 };
        let x = x.clamp(wide as f32 / 2.0 + 1.0, (cam.w - wide as f32 / 2.0 - 1.0).max(wide as f32 / 2.0 + 1.0)) + shy;
        // 中の影を隠さないよう、足元に置く。
        let bounce = if rich { -(v.time * 5.0).sin().abs() * 2.4 * n as f32 } else { 0.0 };
        let y = (y + if far { 0.0 } else { cam.c * 0.30 }).clamp(tall as f32, (cam.h - tall as f32).max(tall as f32)) + bounce;
        let (left, top) = (x as i32 - wide / 2, y as i32 - 4 * n);
        if rich {
            // 押せる物だと分かるよう、縁と厚みのあるボタンにする。
            art::plate(d, left - n, top - n, wide + 2 * n, tall + 3 * n, [0.42, 0.24, 0.02], 1.0);
            art::plate(d, left, top, wide, tall, [0.86, 0.50, 0.06], 1.0);
            digits(d, x + 3.0 * n as f32, y - 2.0 * n as f32, &text, WHITE, n);
            art::coin(d, left + 2 * n, y as i32 - 2 * n, n);
        } else {
            art::plate(d, left, top, wide, tall, [0.05, 0.05, 0.08], 0.86);
            art::plate(d, left, top, (wide as f32 * full) as i32, tall, [0.46, 0.31, 0.06], 0.9);
            digits(d, x + 3.0 * n as f32, y - 2.0 * n as f32, &text, [0.80, 0.80, 0.84], n);
            art::coin(d, left + 2 * n, y as i32 - 2 * n, n);
        }
        signs.push(((left as f32, top as f32, (left + wide) as f32, (top + tall) as f32), p));
        // 遠くからは影が小さい。その方角でしか手に入らない性質を、街を隠さない側に掲げる。
        if let Some(t) = gift.filter(|_| far) {
            let top = y as i32 + if t == Trait::Star { 7 * n } else { -15 * n };
            art::plate(d, x as i32 - 5 * n, top, 10 * n, 10 * n, [0.05, 0.05, 0.08], 0.86);
            art::mark(d, t, x as i32 - 3 * n, top + n, t.tone(), n);
        }
    }
    *v.signs.borrow_mut() = signs;
}

/// 手本の駒運びを、1秒に何回くり返すか。
const CARRY: f32 = 0.45;

fn carrying(age: f32) -> bool {
    (0.12..0.90).contains(&(age * CARRY).fract())
}

/// 手本。運ぶ時は、手が駒の写しを持って行って置く所まで見せる。
fn guide(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam, h: Hint, age: f32) {
    let u = (cam.unit() * 0.9).max(1.0);
    match h {
        Hint::Carry { from, to } => {
            let Some(k) = s.ground[from] else { return };
            let t = (age * CARRY).fract();
            let go = ((t - 0.18) / 0.42).clamp(0.0, 1.0);
            let go = go * go * (3.0 - 2.0 * go);
            let (a, b) = (cam.cell(from), cam.cell(to));
            let (x, y) = (a.0 + (b.0 - a.0) * go, a.1 + (b.1 - a.1) * go);
            frame(d, b, cam.c * 0.9, GOLD);
            let up = if (0.12..0.70).contains(&t) { cam.c * 0.14 } else { 0.0 };
            if carrying(age) {
                art::piece(d, k, x, y, cam.c, age, Pose { lift: up, ..Pose::default() });
            }
            if t < 0.90 {
                art::hand(d, x, y + cam.c * 0.10 - up, u);
            }
        }
        Hint::Buy { plot: p } => {
            // 札の上で、指が軽く2度押す。
            let t = (age * 0.9).fract();
            let press = (t * std::f32::consts::TAU).sin().max(0.0);
            if let Some((l, _, r, b)) = v.signs.borrow().iter().find(|g| g.1 == p).map(|g| g.0) {
                art::hand(d, (l + r) / 2.0 + 2.0 * u, b - 2.0 * u + (1.0 - press) * 5.0 * u, u);
            }
        }
    }
}

// ── 下の帯 ─────────────────────────────────────────────

fn strip(s: &State, v: &Show, d: &mut DotField, top: i32, n: i32) {
    let held = v.hold.map(|h| h.from).or(v.pick).and_then(|c| s.ground[c]).filter(|_| s.found_count() >= 3);
    match held {
        Some(k) => partners(s, k, d, top, n),
        None => guests(s, v, d, top, n),
    }
}

/// 持っている駒の性質と、合う相手。まだ見つけていない相手は「？」で、あることだけ見せる。
fn partners(s: &State, k: Kind, d: &mut DotField, top: i32, n: i32) {
    let seen = |t: Trait| (0..CELLS).any(|c| s.is_open(c) && s.ground[c].is_some_and(|o| o.traits().contains(&t)));
    let rows: Vec<(Trait, Vec<(Trait, bool)>)> = k.traits().iter().map(|&t| (t, Trait::ALL.into_iter().filter(|&o| seen(o)).filter_map(|o| law_of(t, o).map(|l| (o, s.knows(l)))).collect())).collect();
    let most = rows.iter().map(|r| r.1.len()).max().unwrap_or(0) as i32;
    let wide = (18 + most * 9) * n;
    let left = (d.width() as i32 - wide) / 2;
    let tall = rows.len() as i32 * 9 * n;
    let y = top + (STRIP * n - tall) / 2;
    art::plate(d, left - 2 * n, y - n, wide + 3 * n, tall + n, [0.10, 0.11, 0.17], 1.0);
    for (i, (t, mates)) in rows.into_iter().enumerate() {
        let y = y + i as i32 * 9 * n;
        art::mark(d, t, left, y, t.tone(), n);
        art::heart(d, left + 9 * n, y + n, n);
        for (j, (o, known)) in mates.into_iter().enumerate() {
            let x = left + (17 + j as i32 * 9) * n;
            if known {
                art::mark(d, o, x, y, o.tone(), n);
            } else {
                art::riddle(d, x, y, n);
            }
        }
    }
}

/// 街を見に来た客と、見たがっている物。
fn guests(s: &State, v: &Show, d: &mut DotField, top: i32, n: i32) {
    let slot = d.width() as i32 / 3;
    for (i, g) in s.guests.iter().enumerate() {
        let x = i as i32 * slot + n;
        let hop = (v.time * 3.0 + i as f32 * 1.4).sin().max(0.0);
        art::person(d, (x + 3 * n) as f32, (top + 13 * n) as f32, g.face, hop, false, n as f32);
        let bx = x + 6 * n;
        art::plate(d, bx, top + n, slot - 7 * n, 11 * n, [0.13, 0.14, 0.20], 1.0);
        let (mx, my) = (bx + n, top + 3 * n);
        let Wish::New { with, .. } = g.wish;
        art::mark(d, with, mx, my, with.tone(), n);
        art::heart(d, mx + 9 * n, my + n, n);
        art::riddle(d, mx + 16 * n, my, n);
    }
}

