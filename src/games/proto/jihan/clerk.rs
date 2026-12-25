//! 自販機 — 代わりの店番。「2週間後」を試す時と、釣り合いを測る時に店を任せる。

use super::goods::{GOODS, PLACES, SHELF, TOWN};
use super::logic::{serve, Machine, Slot, State, SLOTS};

/// 見込みを立てる時に思い描く日の種。本番の客とは別の並びになる。
const GUESS: u32 = 0x5EED;
/// 仕入れのために手元へ残す額。
const RESERVE: u32 = 1_500;

fn gain(guests: &[super::logic::Guest], slots: [Slot; SLOTS]) -> f32 {
    serve(guests, &mut slots.clone()).iter().map(|v| v.got.map_or(0.0, |i| v.paid as f32 - SHELF[i].cost as f32)).sum()
}

/// その日の客に一番売れる並べ方を、棚を1つずつ決めて探す。
pub fn best_shelves(s: &State, place: usize, day: u32, known: &[bool; GOODS]) -> ([usize; SLOTS], f32) {
    let guests = s.guests(place, day, GUESS);
    let depth = s.machines[place].as_ref().map_or_else(|| Machine::default().depth(), Machine::depth);
    let mut slots = [Slot::default(); SLOTS];
    for i in 0..SLOTS {
        let score = |item: usize| {
            let mut trial = slots;
            trial[i] = Slot { item: Some(item), left: depth };
            gain(&guests, trial)
        };
        let item = (0..GOODS).filter(|&g| known[g]).max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap_or(0);
        slots[i] = Slot { item: Some(item), left: depth };
    }
    (slots.map(|x| x.item.unwrap_or(0)), gain(&guests, slots))
}

/// 棚を望みの並びにする。同じ缶が既に並ぶ棚はそのまま使い、入れ替えを減らす。
pub fn arrange(s: &mut State, place: usize, wanted: [usize; SLOTS]) {
    let mut wanted = wanted.map(Some);
    let now = s.machines[place].as_ref().map_or([Slot::default(); SLOTS], |m| m.slots);
    let mut plan = [None; SLOTS];
    for (slot, have) in now.iter().enumerate() {
        if let Some(w) = wanted.iter_mut().find(|w| w.is_some() && **w == have.item) {
            plan[slot] = w.take();
        }
    }
    let mut rest = wanted.into_iter().flatten();
    for (slot, item) in plan.iter().enumerate() {
        if let Some(item) = item.or_else(|| rest.next()) {
            s.place_can(place, slot, item);
        }
    }
}

/// 天気と縁日と昨日の客を見て、行く先と棚を決める。
pub fn tend(s: &mut State) {
    let mut plans: Vec<(usize, [usize; SLOTS], f32)> = (0..PLACES)
        .filter_map(|p| {
            let now = s.machines[p].as_ref()?.slots;
            let (shelves, best) = best_shelves(s, p, s.day, &s.known);
            Some((p, shelves, best - gain(&s.guests(p, s.day, GUESS), now)))
        })
        .collect();
    plans.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (place, shelves, _) in plans.into_iter().take(super::logic::TRIPS as usize) {
        arrange(s, place, shelves);
    }
}

/// 貯まった金で台か仕入れ先を増やす。安い方から順に手を付ける。
pub fn invest(s: &mut State) {
    loop {
        let place = (0..PLACES).filter(|&p| s.machines[p].is_none()).min_by_key(|&p| TOWN[p].price);
        let item = (0..GOODS).filter(|&g| !s.known[g]).min_by_key(|&g| SHELF[g].unlock);
        let done = match (place, item) {
            (Some(p), Some(g)) if TOWN[p].price < SHELF[g].unlock * 2 => s.money > TOWN[p].price + RESERVE && s.buy_place(p),
            (_, Some(g)) => s.money > SHELF[g].unlock + RESERVE && s.learn(g),
            (Some(p), None) => s.money > TOWN[p].price + RESERVE && s.buy_place(p),
            (None, None) => false,
        };
        if !done {
            return;
        }
    }
}

pub fn work(s: &mut State, days: u32) {
    for _ in 0..days {
        invest(s);
        tend(s);
        s.run_day();
    }
}
