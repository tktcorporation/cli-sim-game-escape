//! 西へ、コンビニ — 客の歩み、指の操作、手本、街へ進む場面。

use std::cell::Cell;

use super::data::*;
use super::logic::State;
use crate::games::proto::kit::{brief, hash, Fx, GOLD, WHITE};
use crate::games::proto::{Touch, STEPS_PER_TICK};
use crate::sound;

pub const DT: f32 = 0.1 / STEPS_PER_TICK as f32;
/// 街へ進む場面の長さ (秒)。列車が着くまでと、地図が引き終わるまで。
pub const TRIP: f32 = 5.2;
pub const RIDE: f32 = 2.4;
/// 客の歩く速さ (点/秒) と、棚の前で立ち止まる長さ (秒)。
const WALK: f32 = 33.0;
const LOOK: f32 = 0.75;
/// 留守の稼ぎを見せておく長さ (秒)。
pub const HAUL: f32 = 7.0;
/// 稼ぎの変わり方と、届いた物の名前を見せておく長さ (秒)。
const TOLD: f32 = 2.6;

pub const MAP: f32 = 18.0;
const CELL_H: f32 = 19.0;
const TRAY_COLS: usize = 6;
const FLOOR: f32 = 30.0;
pub const SLOT: (f32, f32) = (22.0, 16.0);
pub const SIGN: f32 = 10.0;
/// 棚の横の数。店の両脇に街が見えるだけの幅を残す。
const COLS: usize = 3;

/// 画面の割り付け。上から地図、空、看板、棚、床、商品。
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    pub w: f32,
    pub h: f32,
    pub slots: usize,
}

impl View {
    pub fn rows(&self) -> usize {
        self.slots.div_ceil(COLS)
    }

    pub fn tray_top(&self) -> f32 {
        self.h - CELL_H * 2.0
    }

    pub fn floor_top(&self) -> f32 {
        let spare = (self.h - MAP - SIGN - 37.0 - FLOOR - CELL_H * 2.0 - 9.0).max(0.0);
        self.tray_top() - FLOOR - (spare * 0.25).min(12.0)
    }

    pub fn shelf_top(&self) -> f32 {
        self.floor_top() - self.rows() as f32 * SLOT.1 - 3.0
    }

    /// 店の左右の端。
    pub fn store(&self) -> (f32, f32) {
        let half = self.slots.min(COLS) as f32 * SLOT.0 / 2.0 + 3.0;
        (self.w / 2.0 - half, self.w / 2.0 + half)
    }

    /// 棚1つの中心。
    pub fn slot(&self, i: usize) -> (f32, f32) {
        let row = i / COLS;
        let n = if row + 1 == self.rows() { self.slots - row * COLS } else { COLS };
        let x = self.w / 2.0 + ((i % COLS) as f32 - (n as f32 - 1.0) / 2.0) * SLOT.0;
        (x, self.shelf_top() + 1.0 + (row as f32 + 0.5) * SLOT.1)
    }

    pub fn slot_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        (0..self.slots).find(|&i| {
            let (cx, cy) = self.slot(i);
            (x - cx).abs() <= SLOT.0 / 2.0 && (y - cy).abs() <= SLOT.1 / 2.0 + 1.0
        })
    }

    /// 運んでいる商品が入る棚。指と、持ち上がった商品の絵の、どちらで狙っても入る。
    pub fn drop_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        self.slot_at((x, y - super::render::LIFT / 2.0))
    }

    /// 商品の置き場1つの中心。
    pub fn tray(&self, i: usize) -> (f32, f32) {
        let c = self.w / TRAY_COLS as f32;
        ((i % TRAY_COLS) as f32 * c + c / 2.0, self.tray_top() + (i / TRAY_COLS) as f32 * CELL_H + CELL_H / 2.0)
    }

    pub fn tray_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        (y >= self.tray_top()).then(|| ((y - self.tray_top()) / CELL_H) as usize * TRAY_COLS + (x / self.w * TRAY_COLS as f32) as usize)
    }

    /// 地図の上の、街の駅。東京が右で、西へ進むほど左。
    pub fn station(&self, city: usize) -> (f32, f32) {
        (self.w * (0.875 - 0.25 * city as f32), 7.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    /// 棚へ向かっている。
    Coming,
    /// 棚の前。
    Looking(f32),
    Leaving,
}

#[derive(Clone, Copy, Debug)]
pub struct Guest {
    pub x: f32,
    pub lane: f32,
    pub want: Good,
    pub got: Option<Good>,
    pub from: Option<usize>,
    pub mood: Mood,
    pub face: u32,
    pub walked: f32,
}

/// 指で持っている商品。
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub good: Good,
    pub slot: Option<usize>,
    pub at: (f32, f32),
    start: (f32, f32),
    pub moved: bool,
}

