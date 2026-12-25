//! 星環のセーブ。点ごとの傷まで残す。傷を捨てると、開き直すたびに治って、
//! 大きい星がいつまでも割れない。

use serde::{Deserialize, Serialize};

use super::logic::{Gun, State, MAX_TIER, SOCKETS};
use super::planet::{Dot, Kind, Planet, Seed, RADII};
use super::sky::{Sky, Star};
use crate::games::kit::away::Clock;
use crate::games::kit::Rng;

#[derive(Serialize, Deserialize)]
struct Body {
    kind: usize,
    size: usize,
    tier: u32,
    seed: u32,
    /// 芯に残っている割合。
    core: f64,
    /// 点ごとの残りの割合 (f32 のビットを16進で `DIGITS` 桁、0 は欠けた点)。削り始めていない星は空。
    left: String,
}

#[derive(Serialize, Deserialize)]
struct Save {
    time: f64,
    coins: f64,
    planet: Body,
    next: Vec<Body>,
    picked: usize,
    /// 狙っている点。無ければ芯。
    aim: Option<(f32, f32)>,
    /// 光線は true。
    guns: Vec<bool>,
    power: u32,
    /// 種類と大きさごとの、割った星の数。
    sky: [[u64; 3]; 4],
    /// 夜空に描く新しい星 (種類, 大きさ)。
    recent: Vec<(usize, usize)>,
    aimed: bool,
    seed: u32,
    clock: Clock,
}

/// 1点の桁数。丸めずに残す。丸めると、1回の訪問で付いた浅い傷が消え、硬い星が割れなくなる。
const DIGITS: usize = 8;

fn pack(p: &Planet, dug: bool) -> Body {
    let rest = |i: usize| match p.dots[i] {
        Dot::Empty => 0,
        // 残っている点は、欠けた点に化けさせない。
        _ => (p.hp[i] / p.of.toughness(p.dots[i])).clamp(f32::MIN_POSITIVE, 1.0).to_bits(),
    };
    let left = if dug { (0..p.dots.len()).map(|i| format!("{:0DIGITS$x}", rest(i))).collect() } else { String::new() };
    Body { kind: p.of.kind as usize, size: p.of.size, tier: p.of.tier, seed: p.of.seed, core: p.core / p.core_max, left }
}

fn unpack(b: &Body) -> Option<Planet> {
    let kind = *Kind::ALL.get(b.kind)?;
    if b.size >= RADII.len() || b.tier > MAX_TIER {
        return None;
    }
    let mut p = Planet::new(Seed { kind, size: b.size, tier: b.tier, seed: b.seed });
    p.core = p.core_max * if b.core.is_finite() { b.core.clamp(f64::MIN_POSITIVE, 1.0) } else { 1.0 };
    let rest = b.left.as_bytes().chunks(DIGITS).map(|c| std::str::from_utf8(c).ok().and_then(|c| u32::from_str_radix(c, 16).ok()).map_or(1.0, f32::from_bits));
    for (i, v) in rest.enumerate().take(p.dots.len()) {
        match p.dots[i] {
            Dot::Empty | Dot::Core => {}
            _ if v == 0.0 => p.dots[i] = Dot::Empty,
            // 壊れた値は無傷とみなす。
            _ => p.hp[i] *= if v > 0.0 && v <= 1.0 { v } else { 1.0 },
        }
    }
    Some(p)
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let save = Save {
        time: s.time,
        coins: s.coins,
        planet: pack(&s.planet, true),
        next: s.next.iter().map(|p| pack(p, false)).collect(),
        picked: s.picked,
        aim: s.aim,
        guns: s.guns.iter().map(|&g| g == Gun::Beam).collect(),
        power: s.power,
        sky: s.stars.tally(),
        recent: s.stars.recent().map(|(_, x)| (x.kind as usize, x.size)).collect(),
        aimed: s.aimed,
        seed: s.planet.of.seed ^ s.stars.len() as u32,
        clock,
    };
    serde_json::to_string(&save).ok()
}

