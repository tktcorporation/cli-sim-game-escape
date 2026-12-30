//! 西へ、コンビニ — 遊びの芯 (純粋なロジック)。
//!
//! 決めるのは、限られた棚に何を並べるかだけ。客は欲しい物を思い浮かべて来て、
//! あれば買い、なければ帰る。貯まったお金で店を増やし、次の街へ進む。街の棚は
//! 1つで、その街の全部の店が同じ棚で売る。

use super::data::*;
use crate::games::proto::Rng;

/// 欲しい物がなかった客が、もう1つ別の物を探す割合。
const SECOND: f32 = 0.4;
/// 客の来る間隔 (人/秒)。店が増えるほど、店先もにぎわう。
const CALM: f32 = 0.55;
const BUSY: f32 = 1.25;
const BUSY_AT: f32 = 30.0;
/// 同じ街で店を増やすたびに上がる値段。
const GROWTH: f64 = 1.21;
/// 売れ行きの棒が、客1人でどれだけ動くか。
const HEED: f32 = 0.045;

#[derive(Clone, Debug)]
pub struct Shop {
    /// 出店した回数。店の数は `City::unit` 倍になる。
    pub branches: u32,
    pub shelf: [Option<Good>; SLOTS],
    /// 商品ごとの、客が欲しがった額のならし。棚にある物もない物も同じ物差しで比べる。
    pub heat: [f32; Good::ALL.len()],
}

impl Shop {
    fn new() -> Self {
        Self { branches: 1, shelf: [None; SLOTS], heat: [0.0; Good::ALL.len()] }
    }

    pub fn gifts(&self) -> usize {
        GIFTS.iter().filter(|g| self.branches >= g.0).count()
    }

    pub fn slots(&self) -> usize {
        FIRST_SLOTS + GIFTS[..self.gifts()].iter().filter(|g| g.1 == Gift::Slot).count()
    }

    pub fn has(&self, g: Good) -> bool {
        self.shelf.contains(&Some(g))
    }

    /// 1秒に来る客の数。
    pub fn pace(&self) -> f32 {
        CALM + (BUSY - CALM) * (self.branches as f32 / BUSY_AT).min(1.0)
    }
}

/// 棚の前に立った客。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    /// 初めに欲しかった物。
    pub want: Good,
    pub got: Option<Good>,
}

