//! 常夜灯 — 戦場の情景。
//!
//! `EverlightState` から点描の面 (`DotField`) を組み立てる純粋な描画。画面の
//! 主役は灯の光で、暖かい色は味方 (灯・残り火・宝箱)、冷たい色は魔物、赤は
//! 避けるべき物だけに使う。色数を絞るのは、数十体が同時に動いても
//! 「何を狙い、何を避けるか」が一目で分かるようにするため。
//!
//! 魔物の形は小さな関数 (`body_at`) で持つ。画面の大きさに合わせて点の数が
//! 変わっても輪郭が崩れず、揺らぎや羽ばたきも時間を渡すだけで付けられる。

use std::f32::consts::{PI, TAU};

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::style::Color;

use crate::dot_field::{dither, mix, rgb, DotField, Rgb};

use super::state::{
    Enemy, EnemyKind, EverlightState, WeaponKind, AIM_HALF_WIDTH, BREACH_Y, CHEST_FALL_SPEED, EMBER_FADE_TICKS,
    ENEMY_BULLET_RADIUS, KILL_EFFECT_TICKS, LANE_HALF_WIDTH, LANTERN_Y, SHAKE_TICKS, SPAWN_Y, WORLD_H, WORLD_W,
};

pub(super) const FLAME_CORE: Rgb = [1.0, 0.96, 0.82];
pub(super) const FLAME: Rgb = [1.0, 0.72, 0.30];
pub(super) const EMBER: Rgb = [1.0, 0.48, 0.16];
pub(super) const DANGER: Rgb = [1.0, 0.24, 0.22];
/// 光の外にいる魔物の体。夜空よりわずかに明るいだけの影にする。
const SHADOW: Rgb = [0.13, 0.15, 0.24];
const STEEL: Rgb = [0.59, 0.63, 0.75];
pub(super) const NIGHT: Rgb = [0.55, 0.62, 0.85];

/// 敵を当たり判定の半径に対してどれだけの大きさで描くか。弾にも太さがあり、
/// 実際に当たるのは半径より少し外側なので、その見た目に合わせて大きめに描く。
const ENEMY_DRAW_SCALE: f32 = 1.55;

/// ワールド座標から点への変換。
///
/// 戦場の縦横比は端末の形で変わるため、ワールド座標の円をそのまま描くと
/// 縦か横に潰れる。位置は縦横別々に、大きさは面積を保つ1つの倍率で変換する
/// ことで、どの画面でも丸いものが丸く見える。
pub(super) struct View {
    sx: f32,
    sy: f32,
    scale: f32,
    shift: (f32, f32),
}

impl View {
    pub(super) fn new(field: &DotField, shake: (f64, f64)) -> Self {
        let sx = field.width() as f32 / WORLD_W as f32;
        let sy = field.height() as f32 / WORLD_H as f32;
        Self { sx, sy, scale: (sx * sy).sqrt(), shift: (shake.0 as f32 * sx, shake.1 as f32 * sy) }
    }

    pub(super) fn at(&self, (x, y): (f64, f64)) -> (f32, f32) {
        (x as f32 * self.sx + self.shift.0, y as f32 * self.sy + self.shift.1)
    }

    pub(super) fn len(&self, world: f64) -> f32 {
        (world as f32 * self.scale).max(0.7)
    }
}

