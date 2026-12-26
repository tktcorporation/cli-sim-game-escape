//! ひろがる街 — 見せ方の状態と、指の動きの読み取り。

use std::cell::Cell;

use super::art::Cam;
use super::data::*;
use super::logic::{Event, State};
use crate::dot_field::{mix, Rgb};
use crate::games::proto::hirou::show::Banner;
use crate::games::proto::kit::{hash, Fx, GOLD, WHITE};
use crate::games::proto::Touch;
use crate::sound;

const DT: f32 = 1.0 / 60.0;
/// 1マスの大きさの基準 (点)。粒や数字の座標もこの細かさで持つ。
pub const PITCH: f32 = 18.0;
/// これより早くはらった指は、駒をつかまずに地図を動かす (秒)。
const GRIP: f32 = 0.12;
/// 画面が引くのに掛ける時間 (秒)。
const PULL: f32 = 3.4;
/// つまんだ駒を、指に隠れないよう持ち上げて描く高さと、降りる所をずらす幅 (マス)。
/// ずらす幅は半マスより小さくして、真横へ運べば必ず同じ段に降りるようにする。
pub const LIFT: f32 = 0.55;
const REACH: f32 = 0.3;

/// 描いた時に決まる、面の寸法 (点)。
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub w: f32,
    /// 地図の高さと、下の帯を含む全体の高さ。
    pub map: f32,
    pub all: f32,
    pub scale: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { w: 99.0, map: 110.0, all: 144.0, scale: 1.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub from: usize,
    /// つまんだ時と今の、指の下の世界での位置。
    grab: (f32, f32),
    at: (f32, f32),
    pub moved: bool,
    /// 指が地図の外 (下の帯) に出ているか。
    out: bool,
}

impl Hold {
    /// 運んでいる駒の足元。つまんだ場所によらず、指が動いた分だけ動く。
    pub fn spot(&self) -> (f32, f32) {
        let (x, y) = center(self.from);
        (x + self.at.0 - self.grab.0, y + self.at.1 - self.grab.1)
    }

    /// 駒が降りるマス。
    pub fn target(&self) -> Option<usize> {
        let (x, y) = self.spot();
        cell_at((x, y - REACH)).filter(|_| self.moved && !self.out)
    }
}

