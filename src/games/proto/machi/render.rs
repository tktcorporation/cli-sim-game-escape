//! ひろがる街 — 描画 (読み取り専用)。上に街、下に客と、性質どうしの響き合いの表。

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::style::{Color, Style};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::widgets::Paragraph;
use ratzilla::ratatui::Frame;

use super::art::{self, Pose, Veil};
use super::data::*;
use super::logic::{State, Wish, BLOOM};
use super::show::{center, Show, View, LIFT, PITCH};
use super::{SKIP, SKIPS, ZOOM};
use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::away::spell;
use crate::games::proto::kit::{self, brief, digits, GOLD, WHITE};
use crate::games::proto::ui::{self, GOOD, QUIET, TEXT};
use crate::input::ClickState;
use crate::widgets::Clickable;

/// 最初の灯りと池の、間のマス。
const HOME: usize = 7 * SIDE + 7;
/// 下の帯の高さ (点)。客の段と、性質の段。
const GUEST_ROW: i32 = 15;
const TRAIT_ROW: i32 = 17;

pub fn render(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 60);
    head(s, v, f, area, cs);
    let field = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(3).max(4));
    let mut d = DotField::for_area(field);
    let (w, all) = (d.width() as f32, d.height() as f32);
    // 横に広くても高さが足りない画面では、大きくしない。
    let scale = if w >= 120.0 && all >= 150.0 { 2.0 } else { 1.0 };
    let map = (all - (GUEST_ROW + TRAIT_ROW) as f32 * scale).max(all * 0.5);
    v.view.set(View { w, map, all, scale });
    town(s, v, &mut d);
    band(s, v, &mut d, map as i32, scale as i32);
    d.present(f, field);
    if let Some(b) = v.banners.first() {
        ui::label(f, field, 1, Line::from(ui::bold(format!(" {} ", b.mark), ui::color(b.tone.map(|c| c * kit::coarse((b.left / 0.3).min(1.0)))))));
    }
    if let Some(h) = s.haul.filter(|_| v.haul_age < 5.0) {
        ui::label(f, field, 3, Line::from(vec![ui::span(format!("{} ", spell(h.secs)), QUIET), ui::bold(format!("+¥{}", brief(h.coins)), ui::GOLD)]));
    }
    ui::skip_bar(f, Rect::new(area.x, area.y + area.height - 1, area.width, 1), cs, SKIP, &SKIPS.map(spell));
    Some(field)
}