pub fn compose(state: &EverlightState, area: Rect) -> DotField {
    let mut field = DotField::for_area(area);
    if area.width == 0 || area.height == 0 {
        return field;
    }
    let view = View::new(&field, shake_offset(state));
    // tickの間も途切れず進む時刻。揺らぎ・羽ばたき・明滅の位相に使う。
    let time = (state.elapsed_ticks as f64 + state.frame_alpha) as f32;
    let light = if state.lantern.light_max > 0 {
        (state.lantern.light as f32 / state.lantern.light_max as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let lantern_x = state.lantern_draw_x();

    draw_stars(&mut field, time);
    draw_beam(&mut field, &view, lantern_x, AIM_HALF_WIDTH, light, time);
    draw_telegraphs(state, &mut field, &view, time);
    draw_area_weapons(state, &mut field, &view, lantern_x, time);
    for enemy in &state.enemies {
        draw_enemy(state, &mut field, &view, enemy, lantern_x, time);
    }
    draw_embers(state, &mut field, &view, time);
    draw_bursts(state, &mut field, &view);
    draw_projectiles(state, &mut field, &view);
    draw_chests(state, &mut field, &view, time);
    draw_enemy_bullets(state, &mut field, &view, time);
    draw_lantern(&mut field, &view, lantern_x, light, state.lantern_hurt_flash.is_active(), time);

    if state.pending_boons.is_some() {
        field.dim(0.3);
    }
    field
}

/// 灯が削れた瞬間に戦場を揺らすずれ (ワールド単位)。揺れは残りtickと共に
/// 収まる。
fn shake_offset(state: &EverlightState) -> (f64, f64) {
    let left = state.shake.ticks_left().min(SHAKE_TICKS) as f64;
    if left <= 0.0 {
        return (0.0, 0.0);
    }
    let strength = 1.6 * left / SHAKE_TICKS as f64;
    let phase = (state.elapsed_ticks as f64 + state.frame_alpha) * 5.0;
    (phase.sin() * strength, (phase * 1.7).cos() * strength * 0.6)
}

/// 0.0〜1.0 の決まった値。同じ入力からは常に同じ値を返すので、フレームごとに
/// 点が別の場所へ飛ばない。
pub(super) fn hash(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

pub(super) fn rgb_of(color: Color) -> Rgb {
    match color {
        Color::Rgb(r, g, b) => rgb(r, g, b),
        _ => FLAME_CORE,
    }
}

pub(super) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn draw_stars(field: &mut DotField, time: f32) {
    let (w, h) = (field.width() as i32, field.height() as i32);
    let count = w * h / 420;
    for i in 0..count {
        let depth = hash(i, 2);
        // 地平に近いほど星をまばらにし、夜空と地面を分ける。
        let y = (hash(i, 1) * h as f32 * 0.85) as i32;
        if hash(i, 5) < y as f32 / h as f32 {
            continue;
        }
        let twinkle = 0.75 + 0.25 * (time * (0.05 + 0.1 * depth) + depth * TAU).sin();
        field.add((hash(i, 3) * w as f32) as i32, y, NIGHT, (0.10 + 0.22 * depth) * twinkle);
    }
}

/// 灯の真上に立つ光の柱。`half_width` には灯が届く判定の半幅を渡し、照らす幅と
/// 一致させる。濃淡は点の粗密で作り、上へ行くほどまばらに夜へ溶ける。
pub(super) fn draw_beam(field: &mut DotField, view: &View, lantern_x: f64, half_width: f64, light: f32, time: f32) {
    let (cx, ground) = view.at((lantern_x, LANTERN_Y));
    let half = half_width as f32 * view.sx;
    let power = 0.45 + 0.55 * light;
    for y in 0..field.height() as i32 {
        let up = (ground - y as f32) / ground.max(1.0);
        // 灯の足元では光が丸く広がり始める。
        let spread = if up >= 0.0 { smoothstep(-0.02, 0.10, up) } else { 0.0 };
        if spread <= 0.0 {
            continue;
        }
        let reach = half * (0.25 + 0.75 * spread);
        let fall = 0.20 + 0.62 * (1.0 - up).powi(2);
        for x in (cx - reach).ceil() as i32..=(cx + reach).floor() as i32 {
            let off = (x as f32 - cx).abs() / reach;
            let drift = 0.05 * (y as f32 * 0.09 + time * 0.22 + (x as f32 * 0.05).sin() * 2.0).sin();
            let level = (fall * (1.0 - 0.45 * off * off) + drift) * power;
            field.add(x, y, FLAME, 0.11 * level + 0.02);
            if level > dither(x, y) {
                field.add(x, y, FLAME, 0.05 + 0.24 * level);
            }
        }
    }
    // 地面に落ちる光。
    field.glow(cx, ground, half * 1.1, FLAME, 0.22 * power);
}

fn draw_telegraphs(state: &EverlightState, field: &mut DotField, view: &View, time: f32) {
    let pulse = 0.35 + 0.25 * (time * 1.4).sin();
    for &lane in state.boss_telegraph.iter().flat_map(|t| t.lane_xs.iter()) {
        let (cx, _) = view.at((lane, 0.0));
        let half = LANE_HALF_WIDTH as f32 * view.sx;
        for y in 0..field.height() as i32 {
            for x in (cx - half) as i32..=(cx + half) as i32 {
                let edge = (x as f32 - cx).abs() / half;
                if dither(x, y) < pulse * (0.35 + 0.65 * edge) {
                    field.add(x, y, DANGER, 0.5);
                }
            }
        }
    }
}

/// 弾を撃たない武器。当たった範囲そのものを光らせ、判定の広さを伝える。
fn draw_area_weapons(state: &EverlightState, field: &mut DotField, view: &View, lantern_x: f64, time: f32) {
    // 極光・流星・雷光は、発火した時の位置を描く。今の灯の位置で描くと、
    // 発火後に動いたぶんだけ実際に当たった場所とずれる。
    if state.aurora_flash.is_active() {
        if let Some(w) = state.loadout.weapon(WeaponKind::Aurora) {
            let (cx, top) = view.at((state.aurora_flash_x, SPAWN_Y));
            let (_, bottom) = view.at((0.0, BREACH_Y));
            let half = (LANE_HALF_WIDTH * w.aurora_width_mult()) as f32 * view.sx;
            for y in top as i32..=bottom as i32 {
                let sway = (y as f32 * 0.11 + time * 0.8).sin() * half * 0.12;
                for x in (cx - half) as i32..=(cx + half) as i32 {
                    let off = ((x as f32 - cx - sway) / half).abs();
                    let level = (1.0 - off * off).max(0.0);
                    if level > dither(x, y) {
                        field.add(x, y, rgb_of(WeaponKind::Aurora.color()), 0.25 + 0.55 * level);
                    }
                }
            }
        }
    }
    if state.meteor_flash.is_active() {
        if let Some(w) = state.loadout.weapon(WeaponKind::Meteor) {
            let (cx, cy) = view.at(state.meteor_flash_pos);
            let r = view.len(w.meteor_radius());
            field.glow(cx, cy, r, FLAME, 0.9);
            ring(field, (cx, cy), r, FLAME_CORE, 0.8);
        }
    }
    if state.chain_flash.is_active() {
        let points: Vec<(f32, f32)> = state.chain_flash_points.iter().map(|&p| view.at(p)).collect();
        for pair in points.windows(2) {
            bolt(field, pair[0], pair[1], time);
        }
        for &(x, y) in &points {
            field.glow(x, y, view.len(3.0), [0.8, 0.85, 1.0], 0.9);
        }
    }
    if let Some(w) = state.loadout.weapon(WeaponKind::Halo) {
        let center = view.at((lantern_x, LANTERN_Y));
        let r = view.len(w.halo_radius());
        // 輪は薄く、回る光を強く。画面に常にある物なので、目立つのは動く側
        // だけにする。
        let steps = (r * TAU) as i32;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * TAU;
            let trail = ((a - time * 0.16).rem_euclid(TAU / 3.0) / (TAU / 3.0)).powi(3);
            field.add(
                (center.0 + a.cos() * r).round() as i32,
                (center.1 + a.sin() * r).round() as i32,
                rgb_of(WeaponKind::Halo.color()),
                0.12 + 0.85 * trail,
            );
        }
    }
}

pub(super) fn ring(field: &mut DotField, (cx, cy): (f32, f32), r: f32, color: Rgb, strength: f32) {
    let steps = (r * TAU).ceil().max(6.0) as i32;
    for i in 0..steps {
        let a = i as f32 / steps as f32 * TAU;
        field.add((cx + a.cos() * r).round() as i32, (cy + a.sin() * r).round() as i32, color, strength);
    }
}

fn bolt(field: &mut DotField, from: (f32, f32), to: (f32, f32), time: f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let jag = (hash(i / 3, time as i32) - 0.5) * 5.0 * (t * PI).sin();
        let (nx, ny) = if dx.abs() > dy.abs() { (0.0, jag) } else { (jag, 0.0) };
        field.add((from.0 + dx * t + nx) as i32, (from.1 + dy * t + ny) as i32, [0.85, 0.9, 1.0], 1.0);
    }
}

/// 体のある1点。
enum Part {
    Body,
    Eye,
    /// 装甲。弱点の武器と同じ色で光り、何で割れるかを伝える。
    Shield,
}

/// `(u, v)` は体の中心を原点、当たり判定の半径を1とした座標 (下が正)。
/// 体の外なら `None`。
fn body_at(kind: EnemyKind, u: f32, v: f32, time: f32) -> Option<Part> {
    let circle = |cx: f32, cy: f32, r: f32| (u - cx).powi(2) + (v - cy).powi(2) <= r * r;
    let eyes = |dx: f32, y: f32, r: f32| (u.abs() - dx).powi(2) + (v - y).powi(2) <= r * r;
    let part = |body: bool, eye: bool| if !body { None } else if eye { Some(Part::Eye) } else { Some(Part::Body) };
    match kind {
        // 揺らめく炎。
        EnemyKind::Wisp => {
            let tip = ((0.25 - v) / 1.45).clamp(0.0, 1.0);
            let lean = (time * 0.7 + v * 3.0).sin() * 0.3 * tip;
            let body = if v > 0.25 { circle(0.0, 0.25, 0.78) } else { (u - lean).abs() <= 0.78 * (1.0 - tip).powf(0.8) };
            part(body && v > -1.2, eyes(0.32, 0.25, 0.2))
        }
        // 羽ばたく羽虫。
        EnemyKind::Swarmling => {
            let flap = 0.35 + 0.55 * (time * 2.6).sin().abs();
            let wing = ((u.abs() - 0.75) / 0.6).powi(2) + ((v + 0.25) / flap).powi(2) <= 1.0;
            part(circle(0.0, 0.1, 0.5) || wing, circle(0.0, 0.1, 0.22))
        }
        // 角ばった石の塊。
        EnemyKind::Husk => {
            let body = u.abs() <= 0.92 && v.abs() <= 0.92 && u.abs() + v.abs() <= 1.38;
            part(body, eyes(0.38, -0.05, 0.2))
        }
        // 肩幅の広い巨体。
        EnemyKind::Brute => {
            let head = circle(0.0, -0.62, 0.42);
            let torso = v > -0.45 && v < 0.75 && u.abs() <= 1.05 - 0.35 * (v + 0.45);
            let arms = (u.abs() - 1.0).abs() <= 0.2 && v > -0.35 && v < 0.95 + 0.1 * (time * 0.3).sin();
            part(head || torso || arms, eyes(0.17, -0.62, 0.13))
        }
        // くっついた2つの球。割れることを形で予告する。
        EnemyKind::Splitter => {
            let gap = 0.42 + 0.1 * (time * 0.5).sin();
            let body = (u.abs() - gap).powi(2) + v * v <= 0.62 * 0.62;
            part(body, eyes(gap, 0.0, 0.2))
        }
        // 下へ突き刺さる鏃。
        EnemyKind::Charger => {
            let body = (-0.9..=1.2).contains(&v) && u.abs() <= (1.2 - v) * 0.5 && !(v < -0.3 && u.abs() < (-0.3 - v) * 0.8);
            part(body, circle(0.0, 0.2, 0.2))
        }
        // 1つ目の菱形。
        EnemyKind::Sniper => part(u.abs() * 1.35 + v.abs() <= 1.15, circle(0.0, 0.0, 0.34)),
        // 頭巾と、捧げ持つ光の玉。
        EnemyKind::Caster => {
            let hood = v > -1.05 && v < 0.75 && u.abs() <= 0.2 + 0.32 * (v + 1.05);
            let orb = circle(0.0, 1.05 + 0.12 * (time * 0.4).sin(), 0.3);
            part(hood || orb, eyes(0.2, -0.25, 0.13) || orb)
        }
        // 裾の揺れる亡霊。
        EnemyKind::Wraith => {
            let hem = 0.8 + 0.22 * (u * 7.0 + time * 0.6).sin();
            let body = if v < -0.1 { circle(0.0, -0.1, 0.88) } else { u.abs() <= 0.88 && v <= hem };
            part(body, eyes(0.34, -0.15, 0.2))
        }
        // 盾を下へ構えた兵。
        EnemyKind::Shielded | EnemyKind::SprayShielded | EnemyKind::AuroraShielded => {
            let d = (u * u + v * v).sqrt();
            if (0.86..=1.12).contains(&d) && v > -0.05 {
                return Some(Part::Shield);
            }
            part(circle(0.0, 0.0, 0.7), eyes(0.28, -0.1, 0.16))
        }
        // 角のある精鬼。
        EnemyKind::Elite => {
            let horns = v < -0.35 && v > -1.25 && (u.abs() - (0.55 + (-0.35 - v) * 0.3)).abs() <= 0.24 + (v + 0.35) * 0.18;
            part(circle(0.0, 0.1, 0.85) || horns, eyes(0.34, 0.0, 0.18))
        }
        // 冠と牙の魔王。
        EnemyKind::Boss => {
            let crown = v < -0.45 && v > -1.2 && ((u * 3.2).rem_euclid(1.0) - 0.5).abs() < (v + 1.2) * 0.7 && u.abs() < 0.8;
            let mouth = (0.4..0.62).contains(&v) && u.abs() < 0.5 && (u * 8.0).rem_euclid(1.0) < 0.6;
            part((circle(0.0, 0.05, 0.92) || crown) && !mouth, eyes(0.36, -0.08, 0.17))
        }
        // つば広の帽子と外套。
        EnemyKind::ShadowWitch => {
            let hat = v < -0.4 && v > -1.3 && (u - (-0.4 - v) * 0.25).abs() <= (v + 1.3) * 0.5;
            let brim = (-0.45..=-0.25).contains(&v) && u.abs() <= 1.0;
            let cloak = v > -0.3 && v < 1.0 + 0.12 * (u * 6.0 + time * 0.4).sin() && u.abs() <= 0.45 + 0.4 * (v + 0.3);
            part(hat || brim || cloak, eyes(0.2, -0.05, 0.12))
        }
        // うねる大蛇。
        EnemyKind::Serpent => {
            let spine = 0.55 * (v * 3.2 + time * 0.25).sin();
            let head = circle(0.55 * (3.2 * 0.85 + time * 0.25).sin(), 0.85, 0.42);
            let body = v.abs() <= 1.1 && (u - spine).abs() <= 0.30 + 0.06 * (v * 14.0).sin();
            let hx = u - 0.55 * (3.2 * 0.85 + time * 0.25).sin();
            part(head || body, (hx.abs() - 0.17).powi(2) + (v - 0.85).powi(2) <= 0.11 * 0.11)
        }
        // 欠けと影のある満月。
        EnemyKind::FullMoonBoss => {
            let crater = circle(-0.45, -0.4, 0.2) || circle(0.5, 0.42, 0.16) || circle(0.15, -0.68, 0.11);
            part(circle(0.0, 0.0, 1.0) && !crater, eyes(0.33, 0.02, 0.16))
        }
    }
}

fn draw_enemy(state: &EverlightState, field: &mut DotField, view: &View, enemy: &Enemy, lantern_x: f64, time: f32) {
    let at = state.enemy_draw_pos(enemy);
    let off = (at.0 - lantern_x).abs() - enemy.kind.radius();
    draw_shade(
        field,
        view,
        &Shade {
            kind: enemy.kind,
            id: enemy.id,
            at,
            lit: 1.0 - smoothstep(AIM_HALF_WIDTH as f32 - 1.0, AIM_HALF_WIDTH as f32 + 1.0, off as f32),
            hurt: enemy.hurt_flash.is_active(),
            health: (enemy.hp as f32 / enemy.max_hp.max(1) as f32).clamp(0.0, 1.0),
        },
        time,
    );
}

/// 描く魔物1体。
pub(super) struct Shade {
    pub kind: EnemyKind,
    pub id: u32,
    pub at: (f64, f64),
    /// 照らされ具合 (0..=1)。光の外の魔物は影と目だけにして、「照らさないと
    /// 倒せない」ことを見た目で伝える。
    pub lit: f32,
    pub hurt: bool,
    pub health: f32,
}

pub(super) fn draw_shade(field: &mut DotField, view: &View, shade: &Shade, time: f32) {
    let &Shade { kind, lit, hurt, health, .. } = shade;
    let (cx, cy) = view.at(shade.at);
    let r = view.len(kind.radius()) * ENEMY_DRAW_SCALE;
    let tint = rgb_of(kind.color());
    // 装甲を持つ兵は、体を鋼の色にして盾だけを弱点の色で光らせる。
    let color = if kind.weak_to().is_some() { STEEL } else { tint };
    let id = shade.id as i32;
    let phase = time + (shade.id % 64) as f32;

    if lit > 0.0 {
        field.glow(cx, cy, r * 1.7, color, 0.22 * lit);
    }
    let reach = (r * 1.4).ceil() as i32;
    let (ix, iy) = (cx.round() as i32, cy.round() as i32);
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let (u, v) = (dx as f32 / r, dy as f32 / r);
            let Some(part) = body_at(kind, u, v, phase) else {
                // 輪郭の外を1点ぶん暗く縁取り、重なった体が1つに見えないようにする。
                if body_at(kind, u * 0.84, v * 0.84, phase).is_some() {
                    field.cover(ix + dx, iy + dy, [0.02, 0.02, 0.04], 0.75);
                }
                continue;
            };
            let dot = if hurt {
                [1.0; 3]
            } else {
                match part {
                    // 灯は下にあるので、下側ほど明るく照り返す。
                    Part::Body => {
                        let shade = 0.55 + 0.4 * smoothstep(-1.0, 1.0, v);
                        // 削れた体は、減ったぶんだけ点が欠けて暗くなる。
                        let worn = if hash(id ^ (dx * 31), dy) > health { 0.3 } else { 1.0 };
                        mix(SHADOW, color.map(|c| c * shade * worn), lit)
                    }
                    Part::Eye => mix([0.52, 0.56, 0.86], [0.04, 0.05, 0.09], lit),
                    Part::Shield => {
                        mix(tint.map(|c| c * 0.35), tint, lit)
                    }
                }
            };
            field.cover(ix + dx, iy + dy, dot, 1.0);
        }
    }
}

