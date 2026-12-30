//! 星獣 — 描画 (読み取り専用)。

use std::f32::consts::{PI, TAU};

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::away::{short, spell};
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, GOOD, QUIET, TEXT};
use crate::input::ClickState;

use super::beast::{Hue, Ink, BEASTS, H, W};
use super::logic::{bench_at, foe_at, slot_at, Battle, Called, Fighter, Phase, State, CALL_COST, CALL_STEPS, EDGES, FLOCK, LAST_NIGHT, SLOTS};
use super::{CALL, COLLECT, FIGHT, SKIPS, TRAIN};

const HEADER: u16 = 3;
const FOOTER: u16 = 5;

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    let area = ui::centered(area, 40);
    header(s, f, area);
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER - FOOTER);
    let mut sky = compose(s, field);
    let view = s.view.get();
    let cell = |x: f32, y: f32| ((x / view.0 * field.width as f32) as u16, (y / view.1 * field.height as f32) as u16);
    if s.harvest.is_some() {
        sky.dim(0.6);
    }
    sky.present(f, field);
    match &s.phase {
        Phase::Calling { got, age } => call_names(got, *age, f, field, view, &cell),
        Phase::Result { won, reward, .. } => verdict(s, *won, *reward, f, field),
        Phase::Home => home_notes(s, f, field),
        Phase::Battle(_) => {}
    }
    let foot = Rect::new(area.x, field.y + field.height, area.width, FOOTER);
    let controls = Rect::new(foot.x, foot.y, foot.width, FOOTER - 1);
    match (&s.phase, &s.harvest) {
        (Phase::Battle(_), _) => {}
        (_, Some((_, stars))) => {
            let lines = vec![Line::from(ui::bold(format!("✦ {}", short(*stars)), GOLD)), Line::from(ui::bold("受け取る", TEXT))];
            ui::button(f, controls, cs, COLLECT, GOLD, lines);
        }
        (Phase::Home, None) => buttons(s, f, controls, cs),
        _ => {}
    }
    ui::skip_bar(f, ui::row(foot, FOOTER - 1), cs, super::SKIP, &SKIPS.map(spell));
    Some(field)
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let purse = vec![ui::bold(format!("✦ {}", short(s.stars)), GOLD), ui::span(format!("  +{:.1}/分 ", s.rate() * 60.0), QUIET)];
    ui::text(f, ui::row(area, 0), Line::from(purse), Alignment::Right);
    let night = vec![ui::bold(format!(" 第{}夜", s.night.min(LAST_NIGHT)), TEXT), ui::span(format!("/{LAST_NIGHT}"), FAINT)];
    ui::text(f, ui::row(area, 1), Line::from(night), Alignment::Left);
    let (aim, moon) = (s.foe_hue().weakness(), s.moon());
    let hints = vec![
        ui::span("効く色 ", QUIET),
        ui::bold(aim.name(), ui::color(aim.color())),
        ui::span("  月 ", QUIET),
        ui::bold(format!("{} ", moon.name()), ui::color(moon.color())),
    ];
    ui::text(f, ui::row(area, 1), Line::from(hints), Alignment::Right);

    // 味方と影の強さを1本の綱引きで見せる。中央の印を越えれば勝ち目がある。
    let (mine, foe) = (s.my_power(), s.foe_power());
    let tone = if mine >= foe { GOOD } else { ALERT };
    let (left, right) = (format!(" {mine} "), format!(" 影 {foe} "));
    let cells = area.width.saturating_sub(left.len() as u16 + right.len() as u16);
    let share = mine as f32 / (mine + foe).max(1) as f32 * cells as f32;
    let mut bar = vec![ui::bold(left, tone)];
    bar.extend((0..cells).map(|i| match i {
        i if i == cells / 2 => ui::bold("┃", TEXT),
        i if (i as f32) < share => ui::span("━", tone),
        _ => ui::span("━", FAINT),
    }));
    bar.push(ui::span(right, QUIET));
    ui::text(f, ui::row(area, 2), Line::from(bar), Alignment::Left);
}