#[derive(Clone, Copy, Debug)]
struct Press {
    at: (f32, f32),
    cam: (f32, f32),
    age: f32,
    dragged: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Walker {
    pub at: (f32, f32),
    to: (f32, f32),
    cell: usize,
    pub id: u32,
}

pub struct Show {
    pub time: f32,
    pub fx: Fx,
    pub banners: Vec<Banner>,
    pub cam: Cam,
    /// 引いて全体を見ているか。
    pub far: bool,
    aim: (f32, f32),
    /// 引き始めた時の窓。
    start: Cam,
    pub view: Cell<View>,
    pub hold: Option<Hold>,
    press: Option<Press>,
    /// 惜しい2つが傾き合う残り時間。
    pub lean: Vec<(usize, usize, f32)>,
    pub hop: Vec<f32>,
    pub flash: Vec<f32>,
    /// 見つけた時に広がる光の輪 (中心, 経過, 色)。
    pub waves: Vec<((f32, f32), f32, Rgb)>,
    /// 初めて起きた性質の、下の帯での光。
    pub lit: [f32; TRAITS],
    pub walkers: Vec<Walker>,
    /// 触れて確かめている駒。
    pub gaze: Option<(usize, f32)>,
    /// 値札の首振り (払えない時)。
    pub refuse: f32,
    /// 画面がゆっくり引いている残り時間。
    pub pull: f32,
    pub idle: f32,
    pub money: f64,
    pub rate: f64,
    pub haul_age: f32,
    beat: u32,
    hush: f32,
}

pub fn center(cell: usize) -> (f32, f32) {
    ((cell % SIDE) as f32 + 0.5, (cell / SIDE) as f32 + 0.5)
}

/// 粒の座標は縦が上向き。
fn grain((x, y): (f32, f32)) -> (f32, f32) {
    (x * PITCH, -y * PITCH)
}

pub fn cell_at((x, y): (f32, f32)) -> Option<usize> {
    (x >= 0.0 && y >= 0.0 && x < SIDE as f32 && y < SIDE as f32).then(|| y as usize * SIDE + x as usize)
}

/// 出来事の音と、重なった時に勝つ順。
fn cue(e: &Event) -> (u8, &'static str) {
    match e {
        Event::Widened => (7, sound::VICTORY),
        Event::Found { .. } => (6, sound::LEVEL_UP),
        Event::Granted { .. } => (5, sound::GACHA),
        Event::Bloomed { .. } => (4, sound::CRITICAL),
        Event::Opened { .. } => (3, sound::PURCHASE),
        Event::Linked { .. } => (2, sound::EMBER),
        Event::Near { .. } => (1, sound::TICK),
        Event::Arrived => (0, sound::SELECT),
    }
}

impl Show {
    pub fn new(s: &State) -> Self {
        Self {
            time: 0.0,
            fx: Fx::default(),
            banners: vec![],
            cam: Cam { x: 7.5, y: 7.5, c: PITCH, w: 99.0, h: 110.0 },
            far: s.wide,
            aim: (7.5, 7.5),
            start: Cam { x: 7.5, y: 7.5, c: PITCH, w: 99.0, h: 110.0 },
            view: Cell::new(View::default()),
            hold: None,
            press: None,
            lean: vec![],
            hop: vec![0.0; CELLS],
            flash: vec![0.0; CELLS],
            waves: vec![],
            lit: [0.0; TRAITS],
            walkers: vec![],
            gaze: None,
            refuse: 0.0,
            pull: 0.0,
            idle: 0.0,
            money: s.money,
            rate: s.rate,
            haul_age: 0.0,
            beat: 0,
            hush: 0.0,
        }
    }

    fn sound(&mut self, name: &str, gap: f32) {
        if self.hush <= 0.0 {
            sound::play(name);
            self.hush = gap;
        }
    }

    pub fn zoom(&mut self) {
        if self.pull <= 0.0 {
            self.far = !self.far;
            (self.hold, self.press) = (None, None);
        }
    }

    pub fn step(&mut self, s: &mut State, touch: Touch) {
        self.time += DT;
        self.hush -= DT;
        self.haul_age += DT;
        self.pull = (self.pull - DT).max(0.0);
        self.refuse = (self.refuse - DT * 2.5).max(0.0);
        self.idle += DT;
        self.beat += 1;
        if self.beat.is_multiple_of(12) {
            (self.money, self.rate) = (s.money, s.rate);
        }
        self.fx.step(DT);
        self.hop.iter_mut().chain(&mut self.flash).chain(&mut self.lit).for_each(|v| *v = (*v - DT * 1.6).max(0.0));
        self.lean.iter_mut().for_each(|l| l.2 -= DT);
        self.lean.retain(|l| l.2 > 0.0);
        self.waves.iter_mut().for_each(|w| w.1 += DT);
        self.waves.retain(|w| w.1 < 1.4);
        self.gaze = self.gaze.map(|(c, t)| (c, t - DT)).filter(|g| g.1 > 0.0);
        if let Some(b) = self.banners.first_mut() {
            b.left -= DT;
        }
        self.banners.retain(|b| b.left > 0.0);
        self.touch(s, touch);
        self.follow(s);
        self.stroll(s);
        if self.beat.is_multiple_of(50) {
            self.coin(s);
        }
        // 1手で重なった出来事は、一番大きい1つだけを鳴らす。
        let events = std::mem::take(&mut s.events);
        if let Some((_, name)) = events.iter().map(cue).max_by_key(|c| c.0) {
            sound::play(name);
        }
        events.into_iter().for_each(|e| self.react(e));
    }

    // ── 指 ─────────────────────────────────────────────