fn draw_embers(state: &EverlightState, field: &mut DotField, view: &View, time: f32) {
    for (i, drop) in state.ember_drops.iter().enumerate() {
        // 消える直前は明滅して「急げ」を伝える。
        let fading = !drop.caught && drop.rest_ticks <= EMBER_FADE_TICKS;
        let alive = if fading { 0.35 + 0.45 * (time * 2.2).sin().abs() } else { 1.0 };
        // 残光を持つ残り火と、灯に捕まって飛んでいる残り火は大きく明るい。
        let size = if drop.ember > 0 || drop.caught { 2.6 } else { 1.9 };
        draw_ember(field, view, state.ember_draw_pos(drop), size, alive, time + i as f32 * 1.3);
    }
}

pub(super) fn draw_ember(field: &mut DotField, view: &View, at: (f64, f64), size: f64, alive: f32, time: f32) {
    let (x, y) = view.at(at);
    let r = view.len(size);
    field.glow(x, y, r * 1.9, EMBER, 0.75 * alive * (0.85 + 0.15 * (time * 1.3).sin()));
    field.glow(x, y, r * 0.8, FLAME_CORE, alive);
}

fn draw_bursts(state: &EverlightState, field: &mut DotField, view: &View) {
    for effect in &state.kill_effects {
        let elapsed = (KILL_EFFECT_TICKS - effect.ticks_left.min(KILL_EFFECT_TICKS)) as f64 + state.frame_alpha;
        let t = (elapsed / (KILL_EFFECT_TICKS + 1) as f64).clamp(0.0, 1.0) as f32;
        draw_burst(field, view, (effect.x, effect.y), effect.radius, rgb_of(effect.color), t);
    }
}