fn buttons(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let price = if s.free_calls > 0 { ui::bold(format!("無料 {}", s.free_calls), GOOD) } else { ui::span(format!("✦{}", CALL_COST * FLOCK as f64), if s.can_call() { GOLD } else { QUIET }) };
    let call = vec![Line::from(ui::bold(format!("呼ぶ×{FLOCK}"), if s.can_call() { TEXT } else { QUIET })), Line::from(price)];
    let call_edge = if s.free_calls > 0 { GOOD } else if s.can_call() { GOLD } else { FAINT };
    if s.collection() == 0 {
        ui::button(f, area, cs, CALL, GOOD, call);
        return;
    }
    let thirds = ui::split(area, 3);
    let can = s.train_cost() <= s.stars;
    let train = vec![
        Line::from(ui::bold(format!("育てる{}", s.level), if can { TEXT } else { QUIET })),
        Line::from(ui::span(format!("✦{}", short(s.train_cost())), if can { GOLD } else { QUIET })),
    ];
    ui::button(f, thirds[0], cs, TRAIN, if can { GOLD } else { FAINT }, train);
    ui::button(f, thirds[1], cs, CALL, call_edge, call);
    let tone = if s.my_power() >= s.foe_power() { GOOD } else { ALERT };
    ui::button(f, thirds[2], cs, FIGHT, tone, vec![Line::from(ui::bold("挑む", TEXT)), Line::from(ui::span(format!("第{}夜", s.night), tone))]);
}

fn home_notes(s: &State, f: &mut Frame, field: Rect) {
    if let Some((secs, _)) = s.harvest {
        ui::label(f, field, field.height / 3, Line::from(ui::span(format!("{}ぶり", spell(secs)), QUIET)));
        ui::label(f, field, field.height / 3 + 1, Line::from(ui::bold("星が積もっている", TEXT)));
        return;
    }
    if s.collection() == 0 {
        ui::label(f, field, field.height / 2, Line::from(ui::bold("星の獣を呼ぶ", TEXT)));
        return;
    }
    if s.cleared {
        ui::label(f, field, 0, Line::from(ui::bold("すべての夜を越えた", GOLD)));
    } else if s.dawn > 0 && s.free_calls > 0 {
        let moon = s.moon();
        let line = vec![ui::bold("新しい日  ", TEXT), ui::bold(format!("{}の月", moon.name()), ui::color(moon.color()))];
        ui::label(f, field, 0, Line::from(line));
    }
    if let Some(i) = s.held.filter(|h| h.moved).map(|h| h.beast).or(s.chosen) {
        let b = &BEASTS[i];
        let line = vec![
            ui::bold(b.name, ui::color(b.hue.color())),
            ui::span(format!(" {}", b.role.name()), TEXT),
            ui::span(format!(" {}", "★".repeat(b.rarity as usize)), GOLD),
            ui::span(if s.ranks[i] > 1 { format!(" 重ね{}", s.ranks[i]) } else { String::new() }, QUIET),
        ];
        ui::label(f, field, (field.height as f32 * 0.815) as u16, Line::from(line));
    }
}

fn verdict(s: &State, won: bool, reward: f64, f: &mut Frame, field: Rect) {
    let y = field.height * 2 / 5;
    if won {
        ui::label(f, field, y, Line::from(ui::bold(format!("第{}夜を越えた", s.night - 1), GOLD)));
        ui::label(f, field, y + 1, Line::from(ui::bold(format!("✦ +{}", short(reward)), GOLD)));
    } else {
        let aim = s.foe_hue().weakness();
        ui::label(f, field, y, Line::from(ui::bold("夜に呑まれた", ALERT)));
        ui::label(f, field, y + 1, Line::from(vec![ui::bold(aim.name(), ui::color(aim.color())), ui::span("がよく効く", QUIET)]));
    }
}

/// 呼び出しで獣が降りる場所。
fn call_at(view: (f32, f32), i: usize) -> (f32, f32) {
    let (x, y) = slot_at(view, i);
    (x, y - view.1 * 0.10)
}

