//! 花火 — 描画 (読み取り専用)。火の粉は花の齢から毎回計算し、粒の状態は持たない。

use std::f32::consts::TAU;

use ratzilla::ratatui::layout::{Alignment, Rect};
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::widgets::Clear;
use ratzilla::ratatui::Frame;

use crate::dot_field::{mix, DotField, Rgb};
use crate::games::proto::ui::{self, ALERT, FAINT, GOLD, QUIET, TEXT};
use crate::input::ClickState;

use super::logic::{
    hachi_angles, senrin_children, Bloom, Flame, Kind, Offer, Phase, State, View, BLOOM_STEPS, HACHI_REACH, SENRIN_CHILD, SENRIN_DELAY, LAST_NIGHT,
    SKY_H, SKY_W, YANAGI_FALL,
};
use super::{CHOOSE, RESTART};

const HEADER: u16 = 3;

fn hue(kind: Kind) -> Rgb {
    match kind {
        Kind::Kiku => [1.0, 0.55, 0.25],
        Kind::Botan => [1.0, 0.32, 0.50],
        Kind::Yanagi => [1.0, 0.80, 0.38],
        Kind::Senrin => [0.42, 0.82, 1.0],
        Kind::Hachi => [0.62, 1.0, 0.52],
    }
}

/// 場所ごとに決まった 0〜1 のむら。
fn noise(a: u32, b: u32) -> f32 {
    let mut n = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((n ^ (n >> 13)) & 0xffff) as f32 / 65535.0
}

pub fn render(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
    header(s, f, ui::centered(area, 48));
    let field = Rect::new(area.x, area.y + HEADER, area.width, area.height - HEADER);
    let mut sky = compose(s, field);
    let body = ui::centered(field, 48);
    match &s.phase {
        Phase::Aim if s.first_touch => {
            sky.present(f, field);
            let y = field.height - 2;
            ui::text(f, ui::row(field, y), Line::from(ui::bold("玉を1つ選んで、離すと火がつく", TEXT)), Alignment::Center);
        }
        Phase::Result { won, left } if *left < 70 => {
            sky.present(f, field);
            let line = if *won { ui::bold(format!("{}連鎖", s.chain), GOLD) } else { ui::bold(format!("あと {}", s.goal - s.chain), ALERT) };
            ui::text(f, ui::row(field, field.height * 2 / 5), Line::from(line), Alignment::Center);
        }
        Phase::Draft(offers) => {
            sky.dim(0.45);
            sky.present(f, field);
            draft(offers, s, f, body, cs);
        }
        Phase::Over(age) => {
            sky.dim(0.45);
            sky.present(f, field);
            over(s, f, body, cs, *age);
        }
        _ => sky.present(f, field),
    }
    // ボタンを出している間は面を手放す。指を面が受け取るとボタンに届かない。
    (!matches!(s.phase, Phase::Draft(_) | Phase::Over(_))).then_some(field)
}

fn header(s: &State, f: &mut Frame, area: Rect) {
    let best = if s.best == 0 { ui::span("", QUIET) } else if s.record { ui::bold(format!("最高 第{}夜 ", s.best), GOLD) } else { ui::span(format!("最高 第{}夜 ", s.best), QUIET) };
    ui::text(f, ui::row(area, 0), Line::from(best), Alignment::Right);
    let mut left = vec![ui::bold(format!(" 第{}夜", s.night), TEXT), ui::span(format!("/{LAST_NIGHT}  "), FAINT)];
    for i in 0..3 {
        left.push(ui::span(if i < s.lives { "♥" } else { "·" }, if i < s.lives { ALERT } else { FAINT }));
    }
    ui::text(f, ui::row(area, 1), Line::from(left), Alignment::Left);
    let done = s.chain >= s.goal;
    let mut count = vec![
        ui::bold(format!("{}", s.chain), if done { GOLD } else { TEXT }),
        ui::span(format!(" / {} ", s.goal), if done { GOLD } else { QUIET }),
    ];
    if s.sparks_max > 1 {
        count.insert(0, ui::span(format!("火 {}   ", "•".repeat(s.sparks as usize)), GOLD));
    }
    ui::text(f, ui::row(area, 1), Line::from(count), Alignment::Right);
    let mut kinds = vec![ui::span(" ", QUIET)];
    for kind in Kind::ALL.into_iter().filter(|&k| s.counts[k as usize] > 0) {
        kinds.push(ui::span(kind.name(), ui::color(hue(kind))));
        kinds.push(ui::span(format!("{} ", s.counts[kind as usize]), QUIET));
    }
    ui::text(f, ui::row(area, 2), Line::from(kinds), Alignment::Left);
}

