//! 星獣 — 12体の獣。姿と役どころ。

use crate::dot_field::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hue {
    Red,
    Blue,
    Green,
}

impl Hue {
    pub const ALL: [Hue; 3] = [Hue::Red, Hue::Blue, Hue::Green];

    pub fn name(self) -> &'static str {
        ["赤", "青", "緑"][self as usize]
    }

    pub fn color(self) -> Rgb {
        [[1.0, 0.45, 0.32], [0.40, 0.70, 1.0], [0.46, 0.95, 0.52]][self as usize]
    }

    /// 赤は緑に、緑は青に、青は赤に強い。
    pub fn beats(self, other: Hue) -> bool {
        matches!((self, other), (Hue::Red, Hue::Green) | (Hue::Green, Hue::Blue) | (Hue::Blue, Hue::Red))
    }

    pub fn weakness(self) -> Hue {
        Hue::ALL.into_iter().find(|h| h.beats(self)).unwrap_or(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Fang,
    Shield,
    Heal,
}

impl Role {
    pub fn name(self) -> &'static str {
        ["牙", "盾", "癒"][self as usize]
    }
}

pub struct Beast {
    pub name: &'static str,
    pub hue: Hue,
    pub role: Role,
    /// 珍しさ 1〜3。
    pub rarity: u8,
    art: [&'static str; H as usize],
}

pub const W: i32 = 14;
pub const H: i32 = 12;
pub const COUNT: usize = 12;

/// 絵の1点。`.` は空き。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    None,
    Body,
    Dark,
    Light,
    Eye,
    Shine,
}

impl Beast {
    fn raw(&self, x: i32, y: i32) -> Ink {
        if !(0..W).contains(&x) || !(0..H).contains(&y) {
            return Ink::None;
        }
        match self.art[y as usize].as_bytes()[x as usize] {
            b'a' => Ink::Body,
            b'b' => Ink::Dark,
            b'c' => Ink::Light,
            b'e' => Ink::Eye,
            b'w' => Ink::Shine,
            _ => Ink::None,
        }
    }

    /// `level` 回だけ2倍に引き伸ばした絵の1点。斜めの線は角を埋めて滑らかにする。
    pub fn ink(&self, level: u32, x: i32, y: i32) -> Ink {
        if level == 0 {
            return self.raw(x, y);
        }
        let (px, py) = (x.div_euclid(2), y.div_euclid(2));
        let at = |dx, dy| self.ink(level - 1, px + dx, py + dy);
        let here = at(0, 0);
        let (sx, sy) = (if x.rem_euclid(2) == 0 { -1 } else { 1 }, if y.rem_euclid(2) == 0 { -1 } else { 1 });
        let (side, up) = (at(sx, 0), at(0, sy));
        if here != Ink::Eye && side == up && side != at(-sx, 0) && up != at(0, -sy) && side != Ink::Eye {
            side
        } else {
            here
        }
    }
}