/// 押して選んだ物。次に押した所へ置く。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Good(Good),
    Slot(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Trip {
    pub to: usize,
    pub t: f32,
}

pub struct Show {
    pub time: f32,
    pub fx: Fx,
    pub view: Cell<(f32, f32)>,
    pub guests: Vec<Guest>,
    due: f32,
    pub hold: Option<Hold>,
    pub pick: Option<Pick>,
    /// 棚に置いた直後の弾み。
    pub thud: [f32; SLOTS],
    /// 商品の置き場の光。買えずに帰った客が欲しがった物と、届いた物が光る。
    pub glow: [f32; Good::ALL.len()],
    /// 手本: この商品を、この棚へ。
    pub hint: Option<(Good, usize, f32)>,
    idle: f32,
    pub trip: Option<Trip>,
    /// 商品や棚が届いた時の知らせ。
    pub news: Option<(Gift, f32)>,
    /// 直前の一手で、毎秒の稼ぎがどれだけ変わったか。
    pub change: Option<(f64, f32)>,
    pub haul_age: f32,
    pub sold: bool,
    chime: f32,
}

impl Show {
    pub fn new(s: &State) -> Self {
        Self {
            time: 0.0,
            fx: Fx::default(),
            view: Cell::new((99.0, 144.0)),
            guests: vec![],
            due: 0.6,
            hold: None,
            pick: None,
            thud: [0.0; SLOTS],
            glow: [0.0; Good::ALL.len()],
            hint: None,
            idle: 0.0,
            trip: None,
            news: None,
            change: None,
            haul_age: 0.0,
            sold: s.money > 0.0 || s.shops.len() > 1 || s.shops[0].branches > 1,
            chime: 0.0,
        }
    }

    pub fn layout(&self, s: &State) -> View {
        let (w, h) = self.view.get();
        View { w, h, slots: s.shop().slots() }
    }

    pub fn step(&mut self, s: &mut State, touch: Touch) {
        self.time += DT;
        self.fx.step(DT);
        for v in self.thud.iter_mut().chain(&mut self.glow) {
            *v = (*v - DT * 1.4).max(0.0);
        }
        self.haul_age += DT;
        self.chime = (self.chime - DT).max(0.0);
        self.news = self.news.map(|(g, t)| (g, t - DT)).filter(|n| n.1 > 0.0);
        self.change = self.change.map(|(n, t)| (n, t - DT)).filter(|n| n.1 > 0.0);
        if let Some(t) = &mut self.trip {
            let before = t.t;
            t.t += DT;
            if before < RIDE && t.t >= RIDE {
                sound::play(sound::VICTORY);
            }
            if t.t >= TRIP {
                self.trip = None;
            }
            (self.hold, self.pick, self.hint) = (None, None, None);
            return;
        }
        let v = self.layout(s);
        self.touch(s, v, touch);
        self.crowd(s, v);
        self.guide(s);
    }

    // ── 客 ─────────────────────────────────────────────

    fn crowd(&mut self, s: &mut State, v: View) {
        self.due -= DT;
        if self.due <= 0.0 {
            self.due = s.rng.range(0.7, 1.3) / s.shop().pace();
            let face = s.rng.roll();
            self.guests.push(Guest { x: -8.0, lane: (face % 4) as f32 * 1.6, want: s.wish(), got: None, from: None, mood: Mood::Coming, face, walked: 0.0 });
        }
        for i in 0..self.guests.len() {
            let mut g = self.guests[i];
            match g.mood {
                Mood::Coming => {
                    // 欲しい物の前まで行く。なければ、棚の前で見回す。
                    let at = s.shop().shelf.iter().position(|x| *x == Some(g.want)).filter(|&i| i < v.slots);
                    let stop = at.map_or(v.w * (0.42 + 0.2 * hash(g.face)), |i| v.slot(i).0 - 6.0);
                    let step = (WALK * DT).min((stop - g.x).max(0.0));
                    (g.x, g.walked) = (g.x + step, g.walked + step);
                    if g.x >= stop - 0.1 {
                        g.mood = Mood::Looking(0.0);
                    }
                }
                Mood::Looking(t) => {
                    let next = t + DT;
                    g.mood = if next >= LOOK { Mood::Leaving } else { Mood::Looking(next) };
                    if t < 0.25 && next >= 0.25 {
                        self.meet(s, v, &mut g);
                    }
                }
                Mood::Leaving => (g.x, g.walked) = (g.x + WALK * DT, g.walked + WALK * DT),
            }
            self.guests[i] = g;
        }
        self.guests.retain(|g| g.x < v.w + 10.0);
    }

    fn meet(&mut self, s: &mut State, v: View, g: &mut Guest) {
        let visit = s.serve(g.want);
        g.got = visit.got;
        let Some(got) = visit.got else {
            self.glow[g.want as usize] = 1.0;
            return;
        };
        g.from = s.shop().shelf.iter().position(|x| *x == Some(got));
        let coins = s.pay(s.here, got);
        let feet = v.tray_top() - 2.0;
        self.fx.say((g.x, -(feet - 18.0)), format!("+{}", brief(coins)), GOLD, 1);
        self.fx.burst((g.x, -(feet - 12.0)), GOLD, 5, 22.0);
        if self.chime <= 0.0 {
            self.chime = 0.35;
            sound::play(sound::EMBER);
        }
        self.sold = true;
    }

    // ── 指 ─────────────────────────────────────────────

    fn touch(&mut self, s: &mut State, v: View, t: Touch) {
        let at = (t.x * v.w, t.y * v.h);
        if t.pressed {
            self.hold = None;
            let from = v.slot_at(at).and_then(|i| s.shop().shelf[i].map(|g| (g, Some(i))));
            let from = from.or_else(|| v.tray_at(at).and_then(|i| s.known(s.here).get(i)).map(|k| (k.0, None)));
            match from {
                Some((good, slot)) => self.hold = Some(Hold { good, slot, at, start: at, moved: false }),
                None => self.press(s, v, at),
            }
        }
        if let Some(h) = &mut self.hold {
            if t.down || t.released {
                h.at = at;
                h.moved |= (at.0 - h.start.0).hypot(at.1 - h.start.1) > 5.0;
            }
        }
        // 指が離れたのを見落としても、商品を宙に残さない。
        if !t.down {
            if let Some(h) = self.hold.take() {
                if !h.moved {
                    self.press(s, v, h.start);
                } else if let Some(slot) = v.drop_at(h.at) {
                    self.put(s, slot, h.good);
                }
            }
        }
    }

    /// 運ばずに押しただけの時。商品と棚の、どちらを先に押してもよい。
    fn press(&mut self, s: &mut State, v: View, at: (f32, f32)) {
        if at.1 < MAP {
            let near = (0..CITIES.len()).find(|&c| (v.station(c).0 - at.0).abs() < v.w * 0.125);
            match near {
                Some(c) if c < s.shops.len() => self.visit(s, c),
                Some(c) if Some(c) == s.frontier() => {
                    self.advance(s);
                }
                _ => {}
            }
            return;
        }
        if let Some(i) = v.slot_at(at) {
            match self.pick {
                Some(Pick::Good(g)) => self.put(s, i, g),
                Some(Pick::Slot(j)) if j == i => self.pick = None,
                _ => {
                    self.pick = Some(Pick::Slot(i));
                    sound::play(sound::CLICK);
                }
            }
            return;
        }
        let Some(&(good, _)) = v.tray_at(at).and_then(|i| s.known(s.here).get(i)) else {
            self.pick = None;
            return;
        };
        match (self.pick, s.free_slot()) {
            (Some(Pick::Slot(i)), _) => self.put(s, i, good),
            (Some(Pick::Good(g)), _) if g == good => self.pick = None,
            (_, Some(i)) if !s.shop().has(good) => self.put(s, i, good),
            _ => {
                self.pick = Some(Pick::Good(good));
                sound::play(sound::CLICK);
            }
        }
    }

    fn put(&mut self, s: &mut State, slot: usize, good: Good) {
        self.pick = None;
        let before = s.rate();
        if s.put(slot, good) {
            self.thud[slot] = 1.0;
            self.change = Some((s.rate() - before, TOLD));
            self.idle = 0.0;
            let v = self.layout(s);
            let (x, y) = v.slot(slot);
            self.fx.burst((x, -(y + 5.0)), WHITE, 8, 20.0);
            sound::play(sound::ENHANCE);
        }
    }

    pub fn visit(&mut self, s: &mut State, city: usize) {
        if s.visit(city) {
            self.settle();
            sound::play(sound::SELECT);
        }
    }

    /// 街が替わったら、前の街の客と選びかけを片付ける。
    fn settle(&mut self) {
        self.guests.clear();
        (self.pick, self.hold, self.hint, self.idle, self.due) = (None, None, None, 0.0, 0.3);
    }

    pub fn advance(&mut self, s: &mut State) -> bool {
        if !s.advance() {
            sound::play(sound::ERROR);
            return false;
        }
        self.settle();
        self.trip = Some(Trip { to: s.here, t: 0.0 });
        sound::play(sound::LEVEL_UP);
        true
    }

    pub fn branch(&mut self, s: &mut State) -> bool {
        let (before, rate) = (s.shop().gifts(), s.rate());
        if !s.branch() {
            sound::play(sound::ERROR);
            return false;
        }
        self.change = Some((s.rate() - rate, TOLD));
        let v = self.layout(s);
        self.fx.burst((v.w / 2.0, -(v.shelf_top() - 5.0)), GOLD, 26, 46.0);
        if s.shop().gifts() > before {
            let gift = GIFTS[before].1;
            self.news = Some((gift, TOLD));
            if let (Gift::Good, Some(k)) = (gift, s.known(s.here).last()) {
                self.glow[k.0 as usize] = 2.5;
            }
            sound::play(sound::GACHA);
        } else {
            sound::play(sound::PURCHASE);
        }
        true
    }

    // ── 手本 ───────────────────────────────────────────

    /// 手が止まった人にだけ、次の1手を指で見せる。空いた棚を埋めることが先で、
    /// 埋まっていれば、もっと売れる物への入れ替えを見せる。
    /// 手が動いて見せるのは、最初の棚と、最初の入れ替えだけ。その先は客を見て選ぶ。
    fn guide(&mut self, s: &State) {
        self.idle = if self.hold.is_some_and(|h| h.moved) || self.pick.is_some() { 0.0 } else { self.idle + DT };
        let (shop, heat) = (s.shop(), s.shop().heat);
        let hot = |g: Good| heat[g as usize];
        let empty = shop.shelf.iter().all(|x| x.is_none());
        let off = s.known(s.here).iter().filter(|k| !shop.has(k.0)).max_by(|a, b| (hot(a.0), a.1).partial_cmp(&(hot(b.0), b.1)).unwrap()).map(|k| k.0);
        let want = off.filter(|_| s.shops.len() == 1 && shop.branches < 7).and_then(|g| match s.free_slot() {
            Some(i) => Some((g, i, if empty { 0.5 } else { 3.0 })),
            None => {
                let weak = (0..shop.slots()).min_by(|&a, &b| shop.shelf[a].map_or(0.0, hot).total_cmp(&shop.shelf[b].map_or(0.0, hot)))?;
                (hot(g) > hot(shop.shelf[weak]?) * 1.5).then_some((g, weak, 9.0))
            }
        });
        self.hint = match (want, self.hint) {
            (Some((g, i, wait)), old) if self.idle > wait => Some((g, i, old.filter(|o| o.1 == i && o.0 == g).map_or(0.0, |o| o.2 + DT))),
            _ => None,
        };
    }

    /// 棚が空いたまま。置けることを棚の光で誘う。
    pub fn idle_slot(&self, s: &State) -> Option<usize> {
        s.free_slot().filter(|_| self.idle > 1.5 && self.hint.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(show: &mut Show, s: &mut State, (x, y): (f32, f32)) {
        let v = show.layout(s);
        let t = Touch { x: x / v.w, y: y / v.h, down: true, pressed: true, released: false };
        show.step(s, t);
        show.step(s, Touch { down: false, pressed: false, released: true, ..t });
    }

    #[test]
    fn a_tap_fills_an_empty_shelf_and_a_full_shelf_asks_where() {
        let (mut s, mut show) = (State::new(1), Show::new(&State::new(1)));
        for i in 0..3 {
            let at = show.layout(&s).tray(i);
            tap(&mut show, &mut s, at);
        }
        assert_eq!(s.free_slot(), None);
        let at = show.layout(&s).tray(3);
        tap(&mut show, &mut s, at);
        assert_eq!(show.pick, Some(Pick::Good(Good::Ice)));
        let at = show.layout(&s).slot(1);
        tap(&mut show, &mut s, at);
        assert_eq!((s.shop().shelf[1], show.pick), (Some(Good::Ice), None));
        // 棚を先に押しても同じ。
        tap(&mut show, &mut s, at);
        let tea = show.layout(&s).tray(1);
        tap(&mut show, &mut s, tea);
        assert_eq!(s.shop().shelf[1], Some(Good::Tea));
    }

    #[test]
    fn dragging_places_goods_and_missing_the_shelf_changes_nothing() {
        let (mut s, mut show) = (State::new(1), Show::new(&State::new(1)));
        let v = show.layout(&s);
        let mut drag = |s: &mut State, a: (f32, f32), b: (f32, f32)| {
            let t = |(x, y): (f32, f32), down, pressed| Touch { x: x / v.w, y: y / v.h, down, pressed, released: !down };
            show.step(s, t(a, true, true));
            show.step(s, t(b, true, false));
            show.step(s, t(b, false, false));
        };
        drag(&mut s, v.tray(0), v.slot(2));
        assert_eq!(s.shop().shelf[2], Some(Good::Onigiri));
        drag(&mut s, v.tray(1), (v.w / 2.0, v.floor_top() + 20.0));
        assert_eq!(s.shop().shelf.iter().flatten().count(), 1);
    }

    #[test]
    fn watching_earns_about_what_the_shown_rate_says() {
        let (mut s, mut show) = (State::new(3), Show::new(&State::new(3)));
        for (i, g) in [Good::Onigiri, Good::Tea, Good::Coffee].into_iter().enumerate() {
            s.put(i, g);
        }
        for _ in 0..60 * 600 {
            show.step(&mut s, Touch::default());
        }
        let ratio = s.money / (s.rate() * 600.0);
        assert!((0.85..1.15).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_new_city_starts_empty_after_the_ride() {
        let (mut s, mut show) = (State::new(3), Show::new(&State::new(3)));
        s.money = 1e6;
        assert!(show.advance(&mut s));
        for _ in 0..(TRIP / DT) as u32 + 2 {
            show.step(&mut s, Touch::default());
        }
        assert!(show.trip.is_none() && s.here == 1 && s.shop().shelf.iter().all(|x| x.is_none()));
    }

    #[test]
    fn a_carried_good_lands_where_the_finger_or_the_picture_points() {
        let v = View { w: 99.0, h: 130.0, slots: 6 };
        for i in 0..6 {
            let (x, y) = v.slot(i);
            assert_eq!(v.drop_at((x, y)), Some(i), "指を棚の真ん中へ");
            assert_eq!(v.drop_at((x, y + crate::games::proto::konbini::render::LIFT)), Some(i), "絵を棚の真ん中へ");
        }
    }

    #[test]
    fn the_hand_steps_back_once_the_first_town_is_running() {
        let mut s = State::new(1);
        s.shops[0].branches = 9;
        let mut show = Show::new(&s);
        for _ in 0..60 * 20 {
            show.step(&mut s, Touch::default());
            assert!(show.hint.is_none());
        }
    }
}
