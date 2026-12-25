//! 自販機 — 飲み物・客・場所・天気。遊びの数字はすべてここに置く。

use crate::dot_field::{rgb, Rgb};

pub const GOODS: usize = 12;
pub const PLACES: usize = 6;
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
}

pub struct Good {
    pub name: &'static str,
    pub hot: bool,
    pub price: u32,
    pub cost: u32,
    /// 仕入れ先をひらく値段。0 は最初から仕入れられる。
    pub unlock: u32,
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
const fn good(name: &'static str, hot: bool, price: u32, cost: u32, unlock: u32, shape: Shape, mark: Mark, traits: Traits, draw: f32, tone: (u8, u8, u8)) -> Good {
    Good { name, hot, price, cost, unlock, shape, mark, traits, draw, tone }
}

pub const SHELF: [Good; GOODS] = [
    good("水", false, 100, 35, 0, Shape::Bottle, Mark::Drop, [0.8, 0.0, 0.0, 0.0, 0.9, 0.2], 0.0, (120, 196, 255)),
    good("お茶", false, 120, 50, 0, Shape::Bottle, Mark::Leaf, [0.6, 0.0, 0.0, 0.1, 1.0, 0.0], 0.0, (116, 206, 104)),
    good("ソーダ", false, 130, 55, 0, Shape::Can, Mark::Bubbles, [0.8, 0.0, 0.9, 0.0, 0.0, 0.1], 0.0, (64, 214, 196)),
    good("ホットコーヒー", true, 130, 55, 0, Shape::Short, Mark::Bean, [0.0, 0.7, 0.1, 1.0, 0.0, 0.0], 0.0, (196, 112, 62)),
    good("あつい茶", true, 120, 50, 1_500, Shape::Bottle, Mark::Leaf, [0.0, 0.9, 0.0, 0.1, 0.9, 0.0], 0.0, (222, 148, 48)),
    good("スポーツ", false, 150, 65, 2_500, Shape::Bottle, Mark::Bolt, [0.9, 0.0, 0.2, 0.0, 0.4, 0.9], 0.0, (92, 128, 255)),
    good("冷コーヒー", false, 140, 60, 4_000, Shape::Can, Mark::Bean, [0.7, 0.0, 0.1, 1.0, 0.1, 0.0], 0.0, (150, 128, 170)),
    good("ココア", true, 140, 60, 6_500, Shape::Short, Mark::Heart, [0.0, 0.8, 1.0, 0.0, 0.0, 0.1], 0.0, (240, 118, 128)),
    good("コーンスープ", true, 150, 65, 10_000, Shape::Short, Mark::Corn, [0.0, 1.0, 0.3, 0.0, 0.2, 0.7], 0.0, (250, 206, 78)),
    good("ビリビリ", false, 210, 95, 15_000, Shape::Can, Mark::Bolt, [0.5, 0.0, 0.5, 0.9, 0.0, 1.0], 0.0, (204, 240, 70)),
    good("おみくじ缶", true, 180, 100, 22_000, Shape::Short, Mark::Knot, [0.3, 0.3, 0.5, 0.3, 0.3, 0.3], 0.10, (238, 78, 70)),
    good("星ソーダ", false, 300, 150, 32_000, Shape::Can, Mark::Star, [0.5, 0.1, 0.8, 0.2, 0.0, 0.3], 0.25, (176, 122, 255)),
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
    pub price: u32,
    /// 並の日に通りかかる人数。
    pub crowd: f32,
    /// 客層の比。`FOLK` と同じ並び。
    pub mix: [f32; PEOPLE],
    /// 天気ごとの人出。`Sky` と同じ並び。
    pub by_sky: [f32; 5],
    pub weekend: f32,
    /// 標高や風で、ほかより温かい物が欲しくなるぶん。
    chill: f32,
}

pub const TOWN: [Place; PLACES] = [
    Place { name: "路地", price: 0, crowd: 26.0, mix: [4.0, 2.0, 2.0, 0.0, 0.0], by_sky: [1.0, 1.0, 0.8, 0.9, 0.8], weekend: 1.1, chill: 0.0 },
    Place { name: "学校", price: 3_500, crowd: 36.0, mix: [0.0, 8.0, 1.0, 0.0, 0.0], by_sky: [1.2, 1.0, 0.9, 1.0, 0.9], weekend: 0.25, chill: 0.0 },
    Place { name: "工事現場", price: 13_000, crowd: 40.0, mix: [0.0, 0.0, 1.0, 8.0, 0.0], by_sky: [1.3, 1.1, 0.15, 1.1, 0.4], weekend: 0.5, chill: 0.0 },
    Place { name: "駅前", price: 28_000, crowd: 50.0, mix: [1.0, 2.0, 7.0, 0.0, 2.0], by_sky: [1.0, 1.0, 1.2, 1.1, 0.9], weekend: 0.65, chill: 0.0 },
    Place { name: "浜辺", price: 50_000, crowd: 46.0, mix: [0.0, 4.0, 0.0, 0.0, 6.0], by_sky: [2.0, 1.0, 0.2, 0.35, 0.15], weekend: 1.6, chill: -0.2 },
    Place { name: "山の駅", price: 80_000, crowd: 44.0, mix: [4.0, 0.0, 0.0, 1.0, 6.0], by_sky: [1.1, 1.0, 0.4, 1.2, 1.7], weekend: 1.7, chill: 0.5 },
];

/// その客がその日にその飲み物を欲しがる強さ (気まぐれは含まない)。
pub fn craving(person: usize, place: usize, sky: Sky, item: usize) -> f32 {
    let (likes, traits) = (&FOLK[person].likes, &SHELF[item].traits);
    let (cool, warm) = sky.pull();
    let chill = TOWN[place].chill;
    let taste: f32 = likes.iter().zip(traits).map(|(l, t)| l * t).sum();
    taste + traits[0] * (cool - chill) + traits[1] * (warm + chill)
}
