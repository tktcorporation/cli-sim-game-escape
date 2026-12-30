//! 自販機 — セーブの形。

use serde::{Deserialize, Serialize};

use super::goods::{GOODS, PEOPLE, PLACES};
use super::logic::{Machine, Slot, State, Truck, View, BORED_MAX, MAX_DEPTH, MAX_TRUCKS, WISHES, WISH_REST};
use crate::games::proto::away::Clock;

/// 壊れたセーブを読んでも計算が終わる範囲。遊んでいて届く値ではない。
const MAX_TIME: f64 = 1e9;
const MAX_MONEY: u64 = 1_000_000_000_000_000_000;
const MAX_TOWN: u32 = 999;
const MAX_LOVE: f32 = 1e12;
/// 何も入れていない棚の印。
const NOTHING: usize = 99;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    slots: Vec<(usize, u32)>,
    love: f32,
    wishes: Vec<(usize, usize)>,
    stale: Vec<f32>,
    rest: Option<f32>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    time: f64,
    money: u64,
    town: u32,
    known: Vec<bool>,
    machines: Vec<Option<Kept>>,
    trucks: usize,
    seed: u32,
    lucky: bool,
    clock: Clock,
}

pub fn encode(s: &State, clock: Clock) -> Option<String> {
    let keep = |m: &Machine| Kept {
        slots: m.slots.iter().map(|x| (x.item.unwrap_or(NOTHING), x.left)).collect(),
        love: m.love,
        wishes: m.wishes.clone(),
        stale: m.stale.to_vec(),
        rest: Some(m.rest),
    };
    serde_json::to_string(&SaveData {
        time: s.time,
        money: s.money,
        town: s.town,
        known: s.known.to_vec(),
        machines: s.machines.iter().map(|m| m.as_ref().map(keep)).collect(),
        trucks: s.trucks.len(),
        seed: s.seed,
        lucky: s.lucky,
        clock,
    })
    .ok()
}

pub fn decode(json: &str) -> Option<(State, Clock)> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::settle(data.seed, data.town.min(MAX_TOWN));
    (s.time, s.money) = (data.time.clamp(0.0, MAX_TIME), data.money.min(MAX_MONEY));
    s.lucky = data.lucky;
    for (i, known) in data.known.into_iter().enumerate().take(GOODS) {
        s.known[i] |= known && s.place().goods.contains(&i);
    }
    for (i, kept) in data.machines.into_iter().enumerate().take(PLACES) {
        let Some(kept) = kept.filter(|_| s.place().sites.contains(&i)) else { continue };
        let mut m = Machine::default();
        m.love = kept.love.clamp(0.0, MAX_LOVE);
        for (slot, (item, left)) in m.slots.iter_mut().zip(kept.slots) {
            if item < GOODS && s.known[item] {
                *slot = Slot { item: Some(item), left: left.min(MAX_DEPTH) };
            }
        }
        m.wishes = kept.wishes.into_iter().filter(|w| w.0 < PEOPLE && s.place().goods.contains(&w.1)).take(WISHES).collect();
        for (mine, worn) in m.stale.iter_mut().zip(kept.stale) {
            *mine = worn.clamp(0.0, BORED_MAX);
        }
        m.rest = kept.rest.unwrap_or(WISH_REST).clamp(0.0, WISH_REST);
        s.machines[i] = Some(m);
    }
    let home = s.trucks[0];
    s.trucks = (0..data.trucks.clamp(1, MAX_TRUCKS)).map(|k| Truck { t: home.t + k as f32 * 7.0, ..home }).collect();
    if s.owned() > 1 {
        s.view = View::Town;
    }
    s.warm_up();
    Some((s, data.clock))
}

#[cfg(test)]
mod tests {
    use super::super::clerk;
    use super::*;
    use crate::games::proto::Touch;

    #[test]
    fn the_town_survives_closing_the_page() {
        let mut s = State::settle(9, 1);
        clerk::work(&mut s, 2);
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.time, back.money, back.town, back.known, back.trucks.len()), (s.time, s.money, s.town, s.known, s.trucks.len()));
        for (a, b) in back.machines.iter().zip(&s.machines) {
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                assert_eq!((a.slots, a.love, &a.wishes, a.stale, a.rest), (b.slots, b.love, &b.wishes, b.stale, b.rest));
            }
        }
        assert_eq!(back.air(), s.air(), "天気の続きも同じ");
    }

    #[test]
    fn a_broken_save_neither_hangs_nor_panics() {
        for json in [
            r#"{"time":1e300,"money":18446744073709551615,"town":4294967295,"trucks":99}"#,
            r#"{"time":-5,"machines":[{"slots":[[99,99]],"love":1e300,"wishes":[[9,99]],"stale":[1e30],"rest":-3}],"known":[true]}"#,
            "{}",
        ] {
            let (mut s, _) = decode(json).unwrap();
            s.away(3_600.0);
            s.step(Touch::default());
            assert!(decode(&encode(&s, Clock::default()).unwrap()).is_some(), "保存し直しても読める");
        }
        assert!(decode("ぼろぼろ").is_none());
    }

    #[test]
    fn a_shelf_never_holds_a_can_that_is_not_stocked_yet() {
        let json = r#"{"town":1,"known":[true],"machines":[null,null,null,null,null,{"slots":[[4,3],[12,0],[99,0],[2,5]]}]}"#;
        let (s, _) = decode(json).unwrap();
        let items = s.machines[5].as_ref().unwrap().slots.map(|x| x.item);
        assert_eq!(items, [Some(4), None, None, None, None, None]);
    }
}