/// 留守の間の稼ぎ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haul {
    pub secs: f64,
    pub coins: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub money: f64,
    pub shops: Vec<Shop>,
    /// いま見ている街。
    pub here: usize,
    pub haul: Option<Haul>,
    pub rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        Self { money: 0.0, shops: vec![Shop::new()], here: 0, haul: None, rng: Rng::new(seed) }
    }

    pub fn shop(&self) -> &Shop {
        &self.shops[self.here]
    }

    /// その街で選べる商品。
    pub fn known(&self, city: usize) -> &'static [(Good, f32)] {
        let more = GIFTS[..self.shops[city].gifts()].iter().filter(|g| g.1 == Gift::Good).count();
        &CITIES[city].goods[..(FIRST_GOODS + more).min(CITIES[city].goods.len())]
    }

    /// 次に届く物と、あと何回の出店か。
    pub fn next_gift(&self, city: usize) -> Option<(Gift, u32)> {
        let at = self.shops[city].branches;
        GIFTS.iter().find(|g| g.0 > at && (g.1 == Gift::Slot || self.known(city).len() < CITIES[city].goods.len())).map(|g| (g.1, g.0 - at))
    }

    pub fn stores(&self, city: usize) -> u32 {
        self.shops.get(city).map_or(0, |s| s.branches * CITIES[city].unit)
    }

    pub fn all_stores(&self) -> u32 {
        (0..self.shops.len()).map(|c| self.stores(c)).sum()
    }

    // ── 棚 ─────────────────────────────────────────────

    /// 棚へ置く。もう並んでいる物なら場所を入れ替える。
    pub fn put(&mut self, slot: usize, good: Good) -> bool {
        let known = self.known(self.here).iter().any(|k| k.0 == good);
        let shop = &mut self.shops[self.here];
        if slot >= shop.slots() || !known || shop.shelf[slot] == Some(good) {
            return false;
        }
        if let Some(old) = shop.shelf.iter().position(|s| *s == Some(good)) {
            shop.shelf[old] = shop.shelf[slot];
        }
        shop.shelf[slot] = Some(good);
        true
    }

    pub fn take(&mut self, slot: usize) -> Option<Good> {
        self.shops[self.here].shelf[slot].take()
    }

    pub fn free_slot(&self) -> Option<usize> {
        let shop = self.shop();
        (0..shop.slots()).find(|&i| shop.shelf[i].is_none())
    }

    // ── 客 ─────────────────────────────────────────────

    /// 次の客が思い浮かべる物。
    pub fn wish(&mut self) -> Good {
        let known = self.known(self.here);
        let mut at = self.rng.unit() * known.iter().map(|k| k.1).sum::<f32>();
        for &(g, w) in known {
            at -= w;
            if at < 0.0 {
                return g;
            }
        }
        known[0].0
    }

    /// 棚の前に着いた客。買った分のお金は `pay` で受け取る。
    pub fn serve(&mut self, want: Good) -> Visit {
        self.heed(want);
        if self.shop().has(want) {
            return Visit { want, got: Some(want) };
        }
        let got = (self.rng.unit() < SECOND).then(|| self.wish()).filter(|&g| self.shop().has(g));
        Visit { want, got }
    }

    fn heed(&mut self, want: Good) {
        let heat = &mut self.shops[self.here].heat;
        heat.iter_mut().for_each(|h| *h *= 1.0 - HEED);
        heat[want as usize] += want.price() as f32 * HEED;
    }

    /// 街じゅうの店で、同じ物が同じだけ売れる。
    pub fn pay(&mut self, city: usize, good: Good) -> f64 {
        let coins = good.price() as f64 * self.stores(city) as f64;
        self.money += coins;
        coins
    }

    /// 街の1秒あたりの稼ぎの見込み。
    pub fn rate_of(&self, city: usize) -> f64 {
        let (shop, known) = (&self.shops[city], self.known(city));
        let all: f32 = known.iter().map(|k| k.1).sum();
        let (mut hit, mut coins) = (0.0, 0.0);
        for &(g, w) in known.iter().filter(|k| shop.has(k.0)) {
            hit += w / all;
            coins += w / all * g.price() as f32;
        }
        (coins * (1.0 + SECOND * (1.0 - hit)) * shop.pace()) as f64 * self.stores(city) as f64
    }

    pub fn rate(&self) -> f64 {
        (0..self.shops.len()).map(|c| self.rate_of(c)).sum()
    }

    /// 見ていない街の稼ぎ。見ている街は、目の前の客が払う。
    pub fn step(&mut self, dt: f64) {
        let away: f64 = (0..self.shops.len()).filter(|&c| c != self.here).map(|c| self.rate_of(c)).sum();
        self.money += away * dt;
    }

    pub fn away(&mut self, secs: f64) {
        let coins = self.rate() * secs;
        self.money += coins;
        self.haul = (coins >= 1.0).then_some(Haul { secs, coins });
    }

    // ── 出店 ───────────────────────────────────────────

    pub fn branch_cost(&self, city: usize) -> f64 {
        (CITIES[city].cost * GROWTH.powi(self.shops[city].branches as i32 - 1)).round()
    }

    pub fn branch(&mut self) -> bool {
        let cost = self.branch_cost(self.here);
        if self.money < cost {
            return false;
        }
        self.money -= cost;
        self.shops[self.here].branches += 1;
        true
    }

    /// 次に進める街。
    pub fn frontier(&self) -> Option<usize> {
        (self.shops.len() < CITIES.len()).then_some(self.shops.len())
    }

    pub fn advance(&mut self) -> bool {
        let Some(next) = self.frontier().filter(|&n| self.money >= CITIES[n].entry) else { return false };
        self.money -= CITIES[next].entry;
        self.shops.push(Shop::new());
        self.here = next;
        true
    }

    pub fn visit(&mut self, city: usize) -> bool {
        let ok = city < self.shops.len() && city != self.here;
        if ok {
            self.here = city;
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 棚に並べられる中で、一番稼げる並び。
    fn best(s: &State, city: usize) -> Vec<Good> {
        let mut k = s.known(city).to_vec();
        k.sort_by(|a, b| (b.1 * b.0.price() as f32).total_cmp(&(a.1 * a.0.price() as f32)));
        k.into_iter().take(s.shops[city].slots()).map(|k| k.0).collect()
    }

    #[test]
    fn only_things_on_the_shelf_sell_and_an_empty_shelf_earns_nothing() {
        let mut s = State::new(1);
        assert_eq!(s.rate(), 0.0);
        assert_eq!(s.serve(Good::Coffee).got, None);
        assert!(s.put(0, Good::Coffee));
        assert_eq!(s.serve(Good::Coffee).got, Some(Good::Coffee));
        assert!(s.rate() > 0.0);
        assert!(!s.put(1, Good::Bento), "まだ届いていない商品は置けない");
        assert!(!s.put(FIRST_SLOTS, Good::Tea), "まだない棚には置けない");
    }

    #[test]
    fn moving_a_good_swaps_the_two_shelves() {
        let mut s = State::new(1);
        s.put(0, Good::Coffee);
        s.put(1, Good::Tea);
        s.put(0, Good::Tea);
        assert_eq!(&s.shop().shelf[..2], &[Some(Good::Tea), Some(Good::Coffee)]);
    }

    #[test]
    fn the_shown_rate_matches_what_guests_really_pay() {
        let mut s = State::new(5);
        for (i, g) in [Good::Onigiri, Good::Tea, Good::Coffee].into_iter().enumerate() {
            s.put(i, g);
        }
        let n = 60_000;
        let paid: f64 = (0..n)
            .map(|_| {
                let want = s.wish();
                s.serve(want).got.map_or(0.0, |g| g.price() as f64)
            })
            .sum();
        let shown = s.rate() / s.shop().pace() as f64;
        assert!((paid / n as f64 / shown - 1.0).abs() < 0.03, "{} {shown}", paid / n as f64);
    }

    #[test]
    fn the_bars_find_the_goods_that_earn_most() {
        let mut s = State::new(3);
        s.shops[0].branches = 40;
        let mut hits = 0;
        for _ in 0..40 {
            for _ in 0..60 {
                let w = s.wish();
                s.serve(w);
            }
            let top = s.known(0).iter().map(|k| k.0).max_by(|a, b| s.shop().heat[*a as usize].total_cmp(&s.shop().heat[*b as usize])).unwrap();
            hits += u32::from(best(&s, 0)[..3].contains(&top));
        }
        assert!(hits >= 30, "{hits}/40");
    }

    /// 街が替わったら選び直す理由がある: 前の街の一番良い棚は、次の街ではひどく負ける。
    #[test]
    fn a_shelf_that_wins_in_one_city_loses_in_the_next() {
        let mut s = State::new(1);
        for (next, city) in CITIES.iter().enumerate().skip(1) {
            s.money = 1e12;
            s.advance();
            for shop in &mut s.shops {
                shop.branches = 16;
            }
            let old = best(&s, next - 1);
            let fill = |s: &mut State, goods: &[Good]| {
                s.shops[next].shelf = [None; SLOTS];
                for (i, &g) in goods.iter().enumerate() {
                    s.put(i, g);
                }
                s.rate_of(next)
            };
            let good = best(&s, next);
            let (copied, chosen) = (fill(&mut s, &old), fill(&mut s, &good));
            assert!(copied < chosen * 0.62, "{}: 写し{copied} 選び直し{chosen}", city.name);
        }
    }

    #[test]
    fn being_away_earns_what_watching_earns() {
        let mut s = State::new(1);
        s.put(0, Good::Onigiri);
        let rate = s.rate();
        s.away(3600.0);
        assert!((s.money - rate * 3600.0).abs() < 1.0);
    }
}
