//! 自販機 — 飲み物・客・場所・天気の中身と、買う値段。売れ方の数字は `logic.rs`。

use crate::dot_field::{rgb, Rgb};

/// 飲み物と場所の全種類。1つの町には、そのうちの一部だけがある (`Town`)。
pub const GOODS: usize = 21;
pub const PLACES: usize = 12;
/// 1つの町にある、飲み物と場所の数。
pub const RANGE: usize = 12;
pub const TILES: usize = 6;
pub const PEOPLE: usize = 5;

/// 飲み物の性格。客の好みと天気に、この並びで掛け合わせる。
/// 冷たい / 温かい / 甘い / 目が覚める / すっきり / 力がつく
type Traits = [f32; 6];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Bottle,
    Can,
    Short,
}

/// 缶の胴に描く印。色が近い缶も形で見分けられる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Drop,
    Leaf,
    Bubbles,
    Bean,
    Bolt,
    Heart,
    Corn,
    Star,
    Knot,
    Apple,
    Bowl,
    Flake,
    Cane,
    Palm,
    Sun,
    Yuzu,
    Comb,
    Flower,
}

pub struct Good {
    pub name: &'static str,
    pub hot: bool,
    /// 1本売れるごとの儲け。仕入れ値は売れた時に引いてある。
    pub gain: u32,
    pub shape: Shape,
    pub mark: Mark,
    traits: Traits,
    /// 並べておくと、その場所に来る客が増える割合。
    pub draw: f32,
    tone: (u8, u8, u8),
}

impl Good {
    pub fn color(&self) -> Rgb {
        rgb(self.tone.0, self.tone.1, self.tone.2)
    }
}

#[allow(clippy::too_many_arguments)]
const fn good(name: &'static str, hot: bool, gain: u32, shape: Shape, mark: Mark, traits: Traits, draw: f32, tone: (u8, u8, u8)) -> Good {
    Good { name, hot, gain, shape, mark, traits, draw, tone }
}

pub const SHELF: [Good; GOODS] = [
    good("水", false, 65, Shape::Bottle, Mark::Drop, [0.8, 0.0, 0.0, 0.0, 0.9, 0.2], 0.0, (120, 196, 255)),
    good("お茶", false, 70, Shape::Bottle, Mark::Leaf, [0.6, 0.0, 0.0, 0.1, 1.0, 0.0], 0.0, (116, 206, 104)),
    good("ソーダ", false, 75, Shape::Can, Mark::Bubbles, [0.8, 0.0, 0.9, 0.0, 0.0, 0.1], 0.0, (64, 214, 196)),
    good("ホットコーヒー", true, 75, Shape::Short, Mark::Bean, [0.0, 0.7, 0.1, 1.0, 0.0, 0.0], 0.0, (196, 112, 62)),
    good("あつい茶", true, 75, Shape::Bottle, Mark::Leaf, [0.0, 0.9, 0.0, 0.1, 0.9, 0.0], 0.0, (222, 148, 48)),
    good("スポーツ", false, 90, Shape::Bottle, Mark::Bolt, [0.9, 0.0, 0.2, 0.0, 0.4, 0.9], 0.0, (92, 128, 255)),
    good("冷コーヒー", false, 90, Shape::Can, Mark::Bean, [0.7, 0.0, 0.1, 1.0, 0.1, 0.0], 0.0, (150, 128, 170)),
    good("ココア", true, 100, Shape::Short, Mark::Heart, [0.0, 0.8, 1.0, 0.0, 0.0, 0.1], 0.0, (240, 118, 128)),
    good("コーンスープ", true, 110, Shape::Short, Mark::Corn, [0.0, 1.0, 0.3, 0.0, 0.2, 0.7], 0.0, (250, 206, 78)),
    good("ビリビリ", false, 140, Shape::Can, Mark::Bolt, [0.5, 0.0, 0.5, 0.9, 0.0, 1.0], 0.0, (204, 240, 70)),
    good("おみくじ缶", true, 120, Shape::Short, Mark::Knot, [0.3, 0.3, 0.5, 0.3, 0.3, 0.3], 0.10, (238, 78, 70)),
    good("星ソーダ", false, 200, Shape::Can, Mark::Star, [0.5, 0.1, 0.8, 0.2, 0.0, 0.3], 0.25, (176, 122, 255)),
    // 北の町の名物
    good("ホットりんご", true, 100, Shape::Short, Mark::Apple, [0.0, 0.8, 0.8, 0.0, 0.5, 0.1], 0.0, (232, 84, 70)),
    good("甘酒", true, 125, Shape::Can, Mark::Bowl, [0.0, 0.9, 0.7, 0.0, 0.1, 0.8], 0.0, (226, 206, 170)),
    good("雪見ソーダ", false, 200, Shape::Bottle, Mark::Flake, [0.2, 0.2, 0.8, 0.2, 0.2, 0.2], 0.25, (150, 226, 250)),
    // 南の町の名物
    good("さとうきび", false, 100, Shape::Can, Mark::Cane, [0.8, 0.0, 0.9, 0.0, 0.3, 0.6], 0.0, (236, 222, 150)),
    good("ココナツ", false, 125, Shape::Short, Mark::Palm, [0.9, 0.0, 0.5, 0.0, 0.8, 0.4], 0.0, (176, 116, 72)),
    good("マンゴー", false, 200, Shape::Can, Mark::Sun, [0.6, 0.0, 1.0, 0.0, 0.2, 0.3], 0.25, (255, 156, 40)),
    // 雨の町の名物
    good("ゆず茶", true, 100, Shape::Bottle, Mark::Yuzu, [0.0, 0.7, 0.5, 0.0, 0.9, 0.0], 0.0, (236, 214, 60)),
    good("黒蜜ラテ", false, 125, Shape::Can, Mark::Comb, [0.3, 0.0, 0.8, 0.9, 0.0, 0.2], 0.0, (126, 82, 58)),
    good("あじさいソーダ", false, 200, Shape::Bottle, Mark::Flower, [0.4, 0.1, 0.7, 0.2, 0.4, 0.2], 0.25, (134, 128, 240)),
];