fn draft(offers: &[Offer; 3], s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState) {
    let top = area.y + (area.height.saturating_sub(17)) / 2;
    ui::text(f, Rect::new(area.x, top, area.width, 1), Line::from(ui::bold("次の夜に仕込む", TEXT)), Alignment::Center);
    for (i, &offer) in offers.iter().enumerate() {
        let r = Rect::new(area.x + 2, top + 2 + i as u16 * 5, area.width - 4, 4);
        if r.y + r.height > area.y + area.height {
            break;
        }
        let (tone, title, sub) = match offer {
            Offer::Add(k) => (hue(k), format!("{} +3", k.name()), k.trait_text().to_string()),
            Offer::Grow(k) => (hue(k), format!("{} 大玉に", k.name()), format!("広がり +16%  {}玉", s.counts[k as usize])),
            Offer::Spark => ([1.0, 0.9, 0.7], "火 +1".to_string(), "一夜に もう1つつけられる".to_string()),
        };
        let tone = ui::color(tone);
        f.render_widget(Clear, r);
        ui::button(f, r, cs, CHOOSE + i as u16, tone, vec![Line::from(ui::bold(title, tone)), Line::from(ui::span(sub, QUIET))]);
    }
}

fn over(s: &State, f: &mut Frame, area: Rect, cs: &mut ClickState, age: u32) {
    let y = area.height / 3;
    let title = if s.finished() { ui::bold("満開", GOLD) } else if s.record { ui::bold("自己ベスト", GOLD) } else { ui::bold("空が静まった", ALERT) };
    ui::text(f, ui::row(area, y), Line::from(title), Alignment::Center);
    ui::text(f, ui::row(area, y + 1), Line::from(ui::bold(format!("第{}夜", s.night), TEXT)), Alignment::Center);
    if age > 40 && y + 7 < area.height {
        let r = ui::centered(Rect::new(area.x, area.y + y + 4, area.width, 3), 20);
        ui::button(f, r, cs, RESTART, GOLD, vec![Line::from(ui::bold("もう一度", GOLD))]);
    }
}

/// 花の光を面に落とす筆。空の座標を点へ直す。
struct Brush<'a> {
    field: &'a mut DotField,
    view: View,
    floor: i32,
}

impl Brush<'_> {
    fn spark(&mut self, x: f32, y: f32, color: Rgb, strength: f32) {
        let (px, py) = ((x * self.view.scale + self.view.left) as i32, (y * self.view.scale + self.view.top) as i32);
        if py < self.floor && strength > 0.02 {
            self.field.add(px, py, color, strength);
        }
    }

    /// 1筋の火。`at` は齢から位置を返す。過去の位置をたどって尾を引く。
    fn streak(&mut self, age: f32, tail: u32, gap: f32, color: Rgb, strength: f32, at: impl Fn(f32) -> (f32, f32)) {
        for j in (0..tail).rev() {
            let t = age - j as f32 * gap;
            if t < 0.0 {
                continue;
            }
            let (x, y) = at(t);
            let fade = 1.0 - j as f32 / tail as f32;
            let c = if j == 0 { mix(color, [1.0; 3], 0.45) } else { color };
            self.spark(x, y, c, strength * fade * fade);
        }
    }
}

/// 中心から伸びた1本の火。止まった後も筋が残り、齢とともに短くなる。
struct Ray {
    center: (f32, f32),
    angle: f32,
    far: f32,
    drop: f32,
}

