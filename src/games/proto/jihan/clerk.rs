//! 自販機 — 代わりの店番。「3日後」を試す時と、釣り合いを測る時に店を任せる。

use super::goods::{GOODS, PLACES};
use super::logic::{Buy, Haul, Slot, State, LONG_SKY, SLOTS};

/// 見込みを立てる時に思い描く日の種。本番の客とは別の並びになる。
const GUESS: u32 = 0x5EED;
/// 1日に店を覗く時刻の間隔 (時間)。朝・昼・夜と寝る前。
pub const VISITS: [f64; 4] = [8.0, 5.0, 6.0, 5.0];

/// これから `skies` 回ぶんの空の下での、並びの儲けの見込み。
fn worth(s: &State, site: usize, skies: u32, slots: [Slot; SLOTS]) -> f64 {
    let now = s.now();
    (now..now + skies).map(|i| s.trade(site, i, i as f64 * LONG_SKY, 300.0, GUESS, &mut slots.clone()).earned).sum()
}

/// その間に一番売れる並べ方を、棚を1つずつ決めて探す。
pub fn best_shelves(s: &State, site: usize, skies: u32) -> [usize; SLOTS] {
    let mut slots = [Slot::default(); SLOTS];
    for i in 0..SLOTS {
        let score = |item: usize| {
            let mut trial = slots;
            trial[i] = Slot { item: Some(item), left: 1 };
            worth(s, site, skies, trial)
        };
        let item = (0..GOODS).filter(|&g| s.known[g]).map(|g| (g, score(g))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |x| x.0);
        slots[i] = Slot { item: Some(item), left: 1 };
    }
    slots.map(|x| x.item.unwrap_or(0))
}

/// 棚を望みの並びにする。同じ缶が既に並ぶ棚はそのまま使い、入れ替えを減らす。
pub fn arrange(s: &mut State, site: usize, wanted: [usize; SLOTS]) -> u32 {
    let mut wanted = wanted.map(Some);
    let now = s.machines[site].as_ref().map_or([Slot::default(); SLOTS], |m| m.slots);
    let mut keep = [false; SLOTS];
    for (slot, have) in now.iter().enumerate() {
        if let Some(w) = wanted.iter_mut().find(|w| w.is_some() && **w == have.item) {
            (*w, keep[slot]) = (None, true);
        }
    }
    let mut rest = wanted.into_iter().flatten();
    (0..SLOTS).filter(|&k| !keep[k]).filter(|&k| rest.next().is_some_and(|item| s.put(site, k, item))).count() as u32
}

/// 予報を読んで、次に覗くまでの間に一番売れる棚へ直す。
pub fn tend(s: &mut State, skies: u32) {
    for site in (0..PLACES).filter(|&p| s.machines[p].is_some()).collect::<Vec<_>>() {
        let shelves = best_shelves(s, site, skies);
        arrange(s, site, shelves);
    }
}

/// 貯まった金で、買える中の一番安い物から増やす。
pub fn invest(s: &mut State) -> bool {
    let mut any = false;
    while let Some(b) = s.next_buys().into_iter().flatten().min_by_key(|&b| s.price(b)).filter(|&b| s.affords(b)) {
        any |= s.buy(b);
        if let Buy::Site(p) = b {
            let shelves = best_shelves(s, p, 1);
            arrange(s, p, shelves);
        }
    }
    any
}

/// 1日4回覗く人のつもりで、`days` 日ぶん店を任せる。
pub fn work(s: &mut State, days: u32) {
    let mut all: Option<Haul> = None;
    for hours in (0..days).flat_map(|_| VISITS) {
        invest(s);
        tend(s, 2);
        s.away(hours * 3_600.0);
        let Some(h) = s.haul else { continue };
        let sum = all.get_or_insert(Haul { by: [0; PLACES], secs: 0.0, age: 0 });
        sum.secs += h.secs;
        sum.by.iter_mut().zip(h.by).for_each(|(a, b)| *a += b);
    }
    s.haul = all;
}
