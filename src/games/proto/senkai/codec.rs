//! 千回目の勇者のセーブ。今の一生は持ち越さず、生まれ変わっても残る物だけを保つ。

use serde::{Deserialize, Serialize};

use super::logic::State;
use crate::games::proto::away::Clock;

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    souls: f64,
    lives: u32,
    lessons: u32,
    world: u32,
    perm: [u32; 3],
    best: f32,
    harvest: f64,
    clock: Clock,
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    // 途中の一生でためた魂は、閉じても失わせない。
    let save = Save { time: s.time, souls: s.souls + s.pot, lives: s.lives, lessons: s.lessons, world: s.world, perm: s.perm, best: s.best, harvest: s.harvest, clock };
    serde_json::to_string(&save).ok()
}

pub fn decode(json: &str, seed: u32) -> Option<(State, Clock)> {
    let v: Save = serde_json::from_str(json).ok()?;
    let sane = |n: f64| n.is_finite() && n >= 0.0;
    if v.world > 300 || v.perm[2] > 12 || v.perm[0].max(v.perm[1]) > 4_000 || !sane(v.souls) || !sane(v.harvest) || !sane(v.best as f64) {
        return None;
    }
    let mut s = State::new(seed);
    (s.time, s.souls, s.lives, s.lessons, s.world) = (v.time, v.souls, v.lives, v.lessons, v.world);
    (s.perm, s.best, s.harvest) = (v.perm, v.best, v.harvest);
    s.be_born();
    Some((s, v.clock))
}
