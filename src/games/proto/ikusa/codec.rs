//! いくさ絵巻のセーブ。戦の途中は持ち越さず、同じ戦の始めから。

use serde::{Deserialize, Serialize};

use super::data::*;
use super::logic::State;
use crate::games::proto::away::Clock;

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    rice: f64,
    count: [u32; KINDS],
    realm: u32,
    battle: u32,
    lost: u32,
    kills: u32,
    clock: Clock,
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let save = Save { time: s.time, rice: s.rice, count: s.count, realm: s.realm, battle: s.battle, lost: s.lost, kills: s.kills, clock };
    serde_json::to_string(&save).ok()
}

pub fn decode(json: &str, seed: u32) -> Option<(State, Clock)> {
    let v: Save = serde_json::from_str(json).ok()?;
    if v.battle >= BATTLES || v.realm > 200 || !v.rice.is_finite() || v.rice < 0.0 || v.count.iter().any(|&n| n > 2_000) {
        return None;
    }
    let mut s = State::new(seed);
    (s.time, s.rice, s.count, s.realm, s.battle, s.lost, s.kills) = (v.time, v.rice, v.count, v.realm, v.battle, v.lost, v.kills);
    (0..s.allies()).for_each(|k| s.count[k] = s.count[k].max(1));
    Some((s, v.clock))
}