/// 砕ける瞬間。`t` は 0→1 で進む。
pub(super) fn draw_burst(field: &mut DotField, view: &View, at: (f64, f64), radius: f64, color: Rgb, t: f32) {
    let (cx, cy) = view.at(at);
    let r = view.len(radius);
    // 砕けた瞬間の閃光。
    if t < 0.35 {
        field.glow(cx, cy, r * 2.4, mix(color, [1.0; 3], 0.5), 0.9 * (1.0 - t / 0.35));
    }
    // 破片は外へ飛びながら遅くなり、灰になって消える。大きい敵ほど多く、
    // 遠くまで飛ぶので、何を倒したかが見分けられる。
    let shards = 8 + (r * 3.0) as i32;
    let seed = (at.0 * 13.0 + at.1 * 7.0) as i32;
    let eased = 1.0 - (1.0 - t).powi(3);
    for i in 0..shards {
        let speed = 0.35 + 0.65 * hash(seed, i);
        let angle = TAU * (i as f32 + hash(seed, i + 99)) / shards as f32;
        let reach = r * 0.3 + (r * 1.8 + 5.0) * eased * speed;
        let left = (1.0 - t / (0.55 + 0.45 * speed)).max(0.0);
        field.add(
            (cx + angle.cos() * reach) as i32,
            (cy + angle.sin() * reach) as i32,
            mix(EMBER, color, left),
            left,
        );
    }
}

