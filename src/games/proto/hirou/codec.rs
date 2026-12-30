//! 拾う剣のセーブ。戦いの途中は持ち越さず、同じ波の手前から始める。

use serde::{Deserialize, Serialize};

use super::data::*;
use super::logic::{Arm, State};
use crate::games::proto::away::Clock;

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    region: u32,
    wave: u32,
    dust: f64,
    level: [u32; 3],
    arms: [Option<(f64, usize)>; KINDS],
    mail: (f64, usize),
    held: usize,
    marks: [u32; MARKS],
    worn: Vec<usize>,
    eager: bool,
    beaten: f64,
    kills: u32,
    falls: u32,
    clock: Clock,
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let save = Save {
        time: s.time,
        region: s.region,
        wave: s.wave,
        dust: s.dust,
        level: s.level,
        arms: s.arms.map(|a| a.map(|a| (a.power, a.rarity))),
        mail: (s.mail.power, s.mail.rarity),
        held: s.held as usize,
        marks: s.marks,
        worn: s.worn.iter().map(|&m| m as usize).collect(),
        eager: s.eager,
        beaten: s.beaten,
        kills: s.kills,
        falls: s.falls,
        clock,
    };
    serde_json::to_string(&save).ok()
}

pub fn decode(json: &str, seed: u32) -> Option<(State, Clock)> {
    let v: Save = serde_json::from_str(json).ok()?;
    let arm = |(power, rarity): (f64, usize)| (power.is_finite() && power > 0.0 && rarity < RARITY.len()).then_some(Arm { power, rarity });
    let mut s = State::new(seed);
    s.arms = v.arms.map(|a| a.and_then(arm));
    s.arms[0] = s.arms[0].or(Some(Arm { power: 1.0, rarity: 0 }));
    s.mail = arm(v.mail)?;
    s.held = *Kind::ALL.get(v.held)?;
    s.arms[v.held]?;
    if v.wave == 0 || v.wave > WAVES || v.region > 400 || !v.dust.is_finite() || v.dust < 0.0 || !v.beaten.is_finite() {
        return None;
    }
    (s.time, s.region, s.wave, s.dust, s.level) = (v.time, v.region, v.wave, v.dust, v.level.map(|l| l.min(5_000)));
    (s.marks, s.eager, s.beaten, s.kills, s.falls) = (v.marks, v.eager, v.beaten, v.kills, v.falls);
    for m in v.worn.into_iter().filter_map(|i| Mark::ALL.get(i).copied()) {
        if s.marks[m as usize] > 0 && !s.worn.contains(&m) && s.worn.len() < s.sockets() {
            s.worn.push(m);
        }
    }
    s.hp = s.max_hp();
    Some((s, v.clock))
}