fn call_names(got: &[Called], age: u32, f: &mut Frame, field: Rect, view: (f32, f32), cell: &dyn Fn(f32, f32) -> (u16, u16)) {
    let open = (age / CALL_STEPS) as usize;
    for (i, c) in got.iter().enumerate().take(open) {
        let b = &BEASTS[c.beast];
        let (x, y) = call_at(view, i);
        let (cx, cy) = cell(x, y + 15.5);
        let tone = if c.new { ui::color(b.hue.color()) } else { QUIET };
        let mut line = vec![ui::bold(b.name, tone)];
        line.push(if c.new { ui::bold(" 新", GOLD) } else { ui::span("+1", QUIET) });
        let width = 9.min(field.width);
        let left = (field.x + cx).saturating_sub(width / 2).clamp(field.x, field.x + field.width - width);
        if cy < field.height {
            ui::text(f, Rect::new(left, field.y + cy, width, 1), Line::from(line), Alignment::Center);
        }
    }
}

// ── 点描 ──────────────────────────────────────────────

fn compose(s: &State, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    let view = (field.width() as f32, field.height() as f32);
    s.view.set(view);
    let time = s.clock as f32 / 60.0;
    sky(s, &mut field, view, time);
    match &s.phase {
        Phase::Calling { got, age } => calling(got, *age, &mut field, view, time),
        Phase::Battle(b) => battle(b, &mut field, view, time),
        Phase::Home | Phase::Result { .. } => home(s, &mut field, view, time),
    }
    field
}

