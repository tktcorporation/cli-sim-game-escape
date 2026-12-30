//! 深淵の決まりごと。どの深さに何が棲み、どの装備が何に効くか。

use crate::dot_field::{rgb, Rgb};

/// 棲む物が入れ替わる深さの間隔 (m)。
pub const ZONE: f32 = 70.0;
/// 出会いの間隔 (m)。
pub const GAP: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beast {
    Fish,
    Jelly,
    Angler,
    Squid,
}

impl Beast {
    pub fn at(depth: f32) -> Self {
        const ORDER: [Beast; 8] = [Beast::Fish, Beast::Jelly, Beast::Angler, Beast::Squid, Beast::Jelly, Beast::Fish, Beast::Squid, Beast::Angler];
        ORDER[(depth.max(0.0) / ZONE) as usize % ORDER.len()]
    }

    /// 身を守る装備。
    pub fn counter(self) -> Gear {
        [Gear::Spear, Gear::Suit, Gear::Lamp, Gear::Shell][self as usize]
    }

    pub fn color(self) -> Rgb {
        [rgb(150, 206, 226), rgb(246, 132, 220), rgb(255, 214, 110), rgb(236, 96, 84)][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Spear,
    Suit,
    Lamp,
    Shell,
    Fin,
    Net,
}

impl Gear {
    pub const ALL: [Gear; 6] = [Gear::Spear, Gear::Suit, Gear::Lamp, Gear::Shell, Gear::Fin, Gear::Net];

    pub fn name(self) -> &'static str {
        ["銛", "衣", "灯", "殻", "鰭", "網"][self as usize]
    }

    /// 沈んでいる深さ (m)。0 は最初から持っている。
    pub fn lies_at(self) -> f32 {
        [0.0, 82.0, 152.0, 222.0, 32.0, 0.0][self as usize]
    }

    /// 防ぐ相手。鰭と網は、速さと稼ぎに効く。
    pub fn guards(self) -> Option<Beast> {
        [Beast::Fish, Beast::Jelly, Beast::Angler, Beast::Squid].into_iter().find(|b| b.counter() == self)
    }

    pub fn color(self) -> Rgb {
        match self.guards() {
            Some(b) => b.color(),
            None if self == Gear::Fin => rgb(120, 230, 190),
            None => rgb(255, 190, 92),
        }
    }
}