    fn touch(&mut self, s: &mut State, t: Touch) {
        let v = self.view.get();
        let at = (t.x * v.w, t.y * v.all);
        let world = self.cam.from(at.0, at.1);
        if self.pull > 0.0 {
            (self.hold, self.press) = (None, None);
            return;
        }
        if t.pressed {
            // 指が離れたのを見落としたまま次が触れたら、前の駒は元の場所へ戻す。
            (self.hold, self.press) = (None, None);
        }
        if t.pressed && at.1 < v.map {
            self.idle = 0.0;
            self.press = Some(Press { at, cam: self.aim, age: 0.0, dragged: false });
            if let Some(cell) = cell_at(world).filter(|&c| !self.far && s.is_open(c) && s.asleep[c]) {
                s.wake(cell);
                self.hop[cell] = 1.0;
            }
            if let Some(from) = cell_at(world).filter(|&c| !self.far && s.is_open(c) && s.movable(c)) {
                self.hold = Some(Hold { from, grab: world, at: world, moved: false, out: false });
                self.gaze = Some((from, 1.6));
                self.sound(sound::CLICK, 0.05);
            }
        }
        if t.down || t.released {
            if let Some(p) = &mut self.press {
                let far = (at.0 - p.at.0).hypot(at.1 - p.at.1);
                p.age += DT;
                if !p.dragged && far > 4.0 * v.scale {
                    p.dragged = true;
                    // 街の外まで見渡せるようになったら、はらう動きは地図を動かす。
                    if s.wide && p.age < GRIP {
                        self.hold = None;
                    }
                }
                if let Some(h) = &mut self.hold {
                    h.at = world;
                    h.moved |= p.dragged;
                    h.out = at.1 >= v.map;
                    if h.moved && s.wide {
                        // 端まで運ぶと、街の続きが流れてくる。
                        let push = |k: f32, side: f32| if k < side * 0.12 { -1.0 } else if k > side * 0.88 { 1.0 } else { 0.0 };
                        self.aim.0 += push(at.0, v.w) * DT * 4.0;
                        self.aim.1 += push(at.1, v.map) * DT * 4.0;
                    }
                } else if !self.far && p.dragged {
                    self.aim = (p.cam.0 - (at.0 - p.at.0) / self.cam.c, p.cam.1 - (at.1 - p.at.1) / self.cam.c);
                }
            }
        }
        // 指が離れたのを見落としても、駒を宙に残さない。
        if !t.down && self.press.is_some() {
            let tapped = self.press.take().is_some_and(|p| !p.dragged);
            if let Some(h) = self.hold.take() {
                if let Some(to) = h.target().filter(|&to| to != h.from) {
                    self.drop_piece(s, h.from, to);
                }
            } else if tapped {
                self.tap(s, world);
            }
        }
    }

    fn drop_piece(&mut self, s: &mut State, from: usize, to: usize) {
        if s.shift(from, to) {
            (self.hop[to], self.hop[from]) = (1.0, 0.6);
            self.fx.burst(grain((center(to).0, center(to).1 + 0.4)), [0.70, 0.62, 0.50], 6, 14.0);
            self.gaze = None;
            if s.events.is_empty() {
                self.sound(sound::CLICK, 0.05);
            }
        } else {
            self.sound(sound::ERROR, 0.1);
        }
    }

    fn tap(&mut self, s: &mut State, world: (f32, f32)) {
        let Some(cell) = cell_at(world) else { return };
        if let Some(p) = plot(cell).filter(|&p| s.for_sale(p)) {
            if !s.buy(p) {
                self.refuse = 1.0;
                self.sound(sound::ERROR, 0.1);
            } else if self.far {
                // 何が手に入ったかを、すぐ近くで見せる。
                self.far = false;
                self.aim = world;
            }
        } else if self.far {
            self.far = false;
            self.aim = world;
            self.sound(sound::SELECT, 0.1);
        } else if s.is_open(cell) && s.ground[cell].is_some() {
            self.gaze = Some((cell, 1.6));
        }
    }

