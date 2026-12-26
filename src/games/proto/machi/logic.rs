//! ひろがる街 — 状態と規則 (純粋関数)。
//!
//! 稼ぎは「駒の値 × 2^(その駒に起きている相性の種類)」の合計。同じ相性を並べる
//! より、1つの駒の四方で違う相性を起こす方が効くので、並べ方に正解の深さが出る。

use super::data::*;
use crate::games::proto::Rng;

/// 1つの駒に3種の相性が重なると「満開」。2つの性質を持つ駒は、その先まで伸びる。
pub const BLOOM: u32 = 3;
pub const MOST: u32 = 5;
/// 新しい相性を1つ見つけるごとの、街全体の伸び。
const FOUND: f64 = 1.2;
/// 画面が引いた後の、稼ぎの桁上がり。
const WIDER: f64 = 5.0;
/// 住人1人ぶんの伸び。
const NEIGHBOR: f64 = 0.02;
/// 客が次に来るまで (秒) と、同時に待つ人数。
const VISIT: (f32, f32) = (26.0, 44.0);
pub const GUESTS: usize = 3;
/// 客が来始める相性の数。並べる・見つける・買うを一通り覚えてから、願いを持ち込む。
const WELCOME: u32 = 5;
/// 街の土地の値段。先へ行くほど、一度に開く広さも増える。
const FIRST_PRICE: f64 = 12.0;
const TOWN_GROWTH: f64 = 2.6;
const WIDE_PRICE: f64 = 350_000.0;
const WIDE_GROWTH: f64 = 1.85;

/// 客が見たがっている物。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    /// `with` の性質を持つ、まだ見ぬ相性。来た時は `knew` 通り知られていた。
    New { with: Trait, knew: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guest {
    pub wish: Wish,
    pub face: u32,
    /// あと何秒待つか。今の街ではかなわない願いが、席をふさぎ続けないように。
    pub stay: f32,
}

/// 客が待つ時間 (秒)。
pub const PATIENCE: f32 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// 初めての相性。起きた2マスつき。
    Found { law: usize, at: (usize, usize) },
    /// 知っている相性が新しく起きた。
    Linked { law: usize, at: (usize, usize) },
    Bloomed { at: usize },
    /// 近いのに触れていない。まだ見ぬ相性がここにある。
    Near { a: usize, b: usize },
    Opened { plot: usize },
    Widened,
    Arrived,
    Granted { face: u32, coins: f64 },
}

