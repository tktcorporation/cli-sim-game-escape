//! 深淵潜行のセーブ。潜っている途中から、そのまま続ける。

use serde::{Deserialize, Serialize};

use super::deep::Gear;
use super::logic::{Phase, State, LEAST_TURN, SLOTS};
use crate::games::proto::away::Clock;
use crate::games::proto::Rng;

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    coins: f64,
    /// (種類, 残りの秒数)。
    phase: (u8, f32),
    depth: f32,
    hp: f32,
    bag: f64,
    turn: f32,
    deepest: f32,
    found: [bool; 6],
    level: [u32; 6],
    body: u32,
    plan: Vec<usize>,
    worn: Vec<usize>,
    sunk: Option<(f32, f64)>,
    dive: u32,
    steered: bool,
    dives: u32,
    lost: u32,
    seed: u32,
    clock: Clock,
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let kit = |k: &[Gear]| k.iter().map(|&g| g as usize).collect();
    let save = Save {
        time: s.time,
        coins: s.coins,
        phase: match s.phase {
            Phase::Ready(t) => (0, t),
            Phase::Down => (1, 0.0),
            Phase::Up => (2, 0.0),
            Phase::Lost(t) => (3, t),
        },
        depth: s.depth,
        hp: s.hp,
        bag: s.bag,
        turn: s.turn,
        deepest: s.deepest,
        found: s.found,
        level: s.level,
        body: s.body,
        plan: kit(&s.plan),
        worn: kit(&s.worn),
        sunk: s.sunk,
        dive: s.seed,
        steered: s.steered,
        dives: s.dives,
        lost: s.lost,
        seed: s.rng.clone().roll(),
        clock,
    };
    serde_json::to_string(&save).ok()
}

pub fn decode(json: &str) -> Option<(State, Clock)> {
    let save: Save = serde_json::from_str(json).ok()?;
    let sane = [save.depth, save.hp, save.turn, save.deepest, save.phase.1].iter().all(|v| (0.0..1e5).contains(v)) || save.hp >= 1e5;
    let money = [save.coins, save.bag].iter().all(|v| v.is_finite() && *v >= 0.0) && save.sunk.is_none_or(|x| x.0.is_finite() && x.1.is_finite());
    if !sane || !money || !save.hp.is_finite() || save.level.iter().any(|&l| l > 2_000) || save.body > 500 {
        return None;
    }
    let kit = |k: &[usize]| -> Option<Vec<Gear>> {
        let mut out: Vec<Gear> = vec![];
        for g in k.iter().take(SLOTS) {
            let g = *Gear::ALL.get(*g)?;
            if !out.contains(&g) {
                out.push(g);
            }
        }
        Some(out)
    };
    let mut s = State::new(save.seed);
    s.rng = Rng::new(save.seed);
    s.time = save.time.clamp(0.0, 1e10);
    (s.coins, s.shown, s.bag) = (save.coins, save.coins, save.bag);
    s.phase = match save.phase {
        (0, t) => Phase::Ready(t.min(10.0)),
        (1, _) => Phase::Down,
        (2, _) => Phase::Up,
        (_, t) => Phase::Lost(t.min(10.0)),
    };
    (s.depth, s.hp) = (save.depth, save.hp);
    (s.turn, s.deepest) = (save.turn.max(LEAST_TURN), save.deepest);
    (s.found, s.level, s.body) = (save.found, save.level, save.body);
    (s.plan, s.worn) = (kit(&save.plan)?, kit(&save.worn)?);
    (s.sunk, s.seed, s.steered) = (save.sunk, save.dive, save.steered);
    (s.dives, s.lost) = (save.dives, save.lost);
    Some((s, save.clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dive_goes_on_from_where_it_was() {
        let mut s = State::new(9);
        s.away(3_000.0);
        s.sunk = Some((35.0, 12.0));
        let (mut back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.phase, back.depth, back.bag, back.coins), (s.phase, s.depth, s.bag, s.coins));
        assert_eq!((&back.plan, &back.worn, back.sunk, back.seed), (&s.plan, &s.worn, s.sunk, s.seed));
        back.away(600.0);
        assert!(back.coins > s.coins);
    }

    #[test]
    fn broken_saves_are_refused_instead_of_crashing() {
        let good = encode(&State::new(1), Clock::default()).unwrap();
        assert!(decode(&good).is_some());
        let bad = |from: &str, to: &str| {
            assert!(good.contains(from), "{from}");
            good.replacen(from, to, 1)
        };
        for json in [String::new(), "{}".into(), bad("\"depth\":0.0", "\"depth\":-4.0"), bad("\"plan\":[0,", "\"plan\":[9,"), bad("\"body\":0", "\"body\":90000")] {
            assert!(decode(&json).is_none(), "{json}");
        }
    }
}