fn hash(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

fn sky(s: &State, field: &mut DotField, (w, h): (f32, f32), time: f32) {
    let foe = s.foe_hue().color();
    for y in 0..h as i32 {
        let t = y as f32 / h;
        let base = mix([0.040, 0.040, 0.095], [0.085, 0.095, 0.185], t);
        for x in 0..w as i32 {
            // 影のいる上のほうは、その色の靄がかかる。
            let haze = (1.0 - t * 2.4).max(0.0) * (0.5 + 0.5 * ((x as f32 * 0.07 + time * 0.25).sin() * (y as f32 * 0.09 - time * 0.18).cos()));
            field.set(x, y, [0, 1, 2].map(|i| base[i] + foe[i] * 0.085 * haze));
        }
    }
    for i in 0..(w * h / 210.0) as u32 {
        let (x, y) = (hash(i * 3) * w, hash(i * 3 + 1) * h);
        let twinkle = 0.20 + 0.16 * (time * 1.4 + hash(i * 3 + 2) * TAU).sin();
        field.add(x as i32, y as i32, [0.85, 0.90, 1.0], twinkle);
    }
    let (mx, my, tone) = (w - 11.0, 10.0, s.moon().color());
    field.glow(mx, my, 20.0, tone, 0.40);
    disc(field, mx, my, 5.5, |dx, dy| if (dx + 2.6).hypot(dy + 1.0) < 4.6 { None } else { Some(mix(tone, [1.0; 3], 0.55)) });
}

fn disc(field: &mut DotField, x: f32, y: f32, r: f32, color: impl Fn(f32, f32) -> Option<Rgb>) {
    let reach = r.ceil() as i32;
    for iy in -reach..=reach {
        for ix in -reach..=reach {
            let (dx, dy) = (ix as f32, iy as f32);
            if dx.hypot(dy) <= r {
                if let Some(c) = color(dx, dy) {
                    field.set((x + dx) as i32, (y + dy) as i32, c);
                }
            }
        }
    }
}

fn line(field: &mut DotField, a: (f32, f32), b: (f32, f32), mut color: impl FnMut(f32) -> Option<Rgb>) {
    let n = (b.0 - a.0).hypot(b.1 - a.1).ceil();
    for i in 0..=n as i32 {
        let t = i as f32 / n;
        if let Some(c) = color(t) {
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            field.add(x as i32, y as i32, c, 1.0);
        }
    }
}

/// 獣の描き方。
#[derive(Clone, Copy)]
struct Look {
    /// 元の絵を何倍にするか (1〜3)。
    scale: i32,
    /// 敵側は影として描き、左右を返す。
    shadow: bool,
    /// 明るさ。
    level: f32,
    /// 打たれて白く光る度合い。
    flash: f32,
}

const PLAIN: Look = Look { scale: 2, shadow: false, level: 1.0, flash: 0.0 };

fn beast(field: &mut DotField, (x, y): (f32, f32), kind: usize, look: Look, time: f32) {
    let b = &BEASTS[kind];
    let tone = b.hue.color();
    let (w, h) = (W * look.scale, H * look.scale);
    let halo = if look.shadow { 0.20 } else { 0.12 + 0.07 * b.rarity as f32 };
    field.glow(x, y, w as f32 * 0.72, tone, halo * look.level);
    // 3倍だけは4倍の絵から間引く。
    let (detail, step) = match look.scale {
        1 => (0, 1.0),
        2 => (1, 1.0),
        n => (2, 4.0 / n as f32),
    };
    let ink = |px: i32, py: i32| b.ink(detail, (px as f32 * step) as i32, (py as f32 * step) as i32);
    let (left, top) = ((x - w as f32 / 2.0).round() as i32, (y - h as f32 / 2.0).round() as i32);
    for py in 0..h {
        for px in 0..w {
            let i = ink(px, py);
            if i == Ink::None {
                continue;
            }
            let rim = (py == 0 || ink(px, py - 1) == Ink::None) as u8 as f32;
            let down = py as f32 / h as f32;
            let grain = 0.90 + 0.20 * hash((px * 57 + py * 131 + kind as i32 * 977) as u32);
            let color = if look.shadow {
                match i {
                    Ink::Eye => mix(tone, [1.0; 3], 0.6),
                    Ink::Shine => tone.map(|c| c * 0.55),
                    _ => mix([0.05, 0.04, 0.09], tone, 0.17 + 0.45 * rim).map(|c| c * grain),
                }
            } else {
                match i {
                    Ink::Body => tone.map(|c| c * (1.0 - 0.34 * down) * grain),
                    Ink::Dark => tone.map(|c| c * 0.46 * grain),
                    Ink::Light => mix(tone, [1.0, 0.98, 0.92], 0.62).map(|c| c * (1.0 - 0.2 * down) * grain),
                    Ink::Eye => [0.06, 0.05, 0.09],
                    Ink::Shine => mix([1.0, 0.86, 0.46], [1.0; 3], 0.25 + 0.25 * (time * 3.0 + px as f32 * 0.4).sin()),
                    Ink::None => continue,
                }
                .map(|c| c * (1.0 + 0.35 * rim))
            };
            let color = mix(color, [1.0; 3], look.flash * 0.75).map(|c| c * look.level);
            field.set(left + if look.shadow { w - 1 - px } else { px }, top + py, color);
        }
    }
}

fn bob(time: f32, i: usize) -> f32 {
    ((time * 2.1 + i as f32 * 1.3).sin() * 1.3).round()
}

fn shadows(s: &State, field: &mut DotField, view: (f32, f32), time: f32) {
    let kinds = s.foe_kinds();
    for (i, &kind) in kinds.iter().enumerate() {
        let (x, y) = foe_at(view, i, kinds.len());
        let scale = if s.boss_night() { 3 } else { 2 };
        beast(field, (x, y + bob(time * 0.8, i + 7)), kind, Look { scale, shadow: true, ..PLAIN }, time);
    }
}

fn home(s: &State, field: &mut DotField, view: (f32, f32), time: f32) {
    if s.collection() == 0 {
        // まだ誰もいない。遠くを星が流れ続ける。
        for k in 0..3 {
            let t = (time * 0.32 + k as f32 * 0.37).fract();
            let (x, y) = (view.0 * (1.15 - t * 1.3), view.1 * (0.12 + 0.2 * k as f32 + t * 0.35));
            meteor(field, (x, y), Hue::ALL[k].color(), 1.0 - (t - 0.5).abs());
        }
        return;
    }
    shadows(s, field, view, time);

    let dragged = s.held.filter(|h| h.moved);
    let links = s.links(&s.slots);
    for &(a, b) in EDGES.iter().filter(|e| !links.contains(e)) {
        line(field, slot_at(view, a), slot_at(view, b), |t| ((t * 24.0) as i32 % 3 == 0).then_some([0.16, 0.19, 0.28]));
    }
    for i in 0..SLOTS {
        let at = slot_at(view, i);
        let over = dragged.is_some_and(|h| (h.x - at.0).abs() < 16.5 && (h.y - at.1).abs() < 14.0);
        ring(field, at, 13.0, if over { [1.0, 0.95, 0.7] } else { [0.20, 0.23, 0.36] });
        let Some(kind) = s.slots[i] else { continue };
        if dragged.is_some_and(|h| h.beast == kind) {
            continue;
        }
        beast(field, (at.0, at.1 + bob(time, i)), kind, PLAIN, time);
        if s.chosen == Some(kind) {
            ring(field, at, 15.0, [0.80, 0.82, 0.90]);
        }
    }
    // 結ばれた線は獣の上に描く。座の間は狭く、下に描くと隠れる。
    for &(a, b) in &links {
        bond(field, slot_at(view, a), slot_at(view, b), BEASTS[s.slots[a].unwrap_or(0)].hue.color(), time);
    }
    let bench = s.bench();
    for (i, &kind) in bench.iter().enumerate() {
        if dragged.is_none_or(|h| h.beast != kind) {
            let at = bench_at(view, i, bench.len());
            beast(field, at, kind, Look { scale: 1, level: if s.chosen == Some(kind) { 1.25 } else { 0.85 }, ..PLAIN }, time);
        }
    }
    if let Some(h) = dragged {
        beast(field, (h.x, h.y - 6.0), h.beast, Look { level: 1.15, ..PLAIN }, time);
    }
    if s.dawn > 0 {
        for k in 0..6 {
            let t = (time * 0.8 + hash(k + 40)).fract();
            meteor(field, (view.0 * (hash(k) + 0.4 - t * 0.7), view.1 * (0.05 + hash(k + 9) * 0.3 + t * 0.4)), [0.9, 0.93, 1.0], 1.0 - t);
        }
    }
}

/// 同じ色どうしを結ぶ光の帯。獣の顔を隠さないよう、間の半分だけを渡す。
fn bond(field: &mut DotField, a: (f32, f32), b: (f32, f32), tone: Rgb, time: f32) {
    let point = |t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let (mx, my) = point(0.5);
    field.glow(mx, my, 13.0, tone, 0.75 + 0.2 * (time * 3.0).sin());
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let (x, y) = point(0.28 + 0.44 * t);
        let edge = (t * PI).sin();
        let beat = 0.5 + 0.5 * (t * 9.0 - time * 7.0).sin();
        disc(field, x, y, 0.5 + 1.3 * edge, |_, _| Some(mix(tone, [1.0; 3], 0.25 + 0.6 * beat)));
    }
}