impl Brush<'_> {
    fn ray(&mut self, ray: Ray, color: Rgb, strength: f32, length: f32) {
        const STEPS: u32 = 10;
        let (sin, cos) = ray.angle.sin_cos();
        for j in 0..STEPS {
            let back = j as f32 / STEPS as f32;
            let d = ray.far * (1.0 - length * back);
            let c = if j == 0 { mix(color, [1.0; 3], 0.45) } else { color };
            self.spark(ray.center.0 + cos * d, ray.center.1 + sin * d + ray.drop * (1.0 - back), c, strength * (1.0 - back).powi(2));
        }
    }
}

fn compose(s: &State, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    let (fw, fh) = (field.width() as f32, field.height() as f32);
    let water = (fh * 0.86) as i32;
    let scale = (fw / SKY_W).min(water as f32 / SKY_H);
    let view = View { left: (fw - SKY_W * scale) / 2.0, top: (water as f32 - SKY_H * scale) / 2.0, scale, w: fw, h: fh };
    s.view.set(view);
    let time = s.clock as f32 / 60.0;

    // 咲いたばかりの花が空全体をほのかに染める。
    let mut wash = [0.0; 3];
    for b in &s.blooms {
        let k = (1.0 - b.age as f32 / 34.0).max(0.0) * 0.020;
        for (w, c) in wash.iter_mut().zip(hue(b.kind)) {
            *w = (*w + c * k).min(0.12);
        }
    }
    for y in 0..water {
        let t = y as f32 / water as f32;
        let base = mix([0.030, 0.042, 0.105], [0.125, 0.092, 0.185], t);
        let c = [base[0] + wash[0], base[1] + wash[1], base[2] + wash[2]];
        for x in 0..field.width() as i32 {
            field.set(x, y, c);
        }
    }
    let stars = (fw * water as f32 / 330.0) as u32;
    for i in 0..stars {
        let (x, y) = (noise(i, 1) * fw, noise(i, 2) * water as f32 * 0.8);
        field.add(x as i32, y as i32, [0.8, 0.85, 1.0], 0.16 + 0.12 * (time * 1.3 + noise(i, 3) * TAU).sin());
    }
    skyline(&mut field, water);

    let mut brush = Brush { field: &mut field, view, floor: water };
    let picked = s.picked.filter(|_| s.phase == Phase::Aim);
    let target = picked.map(|i| s.preview(i));
    if let (Some(i), Some(circles)) = (picked, &target) {
        reach_outline(&mut brush, circles, hue(s.shells[i].kind), time);
    }
    for (i, shell) in s.shells.iter().enumerate() {
        let c = hue(shell.kind);
        let caught = target.as_ref().is_some_and(|t| t.iter().any(|&(x, y, r)| (shell.x - x).hypot(shell.y - y) < r + 1.5));
        match shell.flame {
            Flame::Spent => {}
            Flame::Lit(left) => shell_dot(&mut brush, shell.x, shell.y, 3.4 - left as f32 * 0.12, [1.0, 0.95, 0.8], 1.2),
            Flame::Waiting => {
                let (size, level) = if picked == Some(i) { (3.6, 1.3) } else if caught { (2.9, 1.25) } else { (2.3, if target.is_some() { 0.55 } else { 0.9 }) };
                for d in 0..5 {
                    brush.spark(shell.x, shell.y + 2.5 + d as f32, c, 0.26 * level);
                }
                shell_dot(&mut brush, shell.x, shell.y, size, c, level);
                if shell.kind == Kind::Hachi {
                    for a in hachi_angles(shell.angle) {
                        for d in 3..6 {
                            brush.spark(shell.x + a.cos() * d as f32, shell.y + a.sin() * d as f32, c, 0.5 * level);
                        }
                    }
                }
            }
        }
    }
    for b in &s.blooms {
        bloom(&mut brush, b);
    }

    // 川面。空を縮めて写し、波で横へ揺らす。
    let depth = field.height() as i32 - water;
    let squeeze = (water as f32 * 0.72 / depth as f32).max(1.0);
    for i in 0..depth {
        let from = water - 1 - (i as f32 * squeeze) as i32;
        let sway = (2.4 * (i as f32 * 0.9 + time * 5.0).sin()) as i32;
        for x in 0..field.width() as i32 {
            // 縮めた分の間も拾い、細い火の筋を取りこぼさない。
            let mut c = field.get(x + sway, from);
            let mid = field.get(x + sway, from - (squeeze / 2.0) as i32);
            for (a, b) in c.iter_mut().zip(mid) {
                *a = a.max(b);
            }
            field.set(x, water + i, [c[0] * 0.46 + 0.015, c[1] * 0.46 + 0.022, c[2] * 0.46 + 0.05]);
        }
    }
    field
}

