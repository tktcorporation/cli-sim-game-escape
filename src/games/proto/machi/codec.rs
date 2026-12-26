//! ひろがる街のセーブ。

use serde::{Deserialize, Serialize};

use super::data::*;
use super::logic::{Guest, State, Wish, GUESTS, PATIENCE};
use crate::games::proto::away::Clock;

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    money: f64,
    found: u32,
    people: u32,
    open: Vec<bool>,
    /// 駒の番号。255 は空き地。
    ground: Vec<u8>,
    /// 待っている客 (願う性質, その性質で知られていた相性の数, 顔, 残り時間)。
    guests: Vec<(u8, u32, u32, f32)>,
    next_guest: f32,
    clock: Clock,
}

fn pack(g: &Guest) -> (u8, u32, u32, f32) {
    let Wish::New { with, knew } = g.wish;
    (with as u8, knew, g.face, g.stay)
}

fn unpack(&(with, knew, face, stay): &(u8, u32, u32, f32)) -> Option<Guest> {
    let wish = Wish::New { with: *Trait::ALL.get(with as usize)?, knew };
    Some(Guest { wish, face, stay: stay.min(PATIENCE) })
}

const EMPTY: u8 = 255;

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let ground = s.ground.iter().map(|k| k.map_or(EMPTY, |k| k as u8)).collect();
    let guests = s.guests.iter().map(pack).collect();
    serde_json::to_string(&Save { time: s.time, money: s.money, found: s.found, people: s.people, open: s.open.to_vec(), ground, guests, next_guest: s.next_guest, clock }).ok()
}

pub fn decode(json: &str, seed: u32) -> Option<(State, Clock)> {
    let v: Save = serde_json::from_str(json).ok()?;
    if v.open.len() != PLOTS || v.ground.len() != CELLS || !v.open[0] || !v.money.is_finite() || v.money < 0.0 || v.people > 100_000 || v.found >> LAWS.len() != 0 {
        return None;
    }
    let mut s = State::new(seed);
    s.open.copy_from_slice(&v.open);
    for (c, &n) in v.ground.iter().enumerate() {
        s.ground[c] = match n {
            EMPTY => None,
            n if s.is_open(c) => Some(*Kind::ALL.get(n as usize)?),
            _ => return None,
        };
    }
    (s.time, s.money, s.found, s.people) = (v.time, v.money, v.found, v.people);
    s.wide = s.opened() >= TOWN_PLOTS;
    s.next_guest = v.next_guest.clamp(0.0, 60.0);
    s.tally();
    s.guests = v.guests.iter().take(GUESTS).filter_map(unpack).collect();
    s.events.clear();
    Some((s, v.clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_town_comes_back_as_it_was_left() {
        let mut s = State::new(3);
        s.shift(7 * SIDE + 6, 7 * SIDE + 7);
        for _ in 0..13 {
            s.money = 1e9;
            let p = (0..PLOTS).find(|&p| s.for_sale(p)).unwrap();
            s.buy(p);
        }
        // 見つけ切ると客の願いがなくなるので、まだ見ぬ相性を残しておく。
        while s.reachable().len() > 2 {
            let Some((a, b)) = s.suggest(None) else { break };
            s.shift(a, b);
        }
        while s.guests.is_empty() && s.time < 900.0 {
            s.step(0.1);
        }
        assert!(!s.guests.is_empty());
        let (t, _) = decode(&encode(&s, Clock::default()).unwrap(), 9).unwrap();
        assert_eq!((t.found, t.wide, t.open, &t.ground, t.rate, &t.guests), (s.found, true, s.open, &s.ground, s.rate, &s.guests));
    }

    #[test]
    fn broken_saves_are_refused() {
        let good = encode(&State::new(1), Clock::default()).unwrap();
        for bad in ["", "{}", &good.replace("\"money\":0.0", "\"money\":-5.0"), &good.replace("\"found\":0", "\"found\":4000000000"), &good.replace("[true", "[false")] {
            assert!(decode(bad, 1).is_none(), "{bad}");
        }
    }
}