fn draw_projectiles(state: &EverlightState, field: &mut DotField, view: &View) {
    for p in &state.projectiles {
        let (x, y) = view.at(state.projectile_draw_pos(p));
        let (dx, dy) = (p.vx as f32 * view.sx, p.vy as f32 * view.sy);
        let len = (dx * dx + dy * dy).sqrt();
        let color = rgb_of(p.color);
        // 進む向きの後ろへ尾を引かせ、点ではなく光の筋に見せる。
        let tail = view.len(7.0) as i32;
        if len > f32::EPSILON {
            for i in 0..tail {
                let left = 1.0 - i as f32 / tail as f32;
                let (tx, ty) = (x - dx / len * i as f32, y - dy / len * i as f32);
                field.add(tx.round() as i32, ty.round() as i32, mix(color, FLAME_CORE, left * left), left);
            }
        }
        field.glow(x, y, view.len(2.2), color, 0.7);
    }
}

fn draw_chests(state: &EverlightState, field: &mut DotField, view: &View, time: f32) {
    for c in &state.chests {
        let (cx, cy) = view.at(state.drifting_draw_pos((c.x, c.y), (0.0, CHEST_FALL_SPEED)));
        let r = view.len(3.4);
        field.glow(cx, cy, r * 2.6, FLAME, 0.45 + 0.15 * (time * 0.6).sin());
        let (w, h) = (r.round() as i32, (r * 0.75).round() as i32);
        for dy in -h..=h {
            for dx in -w..=w {
                let rim = dx.abs() == w || dy.abs() == h || dy == -h / 3;
                let lock = dx.abs() <= w / 4 && (dy + h / 3).abs() <= h / 3;
                let color = if lock { FLAME_CORE } else if rim { FLAME } else { [0.42, 0.24, 0.10] };
                field.cover(cx as i32 + dx, cy as i32 + dy, color, 1.0);
            }
        }
    }
}