/// 隣り合う2マスの間で起きている相性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub a: usize,
    pub b: usize,
    pub law: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haul {
    pub secs: f64,
    pub coins: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub open: [bool; PLOTS],
    pub ground: Vec<Option<Kind>>,
    /// 土地を開いただけで相性が見つかると、当てた手応えが無くなるため。
    pub money: f64,
    pub time: f64,
    /// 見つけた相性 (ビット)。
    pub found: u32,
    pub wide: bool,
    pub people: u32,
    pub guests: Vec<Guest>,
    pub next_guest: f32,
    pub links: Vec<Link>,
    /// マスごとの相性の種類の数。
    pub pips: Vec<u32>,
    pub rate: f64,
    pub haul: Option<Haul>,
    pub events: Vec<Event>,
    pub rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            open: [false; PLOTS],
            ground: vec![None; CELLS],
            money: 0.0,
            time: 0.0,
            found: 0,
            wide: false,
            people: 0,
            guests: vec![],
            next_guest: 12.0,
            links: vec![],
            pips: vec![0; CELLS],
            rate: 0.0,
            haul: None,
            events: vec![],
            rng: Rng::new(seed),
        };
        s.reveal(0);
        s.tally();
        s.events.clear();
        s
    }

    pub fn is_open(&self, cell: usize) -> bool {
        plot(cell).is_some_and(|p| self.open[p])
    }

    pub fn knows(&self, law: usize) -> bool {
        self.found >> law & 1 == 1
    }

    pub fn found_count(&self) -> u32 {
        self.found.count_ones()
    }

    fn reveal(&mut self, p: usize) {
        self.open[p] = true;
        for c in (0..CELLS).filter(|&c| plot(c) == Some(p)) {
            self.ground[c] = piece(c);
        }
    }

    // ── 並べる ─────────────────────────────────────────

    /// 指でつかめる物か。
    pub fn movable(&self, cell: usize) -> bool {
        self.ground[cell].is_some_and(|k| !k.rooted())
    }

    pub fn can_drop(&self, from: usize, to: usize) -> bool {
        from != to && self.movable(from) && self.is_open(to) && (self.ground[to].is_none() || self.movable(to))
    }

    /// 駒を動かす。先客がいれば入れ替わる。
    pub fn shift(&mut self, from: usize, to: usize) -> bool {
        if !self.can_drop(from, to) {
            return false;
        }
        self.ground.swap(from, to);
        self.tally();
        self.whisper(to);
        true
    }

    /// 置いた駒と響き合えるのに、1歩だけ離れている相手を知らせる。
    fn whisper(&mut self, at: usize) {
        let mine = self.ground[at].map_or(&[][..], |k| k.traits());
        let near: Vec<Event> = (0..CELLS)
            .filter(|&c| steps(at, c) == 2)
            .filter(|&c| self.ground[c].is_some_and(|k| k.traits().iter().any(|&t| mine.iter().any(|&m| law_of(m, t).is_some_and(|l| !self.knows(l))))))
            .map(|c| Event::Near { a: at, b: c })
            .collect();
        self.events.extend(near);
    }

    /// 相性と稼ぎを数え直す。新しく起きた物は `events` に残る。
    pub fn tally(&mut self) {
        let old = std::mem::take(&mut self.links);
        let was = std::mem::replace(&mut self.pips, vec![0; CELLS]);
        for a in 0..CELLS {
            let Some(ka) = self.ground[a] else { continue };
            for b in beside(a).filter(|&b| b > a) {
                let Some(kb) = self.ground[b] else { continue };
                for (&ta, &tb) in ka.traits().iter().flat_map(|x| kb.traits().iter().map(move |y| (x, y))) {
                    let Some(law) = law_of(ta, tb) else { continue };
                    let link = Link { a, b, law };
                    if !self.links.contains(&link) {
                        self.links.push(link);
                    }
                }
            }
        }
        for c in 0..CELLS {
            let laws = self.links.iter().filter(|l| l.a == c || l.b == c).fold(0u32, |m, l| m | 1 << l.law);
            self.pips[c] = laws.count_ones().min(MOST);
        }
        for l in self.links.clone() {
            if !self.knows(l.law) {
                self.found |= 1 << l.law;
                self.events.push(Event::Found { law: l.law, at: (l.a, l.b) });
            } else if !old.contains(&l) {
                self.events.push(Event::Linked { law: l.law, at: (l.a, l.b) });
            }
        }
        for c in (0..CELLS).filter(|&c| self.pips[c] >= BLOOM && was[c] < BLOOM) {
            self.events.push(Event::Bloomed { at: c });
        }
        self.refresh_rate();
        self.grant();
    }

    pub fn earns(&self, cell: usize) -> f64 {
        self.ground[cell].map_or(0.0, |k| k.worth() * 2f64.powi(self.pips[cell] as i32))
    }

    fn refresh_rate(&mut self) {
        let land: f64 = (0..CELLS).map(|c| self.earns(c)).sum();
        self.rate = land * FOUND.powi(self.found_count() as i32) * (1.0 + NEIGHBOR * self.people as f64) * if self.wide { WIDER } else { 1.0 };
    }

    // ── 広げる ─────────────────────────────────────────

    pub fn opened(&self) -> usize {
        self.open.iter().filter(|&&o| o).count()
    }

    /// 次に開く土地の値段。どの土地も同じなので、選ぶ理由は値段でなく中身になる。
    pub fn price(&self) -> f64 {
        let n = self.opened() as i32;
        if n < TOWN_PLOTS as i32 {
            FIRST_PRICE * TOWN_GROWTH.powi(n - 1)
        } else {
            WIDE_PRICE * WIDE_GROWTH.powi(n - TOWN_PLOTS as i32)
        }
    }

    /// 今買える土地。出だしは、覚えることが1つずつ増えるように、見せる数を絞る。
    pub fn for_sale(&self, p: usize) -> bool {
        if self.open[p] || (p >= TOWN_PLOTS && !self.wide) {
            return false;
        }
        if self.opened() <= LESSONS.len() {
            let shown = if self.found == 0 { 0 } else { self.opened().min(2) };
            return LESSONS.iter().filter(|&&l| !self.open[l]).take(shown).any(|&l| l == p);
        }
        let near = |p: usize| !self.open[p] && (0..CELLS).filter(|&c| plot(c) == Some(p)).any(|c| beside(c).any(|n| self.is_open(n)));
        if !self.wide {
            return near(p);
        }
        // 街の外は、方角ごとに1つ、その方角へ踏み出したら2つまで。値札の壁にせず、
        // どちらへ伸ばすかを選ばせる。
        let side = |p: usize| (0..CELLS).find(|&c| plot(c) == Some(p)).map(biome);
        let shown = if (TOWN_PLOTS..PLOTS).any(|q| self.open[q] && side(q) == side(p)) { 2 } else { 1 };
        near(p) && (TOWN_PLOTS..p).filter(|&q| side(q) == side(p) && near(q)).count() < shown
    }

    pub fn buy(&mut self, p: usize) -> bool {
        let price = self.price();
        if p >= PLOTS || !self.for_sale(p) || self.money < price {
            return false;
        }
        self.money -= price;
        self.reveal(p);
        self.events.push(Event::Opened { plot: p });
        if !self.wide && self.opened() == TOWN_PLOTS {
            self.wide = true;
            self.events.push(Event::Widened);
        }
        self.tally();
        true
    }

    // ── 客 ─────────────────────────────────────────────

    pub fn count_links(&self, law: usize) -> u32 {
        self.links.iter().filter(|l| l.law == law).count() as u32
    }

    /// その性質の、見つけた相性の数。
    fn known_with(&self, t: Trait) -> u32 {
        (0..LAWS.len()).filter(|&l| self.knows(l) && (LAWS[l].pair.0 == t || LAWS[l].pair.1 == t)).count() as u32
    }

    #[cfg(test)]
    pub fn blooms(&self) -> u32 {
        (0..CELLS).filter(|&c| self.pips[c] >= BLOOM).count() as u32
    }

    pub fn granted(&self, w: Wish) -> bool {
        match w {
            Wish::New { with, knew } => self.known_with(with) > knew,
        }
    }

    /// 願いがかなった客は、礼を置いて街に住む。
    fn grant(&mut self) {
        let (happy, wait): (Vec<Guest>, Vec<Guest>) = std::mem::take(&mut self.guests).into_iter().partition(|g| self.granted(g.wish));
        self.guests = wait;
        for g in happy {
            let coins = (self.rate * 45.0).max(5.0);
            self.money += coins;
            self.people += 1;
            self.events.push(Event::Granted { face: g.face, coins });
        }
        self.refresh_rate();
    }

    /// 今ある駒で起こせる、まだ見ぬ相性。
    pub fn reachable(&self) -> Vec<usize> {
        let on = |t: Trait| (0..CELLS).filter(move |&c| self.ground[c].is_some_and(|k| k.traits().contains(&t)));
        (0..LAWS.len())
            .filter(|&l| !self.knows(l))
            .filter(|&l| on(LAWS[l].pair.0).any(|a| on(LAWS[l].pair.1).any(|b| a != b && (self.movable(a) || self.movable(b)))))
            .collect()
    }

    /// まだ見ぬ相性が起きる1手。空きマスへ運ぶ、一番近い物を選ぶ。勧めた通りにして
    /// 稼ぎが減ると手本を信じられなくなるので、減る手は出さない。
    /// `only` を渡すと、その駒でできる1手に限る。
    pub fn suggest(&self, only: Option<usize>) -> Option<(usize, usize)> {
        let fresh = |a: Kind, b: Kind| a.traits().iter().any(|&x| b.traits().iter().any(|&y| law_of(x, y).is_some_and(|l| !self.knows(l))));
        let hits = |from: usize, to: usize, k: Kind| beside(to).any(|n| n != from && self.is_open(n) && self.ground[n].is_some_and(|o| fresh(k, o)));
        let mut ways: Vec<(usize, usize)> = (0..CELLS)
            .filter(|&c| self.movable(c) && only.is_none_or(|o| o == c))
            .filter_map(|from| {
                let k = self.ground[from]?;
                let to = (0..CELLS).filter(|&c| self.is_open(c) && self.ground[c].is_none() && hits(from, c, k)).min_by_key(|&c| steps(from, c))?;
                Some((from, to))
            })
            .collect();
        ways.sort_by_key(|&(a, b)| steps(a, b));
        ways.into_iter().find(|&(a, b)| self.pays(a, b))
    }

    /// 動かしても、今の稼ぎを下回らないか。
    fn pays(&self, from: usize, to: usize) -> bool {
        let mut after = self.clone();
        after.shift(from, to) && after.rate >= self.rate
    }

    fn invite(&mut self) {
        // 願いは、まだ見ぬ相性だけ。今の並びを崩させる注文は、稼ぎを減らす頼みになってしまう。
        let taken = |g: &Guest, l: usize| {
            let Wish::New { with, .. } = g.wish;
            LAWS[l].pair.0 == with || LAWS[l].pair.1 == with
        };
        let fresh: Vec<usize> = self.reachable().into_iter().filter(|&l| !self.guests.iter().any(|g| taken(g, l))).collect();
        if fresh.is_empty() {
            return;
        }
        let pair = LAWS[fresh[self.rng.below(fresh.len())]].pair;
        let with = if self.rng.unit() < 0.5 { pair.0 } else { pair.1 };
        let wish = Wish::New { with, knew: self.known_with(with) };
        let face = self.rng.roll() % 1000;
        self.guests.push(Guest { wish, face, stay: PATIENCE });
        self.events.push(Event::Arrived);
    }

    // ── 時間 ───────────────────────────────────────────

    pub fn step(&mut self, dt: f32) {
        self.time += dt as f64;
        self.money += self.rate * dt as f64;
        self.guests.iter_mut().for_each(|g| g.stay -= dt);
        self.guests.retain(|g| g.stay > 0.0);
        if self.guests.len() < GUESTS && self.found_count() >= WELCOME {
            self.next_guest -= dt;
            if self.next_guest <= 0.0 {
                self.next_guest = self.rng.range(VISIT.0, VISIT.1);
                self.invite();
            }
        }
    }

    /// 離れていた間も同じ速さで稼ぐ。客は、戻ってからまた来る。
    pub fn away(&mut self, secs: f64) {
        let coins = self.rate * secs;
        self.money += coins;
        self.time += secs;
        if self.guests.len() < GUESTS && secs > 120.0 {
            self.next_guest = self.next_guest.min(2.0);
        }
        self.haul = Some(Haul { secs, coins });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = SIDE;
    const HOME: usize = 7 * W + 7;

    fn bare() -> State {
        let mut s = State::new(1);
        (0..TOWN_PLOTS).for_each(|p| s.open[p] = true);
        s.ground = vec![None; CELLS];
        s
    }

    #[test]
    fn the_first_move_lands_the_first_law() {
        let mut s = State::new(1);
        assert_eq!((s.found, s.ground[HOME - 1], s.ground[HOME + 1]), (0, Some(Kind::Lamp), Some(Kind::Pond)));
        let before = s.rate;
        assert!(s.shift(HOME - 1, HOME));
        assert!(s.events.iter().any(|e| matches!(e, Event::Found { law: 0, .. })));
        assert!(s.rate > before * 2.0);
    }

    #[test]
    fn different_laws_on_four_sides_beat_the_same_law_four_times() {
        let around = |k: [Kind; 4]| {
            let mut s = bare();
            s.ground[HOME] = Some(Kind::Lamp);
            beside(HOME).zip(k).for_each(|(c, k)| s.ground[c] = Some(k));
            s.tally();
            s.earns(HOME)
        };
        let same = around([Kind::Pond; 4]);
        let varied = around([Kind::Pond, Kind::Tree, Kind::Drum, Kind::Pond]);
        assert_eq!((same, varied), (2.0, 8.0));
    }

    #[test]
    fn a_near_miss_is_told_only_while_the_law_is_unknown() {
        let mut s = bare();
        (s.ground[HOME], s.ground[HOME + 2]) = (Some(Kind::Tree), Some(Kind::Pond));
        s.tally();
        s.ground.swap(HOME, HOME - W);
        s.events.clear();
        s.shift(HOME - W, HOME);
        assert!(s.events.contains(&Event::Near { a: HOME, b: HOME + 2 }));
        s.found = u32::MAX >> 5;
        s.events.clear();
        s.shift(HOME, HOME + W + 1);
        assert!(!s.events.iter().any(|e| matches!(e, Event::Near { .. })));
    }

    /// 最初の相性を見つけ、街を開き切るまで買う。
    fn whole_town() -> State {
        let mut s = State::new(1);
        s.shift(HOME - 1, HOME);
        while !s.wide {
            s.money = 1e9;
            let p = (0..PLOTS).find(|&p| s.for_sale(p)).unwrap();
            assert!(p < TOWN_PLOTS);
            s.buy(p);
        }
        s
    }

    #[test]
    fn the_first_lessons_come_one_at_a_time() {
        let mut s = State::new(1);
        let shown = |s: &State| (0..PLOTS).filter(|&p| s.for_sale(p)).count();
        assert_eq!(shown(&s), 0);
        s.shift(HOME - 1, HOME);
        let mut seen = vec![];
        while s.opened() <= LESSONS.len() {
            seen.push(shown(&s));
            s.money = 1e9;
            let p = LESSONS.into_iter().find(|&p| s.for_sale(p)).unwrap();
            assert!((0..CELLS).filter(|&c| plot(c) == Some(p)).any(|c| beside(c).any(|n| s.is_open(n))));
            // 開いただけでは何も起きず、次の1手が手に残る。
            let found = s.found;
            s.buy(p);
            assert!(s.opened() > 3 || s.found == found, "土地{p}");
        }
        assert_eq!(seen, [1, 2, 2, 1]);
        assert!(shown(&s) > 2);
    }

    #[test]
    fn a_suggested_move_always_finds_something_new() {
        let mut s = whole_town();
        s.found = 1;
        while let Some((from, to)) = s.suggest(None) {
            let before = s.found_count();
            assert!(s.shift(from, to) && s.found_count() > before);
        }
        assert!(s.found_count() >= 9);
    }

    #[test]
    fn land_and_rooted_things_stay_where_they_are() {
        let mut s = State::new(1);
        s.wide = true;
        s.open = [true; PLOTS];
        for c in 0..CELLS {
            s.ground[c] = piece(c);
        }
        let sea = (0..CELLS).find(|&c| s.ground[c] == Some(Kind::Sea)).unwrap();
        assert!(!s.shift(sea, HOME) && !s.shift(HOME - 1, sea) && !s.shift(HOME - 1, 0));
    }

    #[test]
    fn opening_the_whole_town_pulls_the_view_back_and_lifts_the_income() {
        let s = whole_town();
        assert!(s.events.contains(&Event::Widened));
        assert_eq!((0..PLOTS).filter(|&p| s.for_sale(p)).map(|p| (0..CELLS).find(|&c| plot(c) == Some(p)).map(biome).unwrap()).fold(vec![], |mut v: Vec<Biome>, b| { if !v.contains(&b) { v.push(b) } v }).len(), 4);
    }

    #[test]
    fn a_granted_guest_pays_and_moves_in() {
        let mut s = State::new(1);
        s.guests.push(Guest { wish: Wish::New { with: Trait::Water, knew: 0 }, face: 3, stay: PATIENCE });
        s.shift(HOME - 1, HOME);
        assert_eq!((s.people, s.guests.len()), (1, 0));
        assert!(s.money >= 5.0);
    }

    #[test]
    fn being_away_earns_what_watching_earns() {
        let mut a = State::new(4);
        a.shift(HOME - 1, HOME);
        let mut b = a.clone();
        a.away(600.0);
        (0..36_000).for_each(|_| b.step(1.0 / 60.0));
        assert!((a.money / b.money - 1.0).abs() < 0.01);
    }
}