pub struct Person {
    /// 好み。飲み物の性格と同じ並び。
    likes: Traits,
    pub tone: (u8, u8, u8),
}

/// お年寄り / 学生 / 勤め人 / 職人 / 旅人
pub const FOLK: [Person; PEOPLE] = [
    Person { likes: [0.1, 0.6, 0.2, 0.1, 1.1, 0.0], tone: (158, 176, 150) },
    Person { likes: [0.5, 0.0, 1.2, 0.0, 0.0, 0.4], tone: (108, 146, 244) },
    Person { likes: [0.1, 0.2, 0.0, 1.3, 0.3, 0.0], tone: (188, 160, 214) },
    Person { likes: [0.5, 0.1, 0.1, 0.4, 0.2, 1.2], tone: (246, 168, 72) },
    Person { likes: [0.4, 0.4, 0.4, 0.1, 0.5, 0.3], tone: (240, 126, 150) },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Hot,
    Mild,
    Rain,
    Cold,
    Snow,
}

impl Sky {
    /// 冷たい物・温かい物の欲しさへの足し引き。
    fn pull(self) -> (f32, f32) {
        match self {
            Sky::Hot => (1.2, -1.5),
            Sky::Mild => (0.15, 0.0),
            Sky::Rain => (-0.25, 0.35),
            Sky::Cold => (-1.0, 1.1),
            Sky::Snow => (-1.3, 1.3),
        }
    }
}

pub struct Place {
    pub name: &'static str,
    /// 並の空の下で通りかかる人数の目安。
    pub crowd: f32,
    /// 客層の比。`FOLK` と同じ並び。
    pub mix: [f32; PEOPLE],
    /// 空模様ごとの人出。`Sky` と同じ並び。
    pub by_sky: [f32; 5],
    /// 標高や風で、ほかより温かい物が欲しくなるぶん。
    chill: f32,
}

pub const SITES: [Place; PLACES] = [
    Place { name: "路地", crowd: 26.0, mix: [4.0, 2.0, 2.0, 0.0, 0.0], by_sky: [1.0, 1.0, 0.8, 0.9, 0.8], chill: 0.0 },
    Place { name: "学校", crowd: 30.0, mix: [0.0, 8.0, 1.0, 0.0, 0.0], by_sky: [1.2, 1.0, 0.8, 1.0, 0.8], chill: 0.0 },
    Place { name: "工事現場", crowd: 32.0, mix: [0.0, 0.0, 1.0, 8.0, 0.0], by_sky: [1.3, 1.1, 0.3, 1.1, 0.5], chill: 0.0 },
    Place { name: "駅前", crowd: 36.0, mix: [1.0, 2.0, 7.0, 0.0, 2.0], by_sky: [1.0, 1.0, 1.2, 1.1, 0.9], chill: 0.0 },
    Place { name: "浜辺", crowd: 36.0, mix: [0.0, 4.0, 0.0, 0.0, 6.0], by_sky: [1.7, 1.0, 0.3, 0.5, 0.3], chill: -0.2 },
    Place { name: "山の駅", crowd: 36.0, mix: [4.0, 0.0, 0.0, 1.0, 6.0], by_sky: [1.1, 1.0, 0.5, 1.2, 1.5], chill: 0.5 },
    Place { name: "スキー場", crowd: 34.0, mix: [0.0, 4.0, 0.0, 0.0, 6.0], by_sky: [0.4, 0.8, 0.5, 1.2, 1.7], chill: 0.4 },
    Place { name: "温泉", crowd: 34.0, mix: [6.0, 0.0, 1.0, 0.0, 4.0], by_sky: [0.7, 1.0, 1.0, 1.1, 1.4], chill: 0.1 },
    Place { name: "市場", crowd: 36.0, mix: [4.0, 1.0, 0.0, 3.0, 4.0], by_sky: [1.2, 1.1, 0.5, 1.0, 0.8], chill: 0.0 },
    Place { name: "灯台", crowd: 34.0, mix: [1.0, 3.0, 0.0, 0.0, 7.0], by_sky: [1.5, 1.1, 0.3, 0.7, 0.3], chill: -0.1 },
    Place { name: "神社", crowd: 32.0, mix: [5.0, 1.0, 0.0, 0.0, 5.0], by_sky: [1.0, 1.1, 1.0, 1.0, 1.2], chill: 0.1 },
    Place { name: "港", crowd: 34.0, mix: [1.0, 0.0, 2.0, 8.0, 0.0], by_sky: [1.1, 1.0, 0.9, 1.0, 0.6], chill: 0.1 },
];