    // ── 窓 ─────────────────────────────────────────────

    fn follow(&mut self, s: &State) {
        let v = self.view.get();
        // 街だけの間は、高さの足りない画面でも全部を収める。
        let near = if s.wide { PITCH * v.scale } else { (PITCH * v.scale).min(v.map / 5.4) };
        let (c, to) = if self.far {
            ((v.w / (SIDE as f32 + 0.2)).min(v.map / (SIDE as f32 + 0.4)), (7.5, 7.5))
        } else {
            let span = |lo: f32, hi: f32, half: f32, at: f32| if hi - lo <= half * 2.0 { (lo + hi) / 2.0 } else { at.clamp(lo + half, hi - half) };
            let (hx, hy) = (v.w / near / 2.0, v.map / near / 2.0);
            let (l, r, t, b) = if s.wide { (-0.2, 15.2, -0.2, 15.2) } else { (4.8, 10.2, 4.7, 10.3) };
            self.aim = (span(l, r, hx, self.aim.0), span(t, b, hy, self.aim.1));
            (near, self.aim)
        };
        // 街の外を初めて見る時だけ、息をついてから、ゆっくり引く。
        let t = ((PULL - 0.5 - self.pull) / (PULL - 0.9)).clamp(0.0, 1.0);
        let (cam, ease) = if self.pull > 0.0 { (self.start, t * t * (3.0 - 2.0 * t)) } else { (self.cam, 9.0 * DT) };
        let k = |a: f32, b: f32| a + (b - a) * ease;
        self.cam = Cam { x: k(cam.x, to.0), y: k(cam.y, to.1), c: k(cam.c, c), w: v.w, h: v.map };
    }

    // ── 街の人と硬貨 ───────────────────────────────────

    fn stroll(&mut self, s: &State) {
        let want = (2 + s.people as usize + s.links.len() / 4).min(46);
        if self.walkers.len() < want && self.beat.is_multiple_of(8) {
            let open: Vec<usize> = (0..CELLS).filter(|&c| s.is_open(c)).collect();
            let id = self.beat * 31 + self.walkers.len() as u32;
            let cell = open[(hash(id) * open.len() as f32) as usize % open.len()];
            self.walkers.push(Walker { at: center(cell), to: center(cell), cell, id });
        }
        for w in &mut self.walkers {
            let (dx, dy) = (w.to.0 - w.at.0, w.to.1 - w.at.1);
            let d = dx.hypot(dy);
            if d > 0.03 {
                let k = (0.45 * DT / d).min(1.0);
                w.at = (w.at.0 + dx * k, w.at.1 + dy * k);
                continue;
            }
            w.id = w.id.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            // にぎやかな方へ寄っていく。
            let next = beside(w.cell).filter(|&c| s.is_open(c) && s.ground[c] != Some(Kind::Sea)).max_by_key(|&c| (hash(w.id ^ c as u32) * 6.0) as u32 + s.pips[c]);
            w.cell = next.unwrap_or(w.cell);
            let c = center(w.cell);
            w.to = (c.0 + (hash(w.id >> 3) - 0.5) * 0.7, c.1 + 0.30 + hash(w.id >> 5) * 0.18);
        }
    }

    fn coin(&mut self, s: &State) {
        if self.far {
            return;
        }
        let busy: Vec<usize> = (0..CELLS).filter(|&c| s.pips[c] > 0 && super::art::visible(&self.cam, c)).collect();
        if busy.is_empty() {
            return;
        }
        let c = busy[(hash(self.beat) * busy.len() as f32) as usize % busy.len()];
        let land: f64 = (0..CELLS).map(|c| s.earns(c)).sum();
        let (x, y) = center(c);
        self.fx.number(grain((x, y - 0.3)), s.earns(c) / land.max(1e-9) * s.rate, GOLD, self.view.get().scale as i32);
    }

    // ── 出来事 ─────────────────────────────────────────