pub const BEASTS: [Beast; COUNT] = [
    Beast {
        name: "狐",
        hue: Hue::Red,
        role: Role::Fang,
        rarity: 1,
        art: [
            "..........a.a.",
            "..........aaa.",
            "cc.......aaea.",
            "caa......aaaac",
            ".aaa.aaaaaacc.",
            ".aaaaaaaaaac..",
            "..aaaaaaaaaa..",
            "...aaaaaaaaa..",
            "....aabb.aab..",
            "....a.b..a.b..",
            "....a.b..a.b..",
            "....b.b..b.b..",
        ],
    },
    Beast {
        name: "熊",
        hue: Hue::Red,
        role: Role::Shield,
        rarity: 1,
        art: [
            "..........a.a.",
            ".........aaaaa",
            "...aaaaaaaaea.",
            "..aaaaaaaaaacc",
            ".aaaaaaaaaaacb",
            ".aaaaaaaaaaaa.",
            "aaaaaaaaaaaa..",
            "aaaaaaaaaaab..",
            "aaabaaaaaaab..",
            "aaab.bbaaaab..",
            "aaab.bb.aaab..",
            "cccb.bb.cccb..",
        ],
    },
    Beast {
        name: "獅子",
        hue: Hue::Red,
        role: Role::Fang,
        rarity: 2,
        art: [
            ".......wwww...",
            "......wwaaww..",
            "a....wwaaaaww.",
            "w....wwaeaacw.",
            "a....wwaaaacc.",
            "aa.aaawwaaww..",
            ".aaaaaawwww...",
            "..aaaaaaaaa...",
            "..aaaaaaaaa...",
            "..aa.bb.aab...",
            "..aa.bb.aab...",
            "..cc.cc.ccc...",
        ],
    },
    Beast {
        name: "鳳凰",
        hue: Hue::Red,
        role: Role::Heal,
        rarity: 3,
        art: [
            ".w....ww....w.",
            ".aw...cc...wa.",
            ".aaw.ceec.waa.",
            ".aaaw.ww.waaa.",
            ".aaaawccwaaaa.",
            "..aaaaccaaaa..",
            "...aaaccaaa...",
            "....aaccaa....",
            ".....acca.....",
            "....wa..aw....",
            "...wa.ww.aw...",
            "..w...ww...w..",
        ],
    },
    Beast {
        name: "狼",
        hue: Hue::Blue,
        role: Role::Fang,
        rarity: 1,
        art: [
            "..........a...",
            ".........aaa..",
            "a.......aaeaa.",
            "aa.....aaaaacc",
            ".aa..aaaaaaab.",
            ".aaaaaaaaac...",
            "..aaaaaaacc...",
            "..aaaaaaaac...",
            "..aaabb.aab...",
            ".aa..b..a.b...",
            ".a...b..a.b...",
            ".b...bb.bb.b..",
        ],
    },
    Beast {
        name: "兎",
        hue: Hue::Blue,
        role: Role::Heal,
        rarity: 1,
        art: [
            "......a..a....",
            "......ac.ac...",
            "......ac.ac...",
            "......aaaaa...",
            ".....aaaeaac..",
            ".....aaaaaaw..",
            "..aaaaaaaaa...",
            ".aaaaaaaaa....",
            "caaaaaaaac....",
            "caaaaaaaac....",
            ".aaabb.aab....",
            ".cccb..ccb....",
        ],
    },
    Beast {
        name: "鯨",
        hue: Hue::Blue,
        role: Role::Shield,
        rarity: 2,
        art: [
            ".......w.w....",
            "........w.....",
            "a.......w.....",
            "aa...aaaaaaa..",
            ".aa.aaaaaaaaa.",
            ".aaaaaaaaaaaaa",
            "aaaaaaaaaaeaaa",
            "a..aaaaaaaaaac",
            "...acacacacac.",
            "....ccccccccc.",
            "......bb......",
            ".......bb.....",
        ],
    },
    Beast {
        name: "竜",
        hue: Hue::Blue,
        role: Role::Fang,
        rarity: 3,
        art: [
            "..b......w.w..",
            ".bbb.....aaa..",
            "bbabb...aaeaa.",
            "bbaabb..aaaaac",
            ".bbaabbaaa.cw.",
            "...bbaaaaa....",
            "....aaaaac....",
            "a...aaaacc....",
            "aa.aaaaacc....",
            ".aaaaaaac.....",
            "..aaabb.aa....",
            "....ww..ww....",
        ],
    },
    Beast {
        name: "梟",
        hue: Hue::Green,
        role: Role::Fang,
        rarity: 1,
        art: [
            "..a........a..",
            "..aaaaaaaaaa..",
            "..aaccaaccaa..",
            "..acecccceca..",
            "..aaccwwccaa..",
            ".aaaaawwaaaaa.",
            ".abaaccccaaba.",
            ".abbaccccabba.",
            ".abbaccccabba.",
            "..bbaccccabb..",
            "...baaaaaab...",
            "....ww..ww....",
        ],
    },
    Beast {
        name: "亀",
        hue: Hue::Green,
        role: Role::Shield,
        rarity: 1,
        art: [
            "..............",
            "....bbbbb.....",
            "...bcbcbcb....",
            "..bbbcbcbbb...",
            ".bcbcbbbcbcb..",
            ".bbcbcbcbcbbaa",
            "bbbbbbbbbbbaea",
            "aaaaaaaaaaaaaa",
            ".aaaaaaaaaaac.",
            "..aa.....aa...",
            "..aa.....aa...",
            "..cc.....cc...",
        ],
    },
    Beast {
        name: "鹿",
        hue: Hue::Green,
        role: Role::Heal,
        rarity: 2,
        art: [
            ".......w..w...",
            ".......ww.w.w.",
            "........www...",
            ".........aa...",
            ".........aeaa.",
            ".........aaac.",
            ".aaaaaaaaaa...",
            "caaaaaaaaaa...",
            ".aaaaaaaac....",
            "..aa.bb.ab....",
            "..a..b..a.b...",
            "..b..b..b.b...",
        ],
    },
    Beast {
        name: "麒麟",
        hue: Hue::Green,
        role: Role::Fang,
        rarity: 3,
        art: [
            "..........w...",
            ".......ww.w...",
            "......wwaaa...",
            "w....wwaaea...",
            "ww...waaaaac..",
            ".ww.waaaa.....",
            "..aaaaaaa.....",
            "..acacacaa....",
            "..aacacaaa....",
            "..aa.bb.aa....",
            "..a..b..a.b...",
            ".w..w..w..w...",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_fills_its_frame_and_each_color_has_all_three_roles() {
        for b in &BEASTS {
            assert!(b.art.iter().all(|r| r.len() == W as usize), "{} の幅がずれている", b.name);
            assert!(b.art.iter().any(|r| r.contains('e')), "{} に目が無い", b.name);
        }
        for hue in Hue::ALL {
            for role in [Role::Fang, Role::Shield, Role::Heal] {
                assert!(BEASTS.iter().any(|b| b.hue == hue && b.role == role));
            }
        }
    }
}
