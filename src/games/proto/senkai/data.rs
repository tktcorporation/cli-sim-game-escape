//! 千回目の勇者 — 技・魔物・世界の表。

use crate::dot_field::Rgb;

pub const CARDS: usize = 14;
/// 札のうち、これより前が技、後ろが素質。
pub const SKILLS: usize = 10;
pub const TOP: u32 = 5;
/// 一生のうちに持てる技の数。
pub const HANDS: usize = 5;

pub struct Card {
    pub name: &'static str,
    pub hint: &'static str,
    /// 段が上がりきった時の名。
    pub awake: &'static str,
    pub tone: Rgb,
    /// 覚えるまでに要る、見届けた一生の数。
    pub lives: u32,
}

const fn card(name: &'static str, hint: &'static str, awake: &'static str, tone: Rgb, lives: u32) -> Card {
    Card { name, hint, awake, tone, lives }
}

pub const DECK: [Card; CARDS] = [
    card("剣", "なぎ払う", "大旋風", [0.96, 0.94, 0.88], 0),
    card("火", "爆ぜる玉", "火の鳥", [1.0, 0.50, 0.22], 0),
    card("輪", "刃が回る", "千の刃", [0.72, 0.86, 1.0], 0),
    card("矢", "四方貫く", "光の雨", [1.0, 0.92, 0.50], 1),
    card("雷", "天の一撃", "神鳴り", [0.70, 0.76, 1.0], 3),
    card("氷", "凍らせる", "永久凍土", [0.46, 0.90, 1.0], 5),
    card("毒", "毒の足跡", "毒の花園", [0.62, 0.94, 0.32], 7),
    card("星", "星が降る", "星降る夜", [1.0, 0.72, 0.90], 9),
    card("影", "もう一人", "百の影", [0.70, 0.50, 1.0], 12),
    card("嵐", "吸い込む", "大嵐", [0.50, 0.98, 0.78], 15),
    card("剛", "強さ+30%", "", [1.0, 0.40, 0.36], 0),
    card("迅", "手数+18%", "", [0.98, 0.80, 0.40], 0),
    card("広", "広さ+20%", "", [0.60, 0.88, 0.66], 2),
    card("癒", "傷が治る", "", [1.0, 0.62, 0.74], 4),
];

/// 2つの技がそろった時に起きること (技, 技, 名, 見せ方のひとこと)。
pub const PAIRS: [(usize, usize, &str, &str); 5] = [
    (4, 5, "感電", "凍った敵に雷×3"),
    (1, 6, "爆炎", "毒の敵が爆ぜる"),
    (1, 9, "火旋風", "嵐が燃える"),
    (0, 2, "剣の舞", "刃が倍速"),
    (3, 7, "流星群", "矢が星を呼ぶ"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breed {
    Blob,
    Bat,
    Ghost,
    Rock,
    Boss,
}

pub struct World {
    pub name: &'static str,
    pub floor: Rgb,
    pub deco: Rgb,
    pub foe: Rgb,
    /// 主の種類の見た目。
    pub lord: &'static str,
}

pub const WORLDS: [World; 8] = [
    World { name: "はじまりの野", floor: [0.10, 0.20, 0.13], deco: [0.28, 0.52, 0.26], foe: [1.0, 0.60, 0.50], lord: "野の王" },
    World { name: "赤い砂", floor: [0.26, 0.14, 0.09], deco: [0.62, 0.36, 0.20], foe: [0.42, 0.90, 0.88], lord: "砂の王" },
    World { name: "青い洞", floor: [0.05, 0.11, 0.20], deco: [0.20, 0.46, 0.66], foe: [1.0, 0.72, 0.42], lord: "洞の王" },
    World { name: "花の墓地", floor: [0.15, 0.09, 0.18], deco: [0.72, 0.36, 0.60], foe: [0.72, 0.94, 0.44], lord: "墓の王" },
    World { name: "雪の原", floor: [0.30, 0.36, 0.44], deco: [0.80, 0.88, 0.96], foe: [0.94, 0.36, 0.58], lord: "雪の王" },
    World { name: "火の底", floor: [0.17, 0.04, 0.04], deco: [0.96, 0.34, 0.12], foe: [0.72, 0.90, 1.0], lord: "火の王" },
    World { name: "黄金の城", floor: [0.22, 0.17, 0.08], deco: [0.88, 0.68, 0.28], foe: [0.78, 0.52, 1.0], lord: "城の王" },
    World { name: "時の果て", floor: [0.05, 0.03, 0.10], deco: [0.56, 0.50, 0.92], foe: [0.96, 0.96, 1.0], lord: "時の王" },
];

pub fn world(i: u32) -> &'static World {
    &WORLDS[i as usize % WORLDS.len()]
}

/// 主が現れる時刻 (秒)。
pub const LORD_AT: f32 = 75.0;
pub const HERALD_AT: [f32; 2] = [25.0, 50.0];