    fn react(&mut self, e: Event) {
        match e {
            Event::Found { law, at: (a, b) } => {
                let (ca, cb) = (center(a), center(b));
                let mid = ((ca.0 + cb.0) / 2.0, (ca.1 + cb.1) / 2.0);
                let (p, q) = LAWS[law].pair;
                let tone = mix(p.tone(), q.tone(), 0.5);
                self.waves.push((mid, 0.0, tone));
                self.fx.burst(grain(mid), p.tone(), 34, 60.0);
                self.fx.burst(grain(mid), q.tone(), 34, 60.0);
                self.fx.flash = 0.5;
                self.fx.shake = 0.5;
                (self.flash[a], self.flash[b]) = (1.0, 1.0);
                (self.lit[p as usize], self.lit[q as usize]) = (1.0, 1.0);
                self.banners.push(Banner { mark: LAWS[law].name.into(), text: String::new(), tone, left: 1.9 });
            }
            Event::Linked { law, at: (a, b) } => {
                let (ca, cb) = (center(a), center(b));
                let mid = ((ca.0 + cb.0) / 2.0, (ca.1 + cb.1) / 2.0);
                self.fx.burst(grain(mid), LAWS[law].pair.0.tone(), 10, 34.0);
                (self.flash[a], self.flash[b]) = (0.7, 0.7);
            }
            Event::Bloomed { at } => {
                let c = center(at);
                self.fx.ring(grain(c), PITCH * 1.1 * self.view.get().scale, GOLD);
                self.fx.burst(grain(c), GOLD, 22, 46.0);
                self.hop[at] = 1.0;
            }
            Event::Near { a, b } => {
                self.lean.push((a, b, 1.1));
            }
            Event::Opened { plot: p } => {
                for c in (0..CELLS).filter(|&c| plot(c) == Some(p)) {
                    self.hop[c] = 1.0;
                    self.flash[c] = 0.8;
                    self.fx.burst(grain(center(c)), [0.80, 0.86, 0.70], 10, 34.0);
                }
                self.fx.shake = 0.35;
            }
            Event::Widened => {
                self.far = true;
                self.pull = PULL;
                self.start = self.cam;
                self.hold = None;
                self.fx.flash = 0.35;
                self.waves.push(((7.5, 7.5), 0.0, GOLD));
            }
            Event::Arrived => {}
            Event::Granted { face, coins } => {
                let v = self.view.get();
                let from = self.cam.from(v.w * 0.3, v.map * 0.96);
                self.fx.burst(grain(from), GOLD, 26, 50.0);
                self.fx.number(grain((from.0, from.1 - 0.4)), coins, WHITE, v.scale as i32 * 2);
                self.walkers.push(Walker { at: from, to: center(7 * SIDE + 7), cell: 7 * SIDE + 7, id: face });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(s: &mut State, v: &mut Show, from: usize, to: usize) {
        let view = v.view.get();
        let at = |v: &Show, c: usize, up: f32| {
            let (x, y) = center(c);
            let (x, y) = v.cam.to(x, y + up);
            (x / view.w, y / view.all)
        };
        let (x, y) = at(v, from, 0.0);
        v.step(s, Touch { x, y, down: true, pressed: true, released: false });
        let (tx, ty) = at(v, to, 0.0);
        for i in 1..=10 {
            let k = i as f32 / 10.0;
            v.step(s, Touch { x: x + (tx - x) * k, y: y + (ty - y) * k, down: true, ..Default::default() });
        }
        v.step(s, Touch { x: tx, y: ty, released: true, ..Default::default() });
    }

    const HOME: usize = 7 * SIDE + 7;

    #[test]
    fn a_piece_lands_as_far_as_the_finger_went() {
        let mut s = State::new(1);
        let mut v = Show::new(&s);
        (0..30).for_each(|_| v.step(&mut s, Touch::default()));
        drag(&mut s, &mut v, HOME - 1, HOME);
        assert_eq!((s.ground[HOME], s.found_count()), (Some(Kind::Lamp), 1));
        assert!(v.hold.is_none());
    }

    #[test]
    fn a_tap_buys_land_and_a_short_touch_never_moves_a_piece() {
        let mut s = State::new(1);
        s.money = 1e6;
        let mut v = Show::new(&s);
        let view = v.view.get();
        let mut tap = |s: &mut State, c: usize| {
            let (x, y) = v.cam.to(center(c).0, center(c).1);
            let (x, y) = (x / view.w, y / view.all);
            v.step(s, Touch { x, y, down: true, pressed: true, released: false });
            v.step(s, Touch { x, y, released: true, ..Default::default() });
        };
        tap(&mut s, HOME - SIDE);
        assert!(s.open[1]);
        tap(&mut s, HOME - 1);
        assert_eq!(s.ground[HOME - 1], Some(Kind::Lamp));
    }

    #[test]
    fn a_touch_that_replaces_a_lost_one_neither_drops_nor_taps() {
        let mut s = State::new(1);
        s.money = 1e6;
        let mut v = Show::new(&s);
        let view = v.view.get();
        let at = |v: &Show, c: usize| (v.cam.to(center(c).0, center(c).1).0 / view.w, v.cam.to(center(c).0, center(c).1).1 / view.all);
        let (x, y) = at(&v, HOME - 1);
        v.step(&mut s, Touch { x, y, down: true, pressed: true, released: false });
        v.step(&mut s, Touch { x: x + 0.1, y, down: true, ..Default::default() });
        let (x, y) = at(&v, HOME - SIDE);
        v.step(&mut s, Touch { x, y, down: true, pressed: true, released: true });
        assert_eq!((s.ground[HOME - 1], s.opened()), (Some(Kind::Lamp), 1));
        assert!(v.hold.is_none());
    }

    #[test]
    fn touching_a_sleeper_wakes_it() {
        let mut s = State::new(1);
        s.money = 1e6;
        let p = plot(HOME + SIDE).unwrap();
        assert!(s.buy(p) && s.asleep[HOME + SIDE]);
        let mut v = Show::new(&s);
        let view = v.view.get();
        let (x, y) = v.cam.to(center(HOME + SIDE).0, center(HOME + SIDE).1);
        v.step(&mut s, Touch { x: x / view.w, y: y / view.all, down: true, pressed: true, released: false });
        assert!(!s.asleep[HOME + SIDE]);
    }

    #[test]
    fn in_the_wide_land_a_flick_over_a_piece_scrolls_and_a_grip_carries_it() {
        let mut s = State::new(1);
        while !s.wide {
            s.money = 1e12;
            let p = (0..PLOTS).find(|&p| s.for_sale(p)).unwrap();
            s.buy(p);
        }
        s.events.clear();
        for (wait, moves) in [(0, false), (12, true)] {
            let mut v = Show::new(&s);
            v.far = false;
            (0..60).for_each(|_| v.step(&mut s, Touch::default()));
            let before = v.aim;
            let view = v.view.get();
            let (x, y) = v.cam.to(center(HOME - 1).0, center(HOME - 1).1);
            let (x, y) = (x / view.w, y / view.all);
            v.step(&mut s, Touch { x, y, down: true, pressed: true, released: false });
            (0..wait).for_each(|_| v.step(&mut s, Touch { x, y, down: true, ..Default::default() }));
            (0..6).for_each(|i| v.step(&mut s, Touch { x: x + 0.05 * i as f32, y, down: true, ..Default::default() }));
            assert_eq!((v.hold.is_some(), v.aim != before), (moves, !moves));
        }
    }

    #[test]
    fn a_lost_finger_puts_the_piece_down() {
        let mut s = State::new(1);
        let mut v = Show::new(&s);
        let view = v.view.get();
        let (x, y) = v.cam.to(center(HOME - 1).0, center(HOME - 1).1);
        v.step(&mut s, Touch { x: x / view.w, y: y / view.all, down: true, pressed: true, released: false });
        assert!(v.hold.is_some());
        v.step(&mut s, Touch::default());
        assert!(v.hold.is_none());
    }
}