fn skyline(field: &mut DotField, water: i32) {
    for x in 0..field.width() as i32 {
        let hill = 3.0 + 2.0 * (x as f32 / 9.0).sin() + 1.5 * (x as f32 / 3.7).sin();
        let block = (x / 5) as u32;
        let tower = if noise(block, 9) > 0.55 { 4.0 + 7.0 * noise(block, 11) } else { 0.0 };
        for y in 0..hill.max(tower) as i32 {
            let window = x % 5 != 0 && x % 2 == 0 && y % 3 == 1 && (y as f32) < tower && noise(x as u32, y as u32) > 0.72;
            field.set(x, water - 1 - y, if window { [0.62, 0.46, 0.22] } else { [0.020, 0.022, 0.034] });
        }
    }
}

fn shell_dot(brush: &mut Brush, x: f32, y: f32, size: f32, color: Rgb, level: f32) {
    let v = brush.view;
    let (cx, cy, r) = (x * v.scale + v.left, y * v.scale + v.top, size * v.scale.max(0.9));
    brush.field.glow(cx, cy, r * 2.6, color, 0.30 * level);
    let reach = r.ceil() as i32;
    for iy in -reach..=reach {
        for ix in -reach..=reach {
            let d = ((ix * ix + iy * iy) as f32).sqrt();
            if d < r {
                let lit = mix(color, [1.0; 3], if d < r * 0.5 { 0.45 } else { 0.0 });
                brush.field.set(cx as i32 + ix, cy as i32 + iy, lit.map(|c| (c * level).min(1.0)));
            }
        }
    }
}

/// 火の届く範囲を、流れる点線の輪郭で見せる。
fn reach_outline(brush: &mut Brush, circles: &[(f32, f32, f32)], color: Rgb, time: f32) {
    let v = brush.view;
    let bound = |pick: fn(&(f32, f32, f32)) -> f32, max: bool| {
        circles.iter().map(pick).fold(if max { f32::MIN } else { f32::MAX }, if max { f32::max } else { f32::min })
    };
    let (x0, x1) = (bound(|c| c.0 - c.2, false), bound(|c| c.0 + c.2, true));
    let (y0, y1) = (bound(|c| c.1 - c.2, false), bound(|c| c.1 + c.2, true));
    let edge = 0.62 / v.scale;
    for py in (y0 * v.scale + v.top) as i32 - 1..=(y1 * v.scale + v.top) as i32 + 1 {
        for px in (x0 * v.scale + v.left) as i32 - 1..=(x1 * v.scale + v.left) as i32 + 1 {
            if py >= brush.floor {
                continue;
            }
            let (x, y) = ((px as f32 + 0.5 - v.left) / v.scale, (py as f32 + 0.5 - v.top) / v.scale);
            let d = circles.iter().map(|c| (x - c.0).hypot(y - c.1) - c.2).fold(f32::MAX, f32::min);
            if d < -edge {
                brush.field.add(px, py, color, 0.10);
            } else if d < edge {
                let dash = ((px - py) as f32 * 0.45 + time * 6.0).sin() > -0.35;
                brush.field.add(px, py, color, if dash { 0.75 } else { 0.18 });
            }
        }
    }
}

