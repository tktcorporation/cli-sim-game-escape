//! 西へ、コンビニ — セーブ。

use serde::{Deserialize, Serialize};

use super::data::*;
use super::logic::State;
use crate::games::proto::away::Clock;

#[derive(Serialize, Deserialize)]
struct Save {
    money: f64,
    here: usize,
    /// 街ごとの (出店の回数, 棚の商品の番号, 売れ行きの棒)。255 は空の棚。
    shops: Vec<(u32, Vec<u8>, Vec<f32>)>,
    clock: Clock,
}

const EMPTY: u8 = 255;

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let shops = s.shops.iter().map(|p| (p.branches, p.shelf.iter().map(|g| g.map_or(EMPTY, |g| g as u8)).collect(), p.heat.to_vec())).collect();
    serde_json::to_string(&Save { money: s.money, here: s.here, shops, clock }).ok()
}

pub fn decode(json: &str, seed: u32) -> Option<(State, Clock)> {
    let v: Save = serde_json::from_str(json).ok()?;
    if !v.money.is_finite() || v.money < 0.0 || v.shops.is_empty() || v.shops.len() > CITIES.len() || v.here >= v.shops.len() {
        return None;
    }
    let mut s = State::new(seed);
    s.shops = vec![s.shops[0].clone(); v.shops.len()];
    for (city, (branches, shelf, heat)) in v.shops.iter().enumerate() {
        if !(1..=10_000).contains(branches) {
            return None;
        }
        (s.here, s.shops[city].branches) = (city, *branches);
        for (i, &n) in shelf.iter().take(SLOTS).enumerate() {
            if let Some(&g) = Good::ALL.get(n as usize) {
                s.put(i, g);
            }
        }
        for (to, from) in s.shops[city].heat.iter_mut().zip(heat) {
            *to = if from.is_finite() { from.clamp(0.0, 1e4) } else { 0.0 };
        }
    }
    (s.money, s.here) = (v.money, v.here);
    Some((s, v.clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_comes_back_as_it_was_left() {
        let mut s = State::new(1);
        s.put(1, Good::Tea);
        s.money = 1e6;
        s.branch();
        s.advance();
        s.put(0, Good::Shumai);
        s.serve(Good::Shumai);
        let (t, _) = decode(&encode(&s, Clock::default()).unwrap(), 9).unwrap();
        assert_eq!((t.money, t.here, t.rate()), (s.money, s.here, s.rate()));
        assert!(t.shops.iter().zip(&s.shops).all(|(a, b)| a.shelf == b.shelf && a.heat == b.heat));
    }

    #[test]
    fn broken_saves_are_refused() {
        let good = encode(&State::new(1), Clock::default()).unwrap();
        for bad in ["", "{}", &good.replace("\"money\":0.0", "\"money\":-1.0"), &good.replace("\"here\":0", "\"here\":3"), &good.replace("[[1,", "[[0,")] {
            assert!(decode(bad, 1).is_none(), "{bad}");
        }
    }
}
