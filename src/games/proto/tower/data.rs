//! 自販機の塔 — 階・客・強化の表。値段と稼ぎの伸び方は `simulator` で確かめる。

use crate::dot_field::Rgb;

/// 階の数。最後の3つは、のれん分けの先でだけ開く。
pub const FLOORS: usize = 15;
pub const OPEN_FLOORS: usize = 12;

pub struct Floor {
    pub item: &'static str,
    /// 1台目の値段。
    pub cost: f64,
    /// 1台が1秒に稼ぐ額。
    pub earn: f64,
    pub tone: Rgb,
}

const fn floor(item: &'static str, cost: f64, earn: f64, tone: Rgb) -> Floor {
    Floor { item, cost, earn, tone }
}

pub const TOWER: [Floor; FLOORS] = [
    floor("みず", 10.0, 0.4, [0.36, 0.72, 1.0]),
    floor("お茶", 160.0, 2.4, [0.46, 0.86, 0.46]),
    floor("珈琲", 2.6e3, 14.0, [0.86, 0.56, 0.34]),
    floor("アイス", 4.2e4, 82.0, [0.62, 0.92, 0.98]),
    floor("ガチャ", 6.5e5, 480.0, [1.0, 0.44, 0.42]),
    floor("カップ麺", 1.1e7, 2.9e3, [1.0, 0.76, 0.30]),
    floor("かみなり", 2.0e8, 1.8e4, [1.0, 0.94, 0.42]),
    floor("わたぐも", 2.4e9, 1.15e5, [0.94, 0.80, 0.96]),
    floor("月のもち", 4.8e10, 7.5e5, [0.96, 0.92, 0.72]),
    floor("ほし", 1.2e12, 5.0e6, [0.60, 0.70, 1.0]),
    floor("ゆめ", 3.6e13, 3.4e7, [0.98, 0.52, 0.86]),
    floor("きのう", 9.0e14, 2.4e8, [0.42, 0.92, 0.80]),
    floor("うらがわ", 2.6e16, 1.8e9, [0.86, 0.36, 0.52]),
    floor("ことば", 8.0e17, 1.4e10, [0.90, 0.90, 0.94]),
    floor("はじまり", 2.6e19, 1.1e11, [1.0, 0.84, 0.50]),
];

/// 同じ階に置くたび、次の1台はこれだけ高くなる。
pub const DEARER: f64 = 1.15;

/// この台数に届くたび、階の稼ぎが2倍になり、飾りが1段豪華になる。
pub const RANKS: [u32; 9] = [10, 25, 50, 100, 150, 200, 250, 300, 400];

pub fn rank(count: u32) -> usize {
    RANKS.iter().filter(|&&n| count >= n).count()
}

/// 階ごとの改良。(要る台数, 1台目の値段の何倍か)。買うたび稼ぎが2倍。
pub const BETTER: [(u32, f64); 6] = [(1, 10.0), (15, 160.0), (35, 3.0e3), (60, 8.0e4), (90, 5.0e6), (130, 1.0e9)];

/// 塔全体の看板。(要る総台数, 値段)。買うたび全部の稼ぎが上がる。
pub const SIGNS: [(u32, f64); 7] = [(20, 2.5e3), (60, 3.0e5), (120, 8.0e7), (200, 3.0e10), (300, 2.0e13), (420, 2.0e16), (560, 3.0e19)];
pub const SIGN_GAIN: f64 = 1.3;

/// 手で売る強さ。(要る回数, 値段)。
pub const TAPS: [(u32, f64); 3] = [(25, 60.0), (150, 6.0e3), (500, 2.0e6)];

/// 珍しい客を呼ぶ仕掛け。(要る出会いの数, 値段)。
pub const BAITS: [(u32, f64); 3] = [(3, 5.0e4), (12, 2.0e8), (40, 5.0e12)];

/// 図鑑の効き目を強める額縁。(要る枚数, 値段)。
pub const FRAMES: [(u32, f64); 3] = [(12, 4.0e6), (24, 6.0e10), (36, 9.0e14)];

/// 珍しい客。塔の前を横切り、触れると贈り物をくれる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guest {
    Cat,
    Balloon,
    Fox,
    Tanuki,
    Whale,
    Alien,
}

impl Guest {
    pub const ALL: [Guest; 6] = [Guest::Cat, Guest::Balloon, Guest::Fox, Guest::Tanuki, Guest::Whale, Guest::Alien];

    /// この階を開けると通りかかるようになる。
    pub fn home(self) -> usize {
        [0, 1, 3, 5, 7, 8][self as usize]
    }

    pub fn tone(self) -> Rgb {
        [[1.0, 0.82, 0.52], [1.0, 0.48, 0.50], [1.0, 0.62, 0.26], [0.74, 0.60, 0.44], [0.46, 0.70, 1.0], [0.60, 1.0, 0.62]][self as usize]
    }
}

/// のれん分けで持って行ける物。(名前, のれんの枚数)。
pub const PERKS: [(&str, u32); 8] = [
    ("下の5階つき", 1),
    ("珍客 1.5倍", 3),
    ("裏の階", 8),
    ("問屋 2倍", 15),
    ("祭り 2倍", 30),
    ("言葉の階", 60),
    ("贈り物 2倍", 120),
    ("始まりの階", 250),
];
pub const PERK_REGULARS: usize = 0;
pub const PERK_CATS: usize = 1;
pub const PERK_TRUCK: usize = 3;
pub const PERK_DRUM: usize = 4;
pub const PERK_LUCK: usize = 6;
/// 13〜15番目の階を開く物。
pub const PERK_FLOORS: [usize; FLOORS - OPEN_FLOORS] = [2, 5, 7];

/// 塔の呼び名。(開いている階の数, 名前)。
pub const TITLES: [(usize, &str); 11] = [
    (0, "だれもいない路地裏"),
    (2, "ちいさな自販機通り"),
    (3, "あかりのともる坂"),
    (5, "にぎわう自販機横丁"),
    (6, "屋上のある塔"),
    (7, "かみなり塔"),
    (8, "雲をつく塔"),
    (9, "月にとどく塔"),
    (10, "星の海の塔"),
    (11, "夢の中の塔"),
    (12, "きのうに続く塔"),
];

pub fn title(open: usize) -> &'static str {
    TITLES.iter().rev().find(|t| open >= t.0).map_or(TITLES[0].1, |t| t.1)
}
