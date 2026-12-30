//! 自販機の塔のセーブ。

use serde::{Deserialize, Serialize};

use super::data::{FLOORS, FRAMES, SIGNS};
use super::logic::{Crate, State};
use crate::games::proto::away::Clock;
use crate::games::proto::Rng;

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    money: f64,
    earned: f64,
    ever: f64,
    count: [u32; FLOORS],
    better: [usize; FLOORS],
    boost: [f64; FLOORS],
    cheap: [u32; FLOORS],
    /// 看板・手売り・鈴・額縁の段と、受け取った鈴の荷。
    levels: [usize; 4],
    lure: u32,
    /// 手売り・祭り・荷の回数。
    tally: [u32; 3],
    caught: [u32; 6],
    charge: f64,
    truck: f64,
    cargo: Option<[(u8, usize, f64); 3]>,
    next_visit: f64,
    stickers: u64,
    town: u32,
    noren: u32,
    perks: u8,
    longest_away: f64,
    seed: u32,
    clock: Clock,
}

fn pack(c: Crate) -> (u8, usize, f64) {
    match c {
        Crate::Boost(k, by) => (0, k, by),
        Crate::Cheap(k) => (1, k, 0.0),
        Crate::Cash => (2, 0, 0.0),
        Crate::Lure => (3, 0, 0.0),
    }
}

fn unpack((kind, k, by): (u8, usize, f64)) -> Option<Crate> {
    Some(match kind {
        0 if k < FLOORS && (0.0..100.0).contains(&by) => Crate::Boost(k, by),
        1 if k < FLOORS => Crate::Cheap(k),
        2 => Crate::Cash,
        3 => Crate::Lure,
        _ => return None,
    })
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let save = Save {
        time: s.time,
        money: s.money,
        earned: s.earned,
        ever: s.ever,
        count: s.count,
        better: s.better,
        boost: s.boost,
        cheap: s.cheap,
        levels: [s.signs, s.tap_level, s.baits, s.frames],
        lure: s.lure,
        tally: [s.taps, s.fests, s.crates],
        caught: s.caught,
        charge: s.charge,
        truck: s.truck,
        cargo: s.cargo.map(|c| c.map(pack)),
        next_visit: s.next_visit,
        stickers: s.stickers,
        town: s.town,
        noren: s.noren,
        perks: s.perks,
        longest_away: s.longest_away,
        seed: s.rng.clone().roll(),
        clock,
    };
    serde_json::to_string(&save).ok()
}

pub fn decode(json: &str) -> Option<(State, Clock)> {
    let v: Save = serde_json::from_str(json).ok()?;
    let sane = [v.time, v.money, v.earned, v.ever, v.charge, v.next_visit, v.longest_away].iter().all(|n| n.is_finite() && *n >= 0.0)
        && v.truck.is_finite()
        && v.count[0] > 0
        && v.count.iter().all(|&n| n < 3_000)
        && v.better.iter().all(|&n| n <= super::data::BETTER.len())
        && v.boost.iter().all(|b| (1.0..1e6).contains(b))
        && v.levels[0] <= SIGNS.len()
        && v.levels[1..].iter().all(|&n| n <= FRAMES.len());
    if !sane {
        return None;
    }
    let mut s = State::new(v.seed);
    s.rng = Rng::new(v.seed);
    (s.time, s.money, s.earned, s.ever) = (v.time, v.money, v.earned, v.ever);
    (s.count, s.better, s.boost, s.cheap) = (v.count, v.better, v.boost, v.cheap);
    [s.signs, s.tap_level, s.baits, s.frames] = v.levels;
    [s.taps, s.fests, s.crates] = v.tally;
    (s.lure, s.caught, s.charge, s.truck, s.next_visit) = (v.lure, v.caught, v.charge.min(1.0), v.truck, v.next_visit);
    s.cargo = match v.cargo {
        Some([a, b, c]) => Some([unpack(a)?, unpack(b)?, unpack(c)?]),
        None => None,
    };
    (s.stickers, s.town, s.noren, s.perks, s.longest_away) = (v.stickers, v.town, v.noren, v.perks, v.longest_away);
    Some((s, v.clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tower_is_rebuilt_exactly_with_its_waiting_truck() {
        let mut s = State::new(5);
        s.money = 1e9;
        (0..5).for_each(|k| _ = s.buy(k, 20));
        s.away(40_000.0);
        assert!(s.cargo.is_some() && s.charge == 1.0);
        let (mut back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.count, back.money, back.cargo, back.charge), (s.count, s.money, s.cargo, s.charge));
        assert_eq!((back.calm_rate(), back.stickers), (s.calm_rate(), s.stickers));
        assert!(back.take(0));
    }

    #[test]
    fn broken_saves_are_refused_instead_of_crashing() {
        let good = encode(&State::new(1), Clock::default()).unwrap();
        assert!(decode(&good).is_some());
        for (from, to) in [("\"count\":[1,", "\"count\":[0,"), ("\"count\":[1,", "\"count\":[90000,"), ("\"better\":[0,", "\"better\":[99,"), ("\"money\":0.0", "\"money\":-5.0"), ("\"levels\":[0,0,", "\"levels\":[0,50,")] {
            assert!(good.contains(from), "{from}");
            assert!(decode(&good.replacen(from, to, 1)).is_none(), "{to}");
        }
    }
}