/// 1日のうちで、その客がよく歩く時間。夜明け・朝・昼・夕・夜・夜ふけの順で、
/// 合計を6にそろえ、1日を通した人数が時間帯で変わらないようにする。
const HOURS: [[f32; 6]; PEOPLE] = [
    [1.4, 1.5, 1.1, 0.8, 0.6, 0.6],
    [0.7, 1.1, 0.9, 1.7, 1.0, 0.6],
    [0.8, 1.3, 0.8, 1.3, 1.2, 0.6],
    [0.9, 1.3, 1.5, 1.1, 0.6, 0.6],
    [0.7, 1.2, 1.4, 1.3, 0.8, 0.6],
];

/// 時刻 `t` (0..1、0 が夜明け) にその客がどれだけ歩いているか。
pub fn about(person: usize, t: f32) -> f32 {
    let at = t.rem_euclid(1.0) * 6.0;
    let (i, k) = (at as usize % 6, at.fract());
    HOURS[person][i] * (1.0 - k) + HOURS[person][(i + 1) % 6] * k
}

/// 町1つ。空の癖も、ある場所も、名物の缶も違うので、前の町で覚えた並びが
/// そのままは通じない。
pub struct Town {
    pub name: &'static str,
    /// 暑さ寒さの偏り。
    pub heat: f32,
    /// 雨の降りやすさ。
    pub rain: f32,
    /// ひらく順。先頭は最初から台がある。
    pub sites: [usize; TILES],
    /// 仕入れられるようになる順。先頭の `FIRST_GOODS` 種は最初から並べられる。
    pub goods: [usize; RANGE],
}

pub const FIRST_GOODS: usize = 4;

pub const TOWNS: [Town; 4] = [
    Town { name: "はじめの町", heat: 0.0, rain: 0.20, sites: [0, 1, 2, 3, 4, 5], goods: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] },
    Town { name: "北の町", heat: -0.55, rain: 0.15, sites: [5, 0, 6, 3, 2, 7], goods: [4, 3, 1, 0, 12, 7, 8, 6, 5, 13, 10, 14] },
    Town { name: "南の町", heat: 0.55, rain: 0.20, sites: [4, 1, 8, 3, 0, 9], goods: [0, 2, 1, 5, 15, 6, 9, 16, 4, 7, 10, 17] },
    Town { name: "雨の町", heat: -0.1, rain: 0.55, sites: [3, 0, 10, 1, 5, 11], goods: [1, 3, 2, 8, 18, 4, 0, 7, 19, 10, 9, 20] },
];

/// n番目にひらく物の値段。はじめの町での額で、次の町へ進むほど物価が上がる。
pub const GOOD_COST: [u64; RANGE - FIRST_GOODS] = [1_500, 12_000, 60_000, 250_000, 1_000_000, 3_200_000, 8_000_000, 20_000_000];
pub const SITE_COST: [u64; TILES - 1] = [5_000, 110_000, 1_200_000, 6_000_000, 24_000_000];
pub const TRUCK_COST: [u64; 2] = [450_000, 12_000_000];

/// その客がその空の下でその飲み物を欲しがる強さ (気まぐれは含まない)。
pub fn craving(person: usize, site: usize, sky: Sky, item: usize) -> f32 {
    let (likes, traits) = (&FOLK[person].likes, &SHELF[item].traits);
    let (cool, warm) = sky.pull();
    let chill = SITES[site].chill;
    let taste: f32 = likes.iter().zip(traits).map(|(l, t)| l * t).sum();
    taste + traits[0] * (cool - chill) + traits[1] * (warm + chill)
}