fn ring(field: &mut DotField, (x, y): (f32, f32), r: f32, c: Rgb) {
    for i in 0..48 {
        let a = i as f32 / 48.0 * TAU;
        field.add((x + a.cos() * r * 1.05) as i32, (y + a.sin() * r * 0.92) as i32, c, 1.0);
    }
}

fn meteor(field: &mut DotField, (x, y): (f32, f32), tone: Rgb, level: f32) {
    for j in 0..16 {
        let k = 1.0 - j as f32 / 16.0;
        let c = mix(tone, [1.0; 3], if j < 2 { 0.8 } else { 0.1 });
        field.add((x + j as f32 * 1.1) as i32, (y - j as f32 * 0.8) as i32, c, k * k * level);
    }
    field.glow(x, y, 6.0, tone, 0.8 * level);
}

/// 珍しさの色。3 は虹に光る。
fn rare_color(rarity: u8, time: f32) -> Rgb {
    match rarity {
        1 => [0.72, 0.84, 1.0],
        2 => [1.0, 0.82, 0.38],
        _ => [0.0, 2.1, 4.2].map(|o| 0.65 + 0.35 * (time * 5.0 + o).sin()),
    }
}

fn calling(got: &[Called], age: u32, field: &mut DotField, view: (f32, f32), time: f32) {
    for (i, c) in got.iter().enumerate() {
        let b = &BEASTS[c.beast];
        let (x, y) = call_at(view, i);
        let tone = rare_color(b.rarity, time);
        let since = age as f32 - (i as f32 + 1.0) * CALL_STEPS as f32;
        if since < 0.0 {
            let t = 1.0 + since / (CALL_STEPS as f32 * 1.6);
            if t > 0.0 {
                meteor(field, (x + (1.0 - t) * 70.0, y - (1.0 - t) * 52.0), tone, 1.2);
            }
            continue;
        }
        let burst = (since / 26.0).min(1.0);
        let big = 1.0 + 0.5 * (b.rarity as f32 - 1.0);
        field.glow(x, y, 22.0 * big, tone, 1.5 * (1.0 - burst) + 0.10 * b.rarity as f32);
        let rays = 14 * b.rarity as u32;
        for k in 0..rays {
            let a = k as f32 / rays as f32 * TAU + i as f32;
            let d = (10.0 + 20.0 * hash(k + 31)) * big * (1.0 - (1.0 - burst).powi(3));
            field.add((x + a.cos() * d) as i32, (y + a.sin() * d) as i32, tone, 1.2 * (1.0 - burst));
        }
        if b.rarity >= 2 {
            for k in 0..b.rarity as u32 * 5 {
                let a = time * 0.9 + k as f32 / (b.rarity as f32 * 5.0) * TAU;
                field.add((x + a.cos() * 17.0) as i32, (y + a.sin() * 14.0) as i32, tone, 0.9);
            }
        }
        beast(field, (x, y), c.beast, Look { flash: 1.0 - burst, ..PLAIN }, time);
    }
}