fn head(s: &State, v: &Show, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let mut right = vec![];
    if s.people > 0 {
        right.push(ui::span(format!("住人{} ", s.people), QUIET));
    }
    if s.wide {
        let text = if v.far { " 寄る " } else { " 引く " };
        let r = Rect::new(area.x + area.width - 6, area.y, 6, 1);
        Clickable::new(Paragraph::new(text).style(Style::default().fg(TEXT).bg(Color::Rgb(40, 44, 54))), ZOOM).render(f, r, cs);
    }
    let room = area.width.saturating_sub(if s.wide { 7 } else { 0 });
    ui::text(f, Rect::new(area.x, area.y, room, 1), Line::from(right), Alignment::Right);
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
            _ if !s.wide && (plot(cell).is_none_or(|p| p >= TOWN_PLOTS)) => Veil::Hidden,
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
    if let (Some(h), Some(to)) = (held, held.and_then(|h| h.target())) {
        let ok = s.can_drop(h.from, to);
        frame(d, cam.cell(to), c, if ok { GOLD } else { [0.8, 0.3, 0.3] });
    }
    for cell in (0..CELLS).filter(|&cell| art::visible(&cam, cell)) {
        let (x, y) = cam.cell(cell);
        match veil[cell] {
            Veil::Open => {
                let Some(k) = s.ground[cell].filter(|_| held.is_none_or(|h| h.from != cell)) else { continue };
                art::pips(d, x, y, c, s.pips[cell], BLOOM, v.time);
                art::piece(d, k, x, y, c, v.time, Pose { lean: leaning(v, cell, c), hop: v.hop[cell], asleep: s.asleep[cell], lift: 0.0 });
                if s.pips[cell] >= BLOOM && c >= 10.0 {
                    // 客の願いと同じ、満開の花。
                    let u = cam.unit().round().max(1.0) as i32;
                    art::flower(d, x as i32 - 2 * u, (y + c * 0.5) as i32 - 4 * u, u);
                }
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
    // 全部の相性を描くと絵が埋もれる。1つの駒につき景色は1つまで、珍しい物から選ぶ。
    let mut links: Vec<_> = s.links.iter().filter(|l| art::visible(&cam, l.a) && held.is_none_or(|h| h.from != l.a && h.from != l.b)).collect();
    links.sort_by_key(|l| (s.count_links(l.law), l.a * 7919 % 101));
    let mut busy = [false; CELLS];
    for l in links {
        let (a, b, salt) = (cam.cell(l.a), cam.cell(l.b), (l.a * 31 + l.b) as u32);
        if busy[l.a] || busy[l.b] {
            if c >= 10.0 {
                art::knot(d, l.law, a, b, c, v.time, salt);
            }
            continue;
        }
        (busy[l.a], busy[l.b]) = (true, true);
        art::scene(d, l.law, a, b, c, v.time, salt);
    }
    if v.pull <= 0.4 {
        tags(s, v, d, &cam, rich);
    }
    if let Some(h) = held {
        if let Some(k) = s.ground[h.from] {
            kin(s, v, d, &cam, k, h.from);
            let (x, y) = cam.to(h.spot().0, h.spot().1 - LIFT);
            art::piece(d, k, x, y, c * 1.12, v.time, Pose { lift: c * 0.12, ..Pose::default() });
            bubble(d, k, x, y - c * 0.72, cam.unit());
        }
    } else if let Some((cell, _)) = v.gaze.filter(|_| !v.far) {
        if let Some(k) = s.ground[cell] {
            let (x, y) = cam.cell(cell);
            bubble(d, k, x, y - c * 0.66, cam.unit());
        }
    }
    v.fx.draw(d, |(x, y)| cam.to(x / PITCH, -y / PITCH));
    let first = s.ground[HOME - 1] == Some(Kind::Lamp) && s.ground[HOME].is_none();
    if s.found == 0 && first && !v.far && held.is_none() && v.idle > 1.5 {
        first_hint(v, d, &cam);
    }
}

fn leaning(v: &Show, cell: usize, c: f32) -> f32 {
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

/// 駒の頭上に出る、性質の印。
fn bubble(d: &mut DotField, k: Kind, x: f32, y: f32, u: f32) {
    let n = u.round().max(1.0) as i32;
    let wide = k.traits().len() as i32 * 9 * n + 2 * n;
    let (left, top) = ((x as i32 - wide / 2).max(0).min(d.width() as i32 - wide), (y as i32 - 11 * n).max(0));
    art::plate(d, left, top, wide, 11 * n, [0.06, 0.06, 0.10], 0.88);
    for (i, &t) in k.traits().iter().enumerate() {
        art::mark(d, t, left + 2 * n + i as i32 * 9 * n, top + 2 * n, t.tone(), n);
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

/// 土地の値札。引いて見ている時は、方角ごとに1枚へまとめる。
fn tags(s: &State, v: &Show, d: &mut DotField, cam: &art::Cam, rich: bool) {
    let far = v.far;
    let text = brief(s.price());
    let n = if far { v.view.get().scale as i32 } else { cam.unit().round().max(1.0) as i32 };
    let wide = text.len() as i32 * 4 * n + 3 * n;
    let mut lots: Vec<Vec<usize>> = vec![];
    for p in (0..PLOTS).filter(|&p| s.for_sale(p)) {
        let cells: Vec<usize> = (0..CELLS).filter(|&c| plot(c) == Some(p)).collect();
        match lots.iter_mut().find(|l| far && biome(l[0]) == biome(cells[0])) {
            Some(l) => l.extend(cells),
            None => lots.push(cells),
        }
    }
    for cells in lots {
        let gift = biome(cells[0]).gift();
        let cells: Vec<(f32, f32)> = cells.into_iter().map(center).collect();
        let mid = cells.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0 / cells.len() as f32, a.1 + b.1 / cells.len() as f32));
        // 重心がよその土地に落ちる形でも、自分の土地の上に札を立てる。
        let near = cells.iter().copied().min_by(|a, b| (a.0 - mid.0).hypot(a.1 - mid.1).total_cmp(&(b.0 - mid.0).hypot(b.1 - mid.1))).unwrap_or(mid);
        let (x, y) = cam.to(near.0, near.1);
        if x < 0.0 || y < 0.0 || x > cam.w || y > cam.h {
            continue;
        }
        let shy = if v.refuse > 0.0 { (v.refuse * 30.0).sin() * 2.0 * n as f32 } else { 0.0 };
        let x = x.clamp(wide as f32 / 2.0, cam.w - wide as f32 / 2.0) + shy;
        // 中の影を隠さないよう、足元に置く。
        let y = y + if far { 0.0 } else { cam.c * 0.32 } + if rich { (v.time * 5.0).sin() * 1.4 * n as f32 } else { 0.0 };
        art::plate(d, x as i32 - wide / 2, y as i32 - 4 * n, wide, 9 * n, if rich { [0.36, 0.24, 0.04] } else { [0.05, 0.05, 0.08] }, 0.86);
        digits(d, x, y - 2.0 * n as f32, &text, if rich { GOLD } else { [0.62, 0.64, 0.70] }, n);
        // 遠くからは影が小さい。その方角でしか手に入らない性質を、街を隠さない側に掲げる。
        if let Some(t) = gift.filter(|_| far) {
            let top = y as i32 + if t == Trait::Star { 5 * n } else { -14 * n };
            art::plate(d, x as i32 - 5 * n, top, 10 * n, 10 * n, [0.05, 0.05, 0.08], 0.86);
            art::mark(d, t, x as i32 - 3 * n, top + n, t.tone(), n);
        }
    }
}

/// 最初の1手だけ、手が動いて見せる。
fn first_hint(v: &Show, d: &mut DotField, cam: &art::Cam) {
    let t = ((v.idle - 1.5) * 0.55).fract();
    let k = ((t - 0.2) / 0.5).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let (a, b) = (cam.cell(HOME - 1), cam.cell(HOME));
    let (x, y) = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
    if t < 0.92 {
        art::hand(d, x, y + cam.c * 0.1, cam.unit());
    }
}

// ── 下の帯 ─────────────────────────────────────────────

fn band(s: &State, v: &Show, d: &mut DotField, top: i32, n: i32) {
    let (w, h) = (d.width() as i32, d.height() as i32);
    for y in top..h {
        d.row_mut(y as usize).fill([0.045, 0.05, 0.075]);
    }
    guests(s, v, d, top, n);
    let y = top + GUEST_ROW * n;
    // 出会った性質だけを並べる。海や山へ伸ばすと、列が増える。
    let seen: Vec<Trait> = Trait::ALL.into_iter().filter(|&t| (0..CELLS).any(|c| s.is_open(c) && s.ground[c].is_some_and(|k| k.traits().contains(&t)))).collect();
    let step = (w / seen.len().max(1) as i32).min(17 * n);
    let left = (w - step * seen.len() as i32) / 2;
    let held = v.hold.and_then(|h| s.ground[h.from]).or(v.gaze.and_then(|g| s.ground[g.0])).map_or(&[][..], |k| k.traits());
    for (i, &t) in seen.iter().enumerate() {
        let x = left + i as i32 * step + (step - 7 * n) / 2;
        let on = held.contains(&t);
        if on || v.lit[t as usize] > 0.0 {
            art::plate(d, x - n, y, 9 * n, 16 * n, mix([0.12, 0.13, 0.19], t.tone(), v.lit[t as usize] * 0.6), 1.0);
        }
        art::mark(d, t, x, y + n, t.tone().map(|c| c * if held.is_empty() || on { 1.0 } else { 0.45 }), n);
        // 響き合う相手。見つけた分だけ、相手の色で灯る。
        let mates: Vec<(Trait, bool)> = seen.iter().filter_map(|&o| law_of(t, o).map(|l| (o, s.knows(l)))).collect();
        for (k, (o, known)) in mates.into_iter().enumerate() {
            let (px, py) = (x + (k as i32 % 3) * 3 * n - n / 2, y + 10 * n + (k as i32 / 3) * 3 * n);
            (0..4 * n * n).for_each(|i| d.set(px + i % (2 * n), py + i / (2 * n), if known { o.tone() } else { [0.20, 0.21, 0.27] }));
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
        let bx = x + 7 * n;
        art::plate(d, bx, top + n, slot - 9 * n, 11 * n, [0.13, 0.14, 0.20], 1.0);
        let (mx, my) = (bx + 2 * n, top + 3 * n);
        match g.wish {
            Wish::New { with, .. } => {
                art::mark(d, with, mx, my, with.tone(), n);
                art::riddle(d, mx + 9 * n, my, n);
            }
            Wish::Many { law, n: want } => {
                let (a, b) = LAWS[law].pair;
                art::mark(d, a, mx, my, a.tone(), n);
                art::mark(d, b, mx + 8 * n, my, b.tone(), n);
                left(d, mx + 17 * n, my + n, want.saturating_sub(s.count_links(law)), n);
            }
            Wish::Bloom { n: want } => {
                art::flower(d, mx + n, my + n, n);
                left(d, mx + 9 * n, my + n, want.saturating_sub(s.blooms()), n);
            }
        }
    }
}

/// あといくつ要るか。
fn left(d: &mut DotField, x: i32, y: i32, n: u32, scale: i32) {
    let text = format!("+{n}");
    digits(d, (x + 4 * scale) as f32, y as f32, &text, WHITE, scale);
}
