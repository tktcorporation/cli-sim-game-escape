//! いくさ絵巻 — 兵種・国の表。

use crate::dot_field::Rgb;

pub const KINDS: usize = 10;
/// 1つの国の戦の数。最後の1つに敵将がいる。
pub const BATTLES: u32 = 5;

pub struct Kind {
    /// 兵の1文字と、率いる将の名。
    pub name: &'static str,
    pub leader: &'static str,
    pub skill: &'static str,
    pub hp: f64,
    pub atk: f64,
    pub gap: f32,
    pub reach: f32,
    pub pace: f32,
    /// 画面に並ぶ人数の上限。これより多い兵は、1人の強さに回る。
    pub most: u32,
    /// 巻き込む広さ。
    pub blast: f32,
    pub tone: Rgb,
    pub price: f64,
}

#[allow(clippy::too_many_arguments)]
const fn kind(name: &'static str, leader: &'static str, skill: &'static str, body: (f64, f64), swing: (f32, f32), pace: f32, most: u32, blast: f32, tone: Rgb, price: f64) -> Kind {
    Kind { name, leader, skill, hp: body.0, atk: body.1, gap: swing.0, reach: swing.1, pace, most, blast, tone, price }
}

pub const ARMY: [Kind; KINDS] = [
    kind("槍", "若武者", "槍ぶすま", (12.0, 3.0), (0.8, 6.0), 15.0, 14, 0.0, [0.96, 0.42, 0.34], 4.0),
    kind("弓", "白鷺", "矢の雨", (7.0, 3.4), (1.2, 40.0), 14.0, 12, 0.0, [0.62, 0.90, 0.56], 30.0),
    kind("騎", "黒駒", "突撃", (20.0, 7.0), (0.9, 7.0), 34.0, 9, 0.0, [0.98, 0.74, 0.36], 260.0),
    kind("忍", "おぼろ", "影しばり", (11.0, 5.0), (0.35, 6.0), 44.0, 8, 0.0, [0.62, 0.54, 0.96], 2.4e3),
    kind("銃", "雷筒", "一斉撃ち", (9.0, 26.0), (2.2, 48.0), 12.0, 9, 0.0, [0.60, 0.80, 0.98], 2.2e4),
    kind("僧", "大法師", "ときの声", (46.0, 8.0), (1.0, 6.0), 13.0, 7, 0.0, [1.0, 0.92, 0.66], 2.0e5),
    kind("砲", "とどろき", "大筒", (18.0, 60.0), (3.0, 64.0), 8.0, 4, 13.0, [0.78, 0.76, 0.80], 1.9e6),
    kind("鬼", "金棒", "鬼の一撃", (260.0, 70.0), (1.3, 9.0), 13.0, 4, 9.0, [1.0, 0.36, 0.44], 1.8e7),
    kind("象", "灰山", "地ひびき", (900.0, 110.0), (1.8, 11.0), 10.0, 2, 13.0, [0.70, 0.74, 0.84], 1.7e8),
    kind("竜", "天つ風", "業火", (700.0, 200.0), (1.5, 46.0), 16.0, 1, 20.0, [0.42, 0.96, 0.86], 1.6e9),
];

/// 後から加わる兵種ほど、同じ人数でも強い。表の体力と力は、兵種の中の配分だけを表す。
pub fn grade(k: usize) -> f64 {
    6.0 * 2.9f64.powi(k as i32) / (ARMY[k].hp * ARMY[k].atk).sqrt()
}

/// 兵種の相性。`a` が `b` を攻める時の強さ。
pub fn against(a: usize, b: usize) -> f64 {
    const GOOD: [&[usize]; KINDS] = [&[2, 8], &[0, 3, 9], &[1, 4, 6], &[4, 5, 6], &[7, 8, 2], &[3, 7], &[0, 1, 5], &[0, 3, 5], &[2, 0, 4], &[1, 6, 8]];
    if GOOD[a].contains(&b) {
        1.8
    } else if GOOD[b].contains(&a) {
        0.7
    } else {
        1.0
    }
}

pub struct Realm {
    pub name: &'static str,
    /// 出てくる兵種。書いた順に数が多い。
    pub foes: &'static [usize],
    pub tone: Rgb,
}

/// 国ごとの敵将は、`ARMY` の同じ並び (1つ先) の将。倒すと仲間になる。
pub const REALMS: [Realm; 10] = [
    Realm { name: "桜の里", foes: &[0, 1], tone: [1.0, 0.66, 0.76] },
    Realm { name: "すすき野", foes: &[2, 0], tone: [0.98, 0.80, 0.44] },
    Realm { name: "竹の海", foes: &[3, 1, 0], tone: [0.52, 0.90, 0.52] },
    Realm { name: "夕やけ河原", foes: &[4, 0, 2], tone: [1.0, 0.58, 0.36] },
    Realm { name: "雪の峠", foes: &[5, 3, 1], tone: [0.76, 0.90, 1.0] },
    Realm { name: "潮のとりで", foes: &[6, 4, 0], tone: [0.40, 0.78, 0.96] },
    Realm { name: "鬼の谷", foes: &[7, 0, 3], tone: [1.0, 0.36, 0.32] },
    Realm { name: "霧の都", foes: &[8, 5, 4], tone: [0.80, 0.76, 0.94] },
    Realm { name: "雲の御殿", foes: &[9, 2, 1], tone: [0.60, 0.94, 0.98] },
    Realm { name: "月の宮", foes: &[7, 9, 8, 6], tone: [1.0, 0.88, 0.54] },
];

pub fn realm(i: u32) -> &'static Realm {
    &REALMS[i as usize % REALMS.len()]
}

/// 兵を増やした節目。越えるたび装いが変わり、強さが倍になる。
pub const RANKS: [u32; 7] = [10, 25, 50, 80, 120, 170, 230];

pub fn rank(count: u32) -> usize {
    RANKS.iter().take_while(|&&n| count >= n).count()
}
