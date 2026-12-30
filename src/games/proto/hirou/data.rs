//! 拾う剣 — 武器・印・土地・魔物の表。

use crate::dot_field::Rgb;

pub const KINDS: usize = 6;

/// 武器の種類。持ち替えると、振り方も届く相手も変わる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sword,
    Spear,
    Bow,
    Hammer,
    Twin,
    Staff,
}

impl Kind {
    pub const ALL: [Kind; KINDS] = [Kind::Sword, Kind::Spear, Kind::Bow, Kind::Hammer, Kind::Twin, Kind::Staff];

    pub fn name(self) -> &'static str {
        ["剣", "槍", "弓", "槌", "双", "杖"][self as usize]
    }

    /// 1回振る間隔 (秒) と、1発の重さ、届く距離。
    pub fn swing(self) -> (f32, f64, f32) {
        match self {
            Kind::Sword => (0.50, 1.0, 26.0),
            Kind::Spear => (0.72, 1.05, 46.0),
            Kind::Bow => (0.30, 0.62, 90.0),
            Kind::Hammer => (1.25, 2.1, 36.0),
            Kind::Twin => (0.17, 0.50, 22.0),
            Kind::Staff => (0.95, 1.05, 80.0),
        }
    }

    /// 相手の体つきとの相性。どの組み合わせも少しは通り、選び間違えても止まらない。
    pub fn against(self, body: Body) -> f64 {
        match (self, body) {
            (Kind::Bow, Body::Fly) => 2.2,
            (Kind::Staff, Body::Fly) => 1.5,
            (Kind::Hammer, Body::Fly) => 0.3,
            (_, Body::Fly) => 0.5,
            (Kind::Hammer, Body::Shell) => 2.4,
            (Kind::Staff, Body::Shell) => 1.0,
            (_, Body::Shell) => 0.35,
            (Kind::Twin, Body::Big) => 1.7,
            (Kind::Staff, Body::Big) => 0.8,
            _ => 1.0,
        }
    }
}

/// 相手の体つき。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// 小さくて群れる。
    Swarm,
    Walk,
    Fly,
    Shell,
    Big,
}

pub const MARKS: usize = 12;

/// 印。身に付けると、戦いに技が1つ増える。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Burst,
    Bolt,
    Blood,
    Blade,
    Frost,
    Shadow,
    Flame,
    Star,
    Gold,
    Storm,
    Venom,
    Haste,
}

impl Mark {
    pub const ALL: [Mark; MARKS] = [
        Mark::Burst,
        Mark::Bolt,
        Mark::Blood,
        Mark::Blade,
        Mark::Frost,
        Mark::Shadow,
        Mark::Flame,
        Mark::Star,
        Mark::Gold,
        Mark::Storm,
        Mark::Venom,
        Mark::Haste,
    ];

    pub fn name(self) -> &'static str {
        ["爆", "雷", "血", "刃", "氷", "影", "炎", "星", "金", "嵐", "毒", "迅"][self as usize]
    }

    /// 拾った時に出す、何が起きるかのひとこと。
    pub fn hint(self) -> &'static str {
        [
            "倒すと爆ぜる",
            "6回目に稲妻",
            "倒すと癒える",
            "刃がまわる",
            "凍えて遅くなる",
            "影がまねる",
            "足元が燃える",
            "星が落ちる",
            "かけらが増える",
            "竜巻が走る",
            "じわじわ削る",
            "倒すほど速く",
        ][self as usize]
    }

    pub fn tone(self) -> Rgb {
        [
            [1.0, 0.56, 0.26],
            [0.66, 0.82, 1.0],
            [1.0, 0.32, 0.38],
            [0.84, 0.90, 0.96],
            [0.44, 0.88, 1.0],
            [0.66, 0.48, 0.96],
            [1.0, 0.42, 0.20],
            [1.0, 0.92, 0.56],
            [1.0, 0.78, 0.28],
            [0.56, 0.96, 0.78],
            [0.62, 0.94, 0.34],
            [1.0, 0.62, 0.86],
        ][self as usize]
    }
}

/// 珍しさ。上がるほど武器の光り方と技が派手になる。
pub const RARITY: [(&str, f64, Rgb); 5] = [
    ("", 1.0, [0.78, 0.76, 0.72]),
    ("良", 1.5, [0.46, 0.92, 0.52]),
    ("稀", 2.3, [0.42, 0.66, 1.0]),
    ("伝", 3.8, [0.78, 0.48, 1.0]),
    ("神", 7.0, [1.0, 0.72, 0.28]),
];

pub struct Land {
    pub name: &'static str,
    /// 出てくる体つき。何度か書いた物ほどよく出る。
    pub foes: &'static [Body],
    pub tone: Rgb,
    pub boss: Body,
    /// 主を倒すと手に入る武器と印。
    pub kind: Option<Kind>,
    pub mark: Mark,
}

const fn land(name: &'static str, foes: &'static [Body], tone: Rgb, boss: Body, kind: Option<Kind>, mark: Mark) -> Land {
    Land { name, foes, tone, boss, kind, mark }
}

pub const LANDS: [Land; 8] = [
    land("夜の草原", &[Body::Walk, Body::Swarm], [0.50, 0.86, 0.46], Body::Walk, Some(Kind::Bow), Mark::Bolt),
    land("こうもりの森", &[Body::Fly, Body::Fly, Body::Swarm], [0.72, 0.52, 0.94], Body::Fly, Some(Kind::Hammer), Mark::Blade),
    land("甲虫の洞", &[Body::Shell, Body::Shell, Body::Swarm], [0.46, 0.78, 0.90], Body::Shell, Some(Kind::Twin), Mark::Shadow),
    land("巨人の砂丘", &[Body::Big, Body::Walk], [0.98, 0.76, 0.42], Body::Big, Some(Kind::Staff), Mark::Star),
    land("氷の海", &[Body::Fly, Body::Shell, Body::Walk], [0.58, 0.88, 1.0], Body::Shell, None, Mark::Frost),
    land("火の山", &[Body::Swarm, Body::Swarm, Body::Big], [1.0, 0.46, 0.30], Body::Big, None, Mark::Flame),
    land("空の城", &[Body::Fly, Body::Shell, Body::Big], [0.96, 0.90, 0.62], Body::Fly, None, Mark::Storm),
    land("月の裏", &[Body::Swarm, Body::Fly, Body::Shell, Body::Big], [0.90, 0.50, 0.92], Body::Big, None, Mark::Haste),
];

/// 主までの波の数。
pub const WAVES: u32 = 8;

pub fn land_of(region: u32) -> &'static Land {
    &LANDS[region as usize % LANDS.len()]
}

/// 印を付けられる数。主を倒した数で増える。
pub fn sockets(region: u32) -> usize {
    match region {
        0 => 1,
        1..=2 => 2,
        3..=4 => 3,
        5..=7 => 4,
        _ => 5,
    }
}
