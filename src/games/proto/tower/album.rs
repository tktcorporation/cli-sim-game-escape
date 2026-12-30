//! 自販機の塔 — 図鑑。したことがそのまま絵になって残り、稼ぎも少し増える。

use super::data::{Guest, FLOORS};
use super::logic::State;
use crate::games::proto::away::HOUR;

/// 図鑑の1枚が何のしるしか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// その階を開いた。
    Floor(usize),
    /// 1つの階に、この台数。
    Row(u32),
    /// 塔全体に、この台数。
    Tower(u32),
    Met(Guest),
    Meetings(u32),
    Taps(u32),
    Fests(u32),
    Crates(u32),
    /// 猫と祭りを重ねた。
    Fever,
    Away,
    Towns(u32),
}

pub const STICKERS: usize = 45;

pub fn mark(i: usize) -> Mark {
    const REST: [Mark; STICKERS - FLOORS] = [
        Mark::Met(Guest::Cat),
        Mark::Met(Guest::Balloon),
        Mark::Met(Guest::Fox),
        Mark::Met(Guest::Tanuki),
        Mark::Met(Guest::Whale),
        Mark::Met(Guest::Alien),
        Mark::Meetings(7),
        Mark::Meetings(30),
        Mark::Meetings(100),
        Mark::Row(10),
        Mark::Row(25),
        Mark::Row(50),
        Mark::Row(100),
        Mark::Row(200),
        Mark::Tower(30),
        Mark::Tower(100),
        Mark::Tower(250),
        Mark::Tower(500),
        Mark::Tower(1_000),
        Mark::Taps(30),
        Mark::Taps(300),
        Mark::Taps(3_000),
        Mark::Fests(1),
        Mark::Fests(12),
        Mark::Crates(1),
        Mark::Crates(15),
        Mark::Fever,
        Mark::Away,
        Mark::Towns(1),
        Mark::Towns(4),
    ];
    if i < FLOORS { Mark::Floor(i) } else { REST[i - FLOORS] }
}

pub fn earned(s: &State, i: usize) -> bool {
    let most = || s.count.iter().copied().max().unwrap_or(0);
    match mark(i) {
        Mark::Floor(k) => s.count[k] > 0,
        Mark::Row(n) => most() >= n,
        Mark::Tower(n) => s.machines() >= n,
        Mark::Met(g) => s.caught[g as usize] > 0,
        Mark::Meetings(n) => s.caught.iter().sum::<u32>() >= n,
        Mark::Taps(n) => s.taps >= n,
        Mark::Fests(n) => s.fests >= n,
        Mark::Crates(n) => s.crates >= n,
        Mark::Fever => s.rush.is_some() && s.fest > 0.0,
        Mark::Away => s.longest_away >= 6.0 * HOUR,
        Mark::Towns(n) => s.town >= n,
    }
}

/// 1段に並べる数と段の数。
pub const GRID: (usize, usize) = (5, 9);

/// 触れた所の1枚。
pub fn under(x: f32, y: f32) -> usize {
    let at = |v: f32, n: usize| ((v.clamp(0.0, 0.999)) * n as f32) as usize;
    at(y, GRID.1) * GRID.0 + at(x, GRID.0)
}

/// 貼れた1枚の題。
pub fn name(i: usize) -> String {
    use super::data::TOWER;
    match mark(i) {
        Mark::Floor(k) => format!("{}の階", TOWER[k].item),
        Mark::Row(n) => format!("1つの階に{n}台"),
        Mark::Tower(n) => format!("塔に{n}台"),
        Mark::Met(g) => ["招き猫", "風船の手紙", "狐の行列", "値切り狸", "空のくじら", "空の人"][g as usize].into(),
        Mark::Meetings(n) => format!("珍しい客 {n}回"),
        Mark::Taps(n) => format!("手売り {n}回"),
        Mark::Fests(n) => format!("祭り {n}回"),
        Mark::Crates(n) => format!("問屋の荷 {n}箱"),
        Mark::Fever => "猫と祭り".into(),
        Mark::Away => "長い留守番".into(),
        Mark::Towns(n) => format!("のれん分け {n}回"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_tower_owns_only_the_first_sticker_and_all_fit_the_page() {
        let s = State::new(1);
        assert_eq!((0..STICKERS).filter(|&i| earned(&s, i)).collect::<Vec<_>>(), [0]);
        assert_eq!(GRID.0 * GRID.1, STICKERS);
        assert_eq!((under(0.0, 0.0), under(1.0, 1.0)), (0, STICKERS - 1));
    }
}