fn bloom(brush: &mut Brush, b: &Bloom) {
    let (age, c) = (b.age as f32, hue(b.kind));
    let life = (1.0 - age / (BLOOM_STEPS + 10) as f32).max(0.0);
    let seed = b.order.wrapping_mul(97);
    if b.age < 7 {
        let v = brush.view;
        let k = 1.0 - age / 7.0;
        brush.field.glow(b.x * v.scale + v.left, b.y * v.scale + v.top, b.r * 0.9 * v.scale, [1.0, 0.92, 0.78], 1.1 * k);
    }
    let open = |t: f32, over: f32| 1.0 - (-t * 3.4 / over).exp();
    match b.kind {
        Kind::Kiku => {
            for layer in 0..2 {
                let (n, reach) = if layer == 0 { (44, 1.0) } else { (24, 0.52) };
                for i in 0..n {
                    let a = (i as f32 + 0.35 * noise(seed + i, 1)) / n as f32 * TAU;
                    let far = b.r * reach * (0.94 + 0.10 * noise(seed + i, 2 + layer));
                    let tone = if layer == 0 { c } else { [1.0, 0.86, 0.58] };
                    let ray = Ray { center: (b.x, b.y), angle: a, far: far * open(age, 15.0), drop: 0.0011 * age * age };
                    brush.ray(ray, tone, 0.95 * life.powf(1.4), 0.62 * life);
                }
            }
        }
        Kind::Botan => {
            for i in 0..110 {
                let a = noise(seed + i, 4) * TAU;
                let d = b.r * noise(seed + i, 5).sqrt() * open(age, 18.0);
                let twinkle = 0.62 + 0.38 * (age * 0.35 + noise(seed + i, 6) * TAU).sin();
                let tone = if i % 7 == 0 { [1.0, 0.85, 0.88] } else { c };
                brush.spark(b.x + a.cos() * d, b.y + a.sin() * d + 0.0004 * age * age, tone, twinkle * life.powf(0.55));
            }
        }
        Kind::Yanagi => {
            for i in 0..34 {
                let a = (i as f32 + 0.4 * noise(seed + i, 7)) / 34.0 * TAU;
                let far = b.r * (0.72 + 0.36 * noise(seed + i, 8));
                let sink = b.r * YANAGI_FALL * (0.78 + 0.3 * noise(seed + i, 9));
                brush.streak(age, 20, 1.9, c, 0.62 * life.powf(0.9), |t| {
                    let d = far * open(t, 14.0);
                    (b.x + a.cos() * d, b.y + a.sin() * d * 0.9 + sink * ((t - 10.0).max(0.0) / 56.0).powf(1.3))
                });
            }
        }
        Kind::Senrin => {
            for i in 0..18 {
                let a = i as f32 / 18.0 * TAU;
                brush.streak(age, 7, 1.6, c, 0.8 * (1.0 - age / 34.0).max(0.0), |t| {
                    let d = b.r * open(t, 12.0);
                    (b.x + a.cos() * d, b.y + a.sin() * d)
                });
            }
            for (k, (x, y)) in senrin_children(b.x, b.y, b.r).into_iter().enumerate() {
                let later = age - SENRIN_DELAY as f32;
                if later < 0.0 {
                    let u = age / SENRIN_DELAY as f32;
                    brush.spark(b.x + (x - b.x) * u, b.y + (y - b.y) * u, [0.9, 0.96, 1.0], 0.9);
                    continue;
                }
                for i in 0..22 {
                    let a = (i as f32 + noise(seed + i, 12 + k as u32) * 0.5) / 22.0 * TAU;
                    let tone = if k % 2 == 0 { c } else { [0.82, 0.93, 1.0] };
                    let left = (1.0 - later / 60.0).max(0.0);
                    let ray = Ray { center: (x, y), angle: a, far: b.r * SENRIN_CHILD * open(later, 12.0), drop: 0.001 * later * later };
                    brush.ray(ray, tone, 0.9 * left, 0.7 * left);
                }
            }
        }
        Kind::Hachi => {
            let far = b.r * HACHI_REACH;
            for (k, a) in hachi_angles(b.angle).into_iter().enumerate() {
                for i in 0..5 {
                    let swing = noise(seed + i, 20 + k as u32);
                    brush.streak(age, 26, 1.0, c, 0.85 * (1.0 - (age - 34.0).max(0.0) / 34.0).max(0.0), |t| {
                        let d = far * (t / 40.0).min(1.0);
                        let side = b.r * 0.75 * (t * (0.22 + 0.16 * swing) + swing * TAU).sin() * (t / 8.0).min(1.0);
                        (b.x + a.cos() * d - a.sin() * side, b.y + a.sin() * d + a.cos() * side)
                    });
                }
            }
        }
    }
}