pub fn decode(json: &str) -> Option<(State, Clock)> {
    let save: Save = serde_json::from_str(json).ok()?;
    let next: Vec<Planet> = save.next.iter().enumerate().filter_map(|(k, b)| unpack(b).filter(|p| p.of.size == k)).collect();
    let guns: Vec<Gun> = save.guns.iter().take(SOCKETS).map(|&b| if b { Gun::Beam } else { Gun::Bomb }).collect();
    if guns.is_empty() {
        return None;
    }
    let mut s = State::with(unpack(&save.planet)?, next.try_into().ok()?, guns, Rng::new(save.seed));
    s.time = if save.time.is_finite() { save.time.clamp(0.0, 1e10) } else { 0.0 };
    s.coins = if save.coins.is_finite() { save.coins.max(0.0) } else { 0.0 };
    s.shown = s.coins;
    s.picked = save.picked.min(2);
    s.aim = save.aim.filter(|a| a.0.hypot(a.1) <= s.planet.radius as f32);
    s.power = save.power.min(1_000);
    let recent = save.recent.iter().filter_map(|&(k, size)| Some(Star { kind: *Kind::ALL.get(k)?, size: size.min(2) })).collect();
    s.stars = Sky::restore(save.sky, recent);
    s.aimed = save.aimed;
    Some((s, save.clock))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::kit::Touch;

    #[test]
    fn a_half_dug_planet_comes_back_in_the_same_shape() {
        let mut s = State::new(9);
        s.guns = vec![Gun::Beam, Gun::Bomb];
        (0..60 * 20).for_each(|_| s.step(Touch::default()));
        s.stars.add(Star { kind: Kind::Iron, size: 2 });
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!(back.planet.dots, s.planet.dots);
        assert!((back.planet.core - s.planet.core).abs() < s.planet.core_max * 1e-9);
        assert_eq!((back.guns.clone(), back.stars.clone(), back.coins), (s.guns.clone(), s.stars.clone(), s.coins));
        assert_eq!(back.next.iter().map(|p| p.of).collect::<Vec<_>>(), s.next.iter().map(|p| p.of).collect::<Vec<_>>());
    }

    /// 留守のたびに開き直しても、ずっと開いていた時と同じように割れる。
    /// 1分では点の30分の1も削れない硬い星でも、傷が積もっていく。
    #[test]
    fn a_big_planet_still_breaks_when_every_absence_ends_in_a_reload() {
        let minutes = |reload: bool, tier: u32, guns: usize, power: u32| {
            let mut s = State::new(9);
            (s.guns, s.power, s.picked) = (vec![Gun::Bomb; guns], power, 2);
            s.planet = Planet::new(Seed { tier, ..s.next[2].of });
            let mut visits = 0;
            while s.stars.is_empty() && visits < 1_500 {
                s.away(60.0);
                if reload {
                    s = decode(&encode(&s, Clock::default()).unwrap()).unwrap().0;
                }
                visits += 1;
            }
            visits as f32
        };
        for (tier, guns, power) in [(0, 3, 6), (40, 8, 27)] {
            let (open, closed) = (minutes(false, tier, guns, power), minutes(true, tier, guns, power));
            assert!(closed < open * 1.1, "硬さ{tier}: 開いたまま{open}分 / 毎回閉じる{closed}分");
        }
    }

    /// あとひと息の星が、開き直すたびに少し戻って、いつまでも残ることがない。
    #[test]
    fn the_last_sliver_of_health_survives_a_reload() {
        let mut s = State::new(9);
        s.planet = Planet::new(Seed { tier: 100, ..s.next[2].of });
        s.planet.core = s.planet.core_max * 1e-9;
        let i = s.planet.dots.iter().position(|&d| d == Dot::Crust).unwrap();
        s.planet.hp[i] *= 1e-9;
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert!((back.planet.core / s.planet.core - 1.0).abs() < 1e-6);
        assert!((back.planet.hp[i] / s.planet.hp[i] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn broken_saves_are_refused_instead_of_crashing() {
        let good = encode(&State::new(1), Clock::default()).unwrap();
        assert!(decode(&good).is_some());
        let bad = |from: &str, to: &str| {
            assert!(good.contains(from), "{from}");
            good.replacen(from, to, 1)
        };
        for json in [String::new(), "{}".into(), bad("\"kind\":0", "\"kind\":9"), bad("\"size\":0", "\"size\":7"), bad("\"tier\":0", "\"tier\":4000"), bad("\"guns\":[true]", "\"guns\":[]")] {
            assert!(decode(&json).is_none(), "{json}");
        }
    }
}