fn stand(b: &Battle, f: &Fighter, view: (f32, f32), time: f32) -> (f32, f32) {
    let foes = b.fighters.iter().filter(|o| o.foe).count();
    let (x, y) = if f.foe { foe_at(view, f.at, foes) } else { slot_at(view, f.at) };
    let step = f.lunge * f.lunge * 7.0;
    (x + f.hurt * (time * 60.0).sin() * 1.4, y + bob(time, f.at) + if f.foe { step } else { -step })
}

fn battle(b: &Battle, field: &mut DotField, view: (f32, f32), time: f32) {
    let foes = b.fighters.iter().filter(|o| o.foe).count();
    for f in b.fighters.iter().filter(|f| f.alive() || f.hurt > 0.0) {
        let at = stand(b, f, view, time);
        let scale = if f.foe && foes == 1 && BEASTS[f.beast].rarity == 3 { 3 } else { 2 };
        beast(field, at, f.beast, Look { scale, shadow: f.foe, level: if f.alive() { 1.0 } else { f.hurt }, flash: f.hurt }, time);
        let (wide, below) = (11 * scale, at.1 as i32 + 6 * scale + 2);
        let full = (f.hp.max(0.0) / f.max * wide as f32).ceil() as i32;
        let tone = if f.foe { [1.0, 0.40, 0.46] } else { [0.48, 0.92, 0.62] };
        for i in 0..wide {
            for dy in 0..2 {
                field.set(at.0 as i32 - wide / 2 + i, below + dy, if i < full { tone } else { [0.14, 0.14, 0.20] });
            }
        }
    }
    for shot in &b.shots {
        let (from, to) = (stand(b, &b.fighters[shot.from], view, time), stand(b, &b.fighters[shot.to], view, time));
        let tone = if shot.heals() { [0.70, 1.0, 0.80] } else { BEASTS[b.fighters[shot.from].beast].hue.color() };
        let arc = (from.0 - to.0).abs() * 0.10 + if shot.heals() { 16.0 } else { 6.0 };
        let at = |t: f32| (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t - arc * (t * PI).sin());
        for j in (0..9).rev() {
            let t = shot.t - j as f32 * 0.035;
            if t > 0.0 {
                let (x, y) = at(t);
                let k = 1.0 - j as f32 / 9.0;
                disc(field, x, y, 0.6 + 1.6 * k, |_, _| Some(mix(tone, [1.0; 3], 0.5 * k * k).map(|c| c * (0.25 + 0.95 * k))));
            }
        }
        let (x, y) = at(shot.t);
        field.glow(x, y, 9.0, tone, 0.6);
    }
}