fn draw_enemy_bullets(state: &EverlightState, field: &mut DotField, view: &View, time: f32) {
    for b in &state.enemy_bullets {
        let (x, y) = view.at(state.drifting_draw_pos((b.x, b.y), (b.vx, b.vy)));
        let r = view.len(ENEMY_BULLET_RADIUS) * (1.0 + 0.12 * (time * 2.0).sin());
        field.glow(x, y, r * 2.0, DANGER, 0.9);
        field.glow(x, y, r * 0.9, [1.0, 0.85, 0.8], 1.0);
    }
}

/// 灯。残量が減ると炎が縮み、光も弱まる。
pub(super) fn draw_lantern(field: &mut DotField, view: &View, lantern_x: f64, light: f32, hurt: bool, time: f32) {
    let (cx, cy) = view.at((lantern_x, LANTERN_Y));
    let flicker = 0.92 + 0.05 * (time * 0.9).sin() + 0.03 * (time * 2.3).sin();
    let (glow, core) = if hurt { (DANGER, [1.0; 3]) } else { (FLAME, FLAME_CORE) };
    field.glow(cx, cy, view.len(13.0) * (0.6 + 0.4 * light) * flicker, glow, 0.7);

    let r = view.len(5.2);
    let reach = (r * 1.3).ceil() as i32;
    let flame = 0.24 + 0.16 * light;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let (u, v) = (dx as f32 / r, dy as f32 / r);
            let frame = (v.abs() <= 0.72 && (u.abs() - 0.6).abs() <= 0.1)
                || (u.abs() <= 0.72 && (v.abs() - 0.78).abs() <= 0.11)
                || ((u * u + (v + 0.95).powi(2)).sqrt() - 0.3).abs() <= 0.09 && v < -0.85;
            let tip = ((0.2 - v) / (flame * 2.2)).clamp(0.0, 1.0);
            let sway = (time * 0.8 + v * 3.0).sin() * 0.1 * tip;
            let burning = if v > 0.2 {
                u * u + (v - 0.2).powi(2) <= flame * flame
            } else {
                tip < 1.0 && (u - sway).abs() <= flame * (1.0 - tip).powf(0.7)
            };
            let (x, y) = (cx.round() as i32 + dx, cy.round() as i32 + dy);
            if burning {
                field.cover(x, y, mix(core, glow, (u.abs() / flame).powi(2)), 1.0);
            } else if frame {
                field.cover(x, y, if hurt { DANGER } else { [0.86, 0.60, 0.32] }, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::everlight::logic;

    fn vigil() -> EverlightState {
        let mut state = EverlightState::new();
        logic::start_vigil(&mut state);
        state.enemies.clear();
        state
    }

    fn area() -> Rect {
        Rect::new(0, 0, 40, 30)
    }

    /// 柱が照らす幅は、自動照準が届く幅と同じでなければならない。狭いと
    /// 「照らしていないのに撃つ」、広いと「照らしたのに撃たない」になる。
    #[test]
    fn beam_covers_exactly_the_aiming_width() {
        let mut state = vigil();
        state.lantern.x = WORLD_W / 2.0;
        state.lantern.prev_x = state.lantern.x;
        let mut field = DotField::for_area(area());
        let view = View::new(&field, (0.0, 0.0));
        draw_beam(&mut field, &view, state.lantern.x, AIM_HALF_WIDTH, 1.0, 0.0);
        let half_height = field.height() / 2;
        let lit: Vec<usize> = (0..field.width())
            .filter(|&x| (0..half_height).any(|y| field.brightness(x, y) > 0.0))
            .collect();
        let to_world = |x: usize| x as f64 / field.width() as f64 * WORLD_W;
        let dot = WORLD_W / field.width() as f64;
        let (left, right) = (to_world(lit[0]), to_world(*lit.last().unwrap()));
        assert!((state.lantern.x - left - AIM_HALF_WIDTH).abs() <= dot, "左端 {left}");
        assert!((right - state.lantern.x - AIM_HALF_WIDTH).abs() <= dot, "右端 {right}");
    }

    #[test]
    fn every_enemy_kind_has_a_visible_body_at_phone_size() {
        for &kind in EnemyKind::all() {
            let r = 4.0;
            let dots = (-6..=6)
                .flat_map(|dy| (-6..=6).map(move |dx| (dx, dy)))
                .filter(|&(dx, dy)| body_at(kind, dx as f32 / r, dy as f32 / r, 0.0).is_some())
                .count();
            assert!(dots >= 12, "{kind:?} は {dots} 点しか無い");
        }
    }

    #[test]
    fn enemies_outside_the_beam_are_darker_than_inside() {
        let peak_at = |x: f64| {
            let mut state = vigil();
            state.lantern.x = WORLD_W / 2.0;
            state.lantern.prev_x = state.lantern.x;
            state.enemies.push(Enemy {
                id: 1,
                kind: EnemyKind::Husk,
                x,
                y: 40.0,
                hp: 20,
                max_hp: 20,
                hurt_flash: crate::effects::FlashTimer::new(),
                ranged_charge: None,
                slow_ticks: 0,
            });
            let mut field = DotField::for_area(area());
            let view = View::new(&field, (0.0, 0.0));
            draw_enemy(&state, &mut field, &view, &state.enemies[0], state.lantern.x, 0.0);
            let (cx, cy) = view.at((x, 42.0));
            field.brightness(cx as usize, cy as usize)
        };
        assert!(peak_at(WORLD_W / 2.0) > peak_at(8.0) * 2.0);
    }

    #[test]
    fn composing_never_panics_on_tiny_areas() {
        let state = vigil();
        for (w, h) in [(0, 0), (1, 1), (2, 40), (80, 1)] {
            compose(&state, Rect::new(0, 0, w, h));
        }
    }

    /// 全ての魔物の形を文字で並べる。`--ignored --nocapture` で実行する。
    #[test]
    #[ignore]
    fn dump_enemy_shapes() {
        for &kind in EnemyKind::all() {
            eprintln!("── {}", kind.name());
            let r = 8.0;
            for dy in -11..=11 {
                let row: String = (-11..=11)
                    .map(|dx| match body_at(kind, dx as f32 / r, dy as f32 / r, 3.0) {
                        Some(Part::Body) => "##",
                        Some(Part::Eye) => "()",
                        Some(Part::Shield) => "==",
                        None => "  ",
                    })
                    .collect();
                eprintln!("{}", row.trim_end());
            }
        }
    }
}
