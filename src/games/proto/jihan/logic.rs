//! 自販機 — 遊びの芯 (純粋なロジック)。
//!
//! 1日の流れは「昨日の客を見る → 棚を並べる → あける」。軽トラで回れるのは
//! 1日3か所だけなので、台が増えても決めることは増えず、「明日はどこへ行くか」に
//! 変わる。買えずに帰った客は翌日また来るので、昨日の失敗が今日の手がかりになる。

use std::cell::Cell;
use std::f32::consts::TAU;

use crate::games::proto::{Rng, Touch};
use crate::sound;

use super::goods::{craving, Sky, GOODS, PEOPLE, PLACES, SHELF, TOWN};

pub const SLOTS: usize = 6;
/// 1つの棚に入る本数。人が寄る台ほど深くなる。
const DEPTH: u32 = 12;
const DEPTH_PER_FAN: u32 = 2;
pub const MAX_DEPTH: u32 = DEPTH + DEPTH_PER_FAN * FANS.len() as u32;
/// 軽トラで回れる数。
pub const TRIPS: u32 = 3;
/// 1日の早回しにかけるステップ数 (1/60秒)。
pub const DAY_STEPS: u32 = 540;
/// 歩いて来る / 自販機の前に立つ、にかけるステップ数。
pub const WALK: u32 = 46;
pub const STAND: u32 = 24;
/// 早回しの間、上の数字を書き換える間隔。
const BOARD_STEPS: u32 = 30;
/// 行き詰まった時に手元へ残す額。一番安い缶で棚が1つ満ちる。
const RESCUE: u32 = 420;
const START_MONEY: u32 = 2_400;
/// 最初の日に続けてあけられる回数。答え合わせの面白さを待たせずに見せる。
const FIRST_DAYS: u32 = 3;
/// 留守の間に店が回る日数の上限。
const MAX_AWAY: u32 = 3;
/// 一番欲しい物との差がこれ以内なら、別の物で済ませる。
const SETTLE: f32 = 0.35;
/// 好みの気まぐれの幅。
const WHIM: f32 = 0.5;
/// のどが渇いていて、並んでいる中で一番ましな物を買う客の割合。
const PARCHED: f32 = 0.15;
/// 買えずに帰った客のうち、翌日また来る人数。
pub const WISHES: usize = 5;
/// 同じ台に並べ続けた缶は、1日ごとにこれだけ見飽きられる。
const BORED: f32 = 0.13;
pub const BORED_MAX: u32 = 5;
const FANS: [f32; 5] = [20.0, 60.0, 140.0, 280.0, 500.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slot {
    pub item: Option<usize>,
    pub left: u32,
}

/// 通りかかった客1人。
#[derive(Clone, Copy, Debug)]
pub struct Guest {
    /// 自販機に着く時刻 (0..1)。
    pub at: f32,
    pub person: usize,
    pub want: usize,
    /// 昨日買えずに帰った客。
    pub again: bool,
    /// 好みから外れても何か買う。
    parched: bool,
    taste: [f32; GOODS],
}

#[derive(Clone, Copy, Debug)]
pub struct Visit {
    pub at: f32,
    pub person: usize,
    pub want: usize,
    pub again: bool,
    pub got: Option<usize>,
    pub slot: usize,
    pub paid: u32,
}

impl Visit {
    /// 一番欲しかった物が買えた。
    pub fn happy(&self) -> bool {
        self.got == Some(self.want)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub slots: [Slot; SLOTS],
    /// 欲しい物が買えた客の累計。増えるほど人が寄る。
    pub love: f32,
    /// 昨日買えずに帰った客 (誰が、何を)。
    pub wishes: Vec<(usize, usize)>,
    pub visits: Vec<Visit>,
    /// 缶ごとの、見飽きられた度合い。並べている間は増え、外すと戻る。
    pub stale: [u32; GOODS],
    /// 直前の営業が始まる時の本数。早回しの間だけ画面に使う。
    before: [Slot; SLOTS],
}

impl Machine {
    pub fn fans(&self) -> usize {
        FANS.iter().filter(|&&f| self.love >= f).count()
    }

    pub fn depth(&self) -> u32 {
        DEPTH + DEPTH_PER_FAN * self.fans() as u32
    }

    pub fn cans(&self) -> u32 {
        self.slots.iter().map(|s| s.left).sum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub sold: u32,
    pub missed: u32,
    pub earned: u32,
}

/// 指でつまんでいる缶。
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub item: usize,
    pub x: f32,
    pub y: f32,
    start: (f32, f32),
    pub moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Town,
    At(usize),
}

pub struct State {
    pub day: u32,
    pub money: u32,
    /// 直前の営業が始まる時の所持金。早回しの数字の起点。
    opening: u32,
    pub known: [bool; GOODS],
    pub machines: [Option<Machine>; PLACES],
    pub visited: [bool; PLACES],
    /// 続けてあけられる残り。0 なら翌日を待つ。
    pub ready: u32,
    /// 天気と客の並びを決める種。
    pub seed: u32,
    /// 最後に店を回した、この端末の日付。
    pub today: u32,
    pub view: View,
    pub chosen: Option<usize>,
    pub held: Option<Held>,
    /// 早回しの経過。営業していない時は None。
    pub playing: Option<u32>,
    pub hurry: bool,
    pub clock: u32,
    /// 棚へ缶を入れた直後の揺れ (棚, 残りステップ)。
    pub thud: Option<(usize, u32)>,
    pub size: Cell<(f32, f32)>,
}

fn scramble(seed: u32, a: u32, b: u32) -> Rng {
    let mut h = seed ^ a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    Rng::new(h ^ (h >> 15))
}

fn time_at(playing: u32) -> f32 {
    (playing as f32 - (WALK + STAND) as f32) / DAY_STEPS as f32
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut machines: [Option<Machine>; PLACES] = Default::default();
        machines[0] = Some(Machine::default());
        Self {
            day: 0,
            money: START_MONEY,
            opening: START_MONEY,
            known: std::array::from_fn(|i| SHELF[i].unlock == 0),
            machines,
            visited: [false; PLACES],
            ready: FIRST_DAYS,
            seed,
            today: 0,
            view: View::At(0),
            chosen: None,
            held: None,
            playing: None,
            hurry: false,
            clock: 0,
            thud: None,
            size: Cell::new((99.0, 144.0)),
        }
    }

    // ── 天気と人出 ────────────────────────────────────────

    /// その日の天気。暑い週と寒い週が入れ替わりながら来る。
    pub fn sky(&self, day: u32) -> Sky {
        if day == 0 {
            return Sky::Mild;
        }
        let mut rng = scramble(self.seed, day, 101);
        let phase = (self.seed % 97) as f32 / 97.0;
        let heat = ((day as f32 / 9.5 + phase) * TAU).sin() + rng.range(-0.5, 0.5);
        match (heat, rng.unit()) {
            (h, r) if h < -0.45 && r < 0.35 => Sky::Snow,
            (h, _) if h < -0.45 => Sky::Cold,
            (_, r) if r < 0.20 => Sky::Rain,
            (h, _) if h > 0.45 => Sky::Hot,
            _ => Sky::Mild,
        }
    }

    /// 予報。翌日は当たり、先の日ほど外れる。
    pub fn forecast(&self, ahead: u32) -> Sky {
        let mut rng = scramble(self.seed, self.day, 200 + ahead);
        let miss = [0.0, 0.25, 0.45][ahead.min(2) as usize];
        if rng.unit() < miss {
            self.sky(self.day + ahead + 40 + rng.below(9) as u32)
        } else {
            self.sky(self.day + ahead)
        }
    }

    pub fn weekend(day: u32) -> bool {
        day % 7 >= 5
    }

    /// 縁日の立つ場所。台のある所にだけ立つ。
    pub fn festival(&self, day: u32) -> Option<usize> {
        let mut rng = scramble(self.seed, day, 301);
        let place = rng.below(PLACES);
        (day > 2 && rng.unit() < 0.45 && self.machines[place].is_some()).then_some(place)
    }

    /// その場所にその日通りかかる人数の見込み。
    pub fn crowd(&self, place: usize, day: u32) -> f32 {
        let p = &TOWN[place];
        let week = if Self::weekend(day) { p.weekend } else { 1.0 };
        let fair = if self.festival(day) == Some(place) { 1.9 } else { 1.0 };
        let (fans, draw) = self.machines[place].as_ref().map_or((0.0, 0.0), |m| {
            let lures = m.slots.iter().filter(|s| s.left > 0).filter_map(|s| s.item);
            (m.fans() as f32 * 0.12, lures.map(|i| SHELF[i].draw).fold(0.0, f32::max))
        });
        p.crowd * p.by_sky[self.sky(day) as usize] * week * fair * (1.0 + fans) * (1.0 + draw)
    }

    /// その日の客の並び。`dice` を変えると同じ条件の別の1日になる。
    pub fn guests(&self, place: usize, day: u32, dice: u32) -> Vec<Guest> {
        let mut rng = scramble(self.seed ^ dice, day, 400 + place as u32);
        let sky = self.sky(day);
        let mut mix = TOWN[place].mix;
        if self.festival(day) == Some(place) {
            mix[1] += 3.0;
            mix[4] += 4.0;
        }
        let total: f32 = mix.iter().sum();
        let count = (self.crowd(place, day) * rng.range(0.9, 1.1)).round() as usize;
        let machine = self.machines[place].as_ref();
        let wishes = machine.map_or(&[][..], |m| &m.wishes);
        let stale = machine.map_or([0; GOODS], |m| m.stale);
        let mut all: Vec<Guest> = (0..count + wishes.len())
            .map(|i| {
                let wish = wishes.get(i).copied();
                let mut pick = rng.unit() * total;
                let by_chance = (0..PEOPLE).find(|&k| {
                    pick -= mix[k];
                    pick < 0.0
                });
                let person = wish.map_or(by_chance.unwrap_or(0), |w| w.0);
                let taste = std::array::from_fn(|item| {
                    craving(person, place, sky, item) - stale[item] as f32 * BORED + rng.range(-WHIM, WHIM)
                });
                let favorite = (0..GOODS).max_by(|&a, &b| taste[a].total_cmp(&taste[b])).unwrap_or(0);
                Guest { at: rng.unit(), person, want: wish.map_or(favorite, |w| w.1), again: wish.is_some(), parched: rng.unit() < PARCHED, taste }
            })
            .collect();
        all.sort_by(|a, b| a.at.total_cmp(&b.at));
        all
    }

    // ── 1日を回す ─────────────────────────────────────────

    pub fn can_open(&self) -> bool {
        self.playing.is_none() && self.ready > 0 && self.machines.iter().flatten().any(|m| m.cans() > 0)
    }

    pub fn open_shop(&mut self) -> bool {
        if !self.can_open() {
            return false;
        }
        self.ready -= 1;
        self.run_day();
        self.replay();
        true
    }

    /// 早回しを始める。台の無い場所を見ていたら、客の来る所へ移る。
    fn replay(&mut self) {
        self.playing = Some(0);
        if matches!(self.view, View::At(p) if self.machines[p].is_none()) {
            self.go(if self.owned() > 1 { View::Town } else { View::At(0) });
        }
    }

    pub fn go(&mut self, view: View) {
        (self.view, self.chosen, self.held) = (view, None, None);
    }

    /// 1日ぶんの客をさばく。結果はすぐ確定し、画面は後から早回しで追いかける。
    pub fn run_day(&mut self) {
        let day = self.day;
        self.opening = self.money;
        for place in 0..PLACES {
            if self.machines[place].is_none() {
                continue;
            }
            let guests = self.guests(place, day, 0);
            let Some(m) = &mut self.machines[place] else { continue };
            m.before = m.slots;
            m.visits = serve(&guests, &mut m.slots);
            for (i, days) in m.stale.iter_mut().enumerate() {
                let shown = m.before.iter().any(|s| s.item == Some(i) && s.left > 0);
                *days = if shown { (*days + 1).min(BORED_MAX) } else { days.saturating_sub(2) };
            }
            m.love += m.visits.iter().filter(|v| v.happy()).count() as f32;
            m.wishes = m.visits.iter().filter(|v| v.got.is_none()).map(|v| (v.person, v.want)).rev().take(WISHES).collect();
            self.money += m.visits.iter().map(|v| v.paid).sum::<u32>();
        }
        self.day += 1;
        self.visited = [false; PLACES];
        (self.held, self.hurry) = (None, false);
        self.rescue();
    }

    /// 仕入れも在庫も尽きると何もできなくなるので、棚1つぶんだけ残す。
    fn rescue(&mut self) {
        let cans: u32 = self.machines.iter().flatten().map(Machine::cans).sum();
        if cans == 0 && self.money < RESCUE {
            self.money = RESCUE;
        }
    }

    /// 端末の日付が進んでいたら、留守のぶんの店を回す。
    pub fn greet(&mut self, today: u32) {
        // 端末の日付が戻った時は、新しい日付から数え直す。
        if self.today == 0 || today <= self.today {
            self.today = today;
            return;
        }
        let absent = today - self.today;
        self.today = today;
        if self.machines.iter().flatten().all(|m| m.cans() == 0) {
            self.ready = self.ready.max(1);
            self.rescue();
            return;
        }
        for _ in 0..absent.min(MAX_AWAY) {
            self.run_day();
        }
        if self.owned() > 1 {
            self.go(View::Town);
        }
        self.replay();
    }

    pub fn owned(&self) -> usize {
        self.machines.iter().flatten().count()
    }

    pub fn complete(&self) -> bool {
        self.owned() == PLACES && self.known.iter().all(|&k| k)
    }

    /// 直前の1日のうち、時刻 `now` までのぶん。
    pub fn tally(&self, place: Option<usize>, now: f32) -> Tally {
        let mut t = Tally::default();
        for (_, m) in self.machines.iter().enumerate().filter(|(i, _)| place.is_none_or(|p| p == *i)) {
            for v in m.iter().flat_map(|m| &m.visits).filter(|v| v.at <= now) {
                t.earned += v.paid;
                match v.got {
                    Some(_) => t.sold += 1,
                    None => t.missed += 1,
                }
            }
        }
        t
    }

    /// 早回しの中の時刻。営業していない時は1日の終わり。
    pub fn shown_time(&self) -> f32 {
        self.playing.map_or(f32::MAX, time_at)
    }

    /// 上の数字に使う時刻。文字が1つ変わるとブラウザは画面全体を塗り直すので、
    /// 数字だけは間を空けて進める。
    pub fn board_time(&self) -> f32 {
        self.playing.map_or(f32::MAX, |p| time_at(p / BOARD_STEPS * BOARD_STEPS))
    }

    pub fn shown_money(&self) -> u32 {
        if self.playing.is_some() { self.opening + self.tally(None, self.board_time()).earned } else { self.money }
    }

    pub fn shown_slots(&self, place: usize) -> [Slot; SLOTS] {
        let Some(m) = &self.machines[place] else { return Default::default() };
        if self.playing.is_none() {
            return m.slots;
        }
        let (now, mut slots) = (self.shown_time(), m.before);
        for v in m.visits.iter().filter(|v| v.got.is_some() && v.at <= now) {
            slots[v.slot].left = slots[v.slot].left.saturating_sub(1);
        }
        slots
    }

    // ── 決める ────────────────────────────────────────────

    pub fn trips_left(&self) -> u32 {
        TRIPS - (self.visited.iter().filter(|&&v| v).count() as u32).min(TRIPS)
    }

    /// 今日その台に触れるか。
    pub fn reachable(&self, place: usize) -> bool {
        self.playing.is_none() && self.machines[place].is_some() && (self.visited[place] || self.trips_left() > 0)
    }

    /// 棚を入れ替えて満たす。前の缶は仕入れ値で引き取る。
    pub fn place_can(&mut self, place: usize, slot: usize, item: usize) -> bool {
        if !self.reachable(place) || !self.known[item] {
            return false;
        }
        let Some(m) = &mut self.machines[place] else { return false };
        let old = m.slots[slot];
        let kept = if old.item == Some(item) { old.left } else { 0 };
        let back = old.item.map_or(0, |i| (old.left - kept) * SHELF[i].cost);
        let cost = SHELF[item].cost;
        let add = m.depth().saturating_sub(kept).min((self.money + back) / cost);
        if add == 0 {
            return false;
        }
        self.money = self.money + back - add * cost;
        m.slots[slot] = Slot { item: Some(item), left: kept + add };
        self.visited[place] = true;
        true
    }

    pub fn refill_cost(&self, place: usize) -> u32 {
        let Some(m) = &self.machines[place] else { return 0 };
        m.slots.iter().filter_map(|s| s.item.map(|i| m.depth().saturating_sub(s.left) * SHELF[i].cost)).sum()
    }

    /// いま並んでいる缶を、金の続くだけ満たす。
    pub fn refill(&mut self, place: usize) -> bool {
        if self.refill_cost(place) == 0 || !self.reachable(place) {
            return false;
        }
        let mut any = false;
        for slot in 0..SLOTS {
            let short = self.machines[place].as_ref().and_then(|m| m.slots[slot].item.filter(|_| m.slots[slot].left < m.depth()));
            any |= short.is_some_and(|item| self.place_can(place, slot, item));
        }
        any
    }

    pub fn buy_place(&mut self, place: usize) -> bool {
        let price = TOWN[place].price;
        if self.playing.is_some() || self.machines[place].is_some() || self.money < price {
            return false;
        }
        self.money -= price;
        self.machines[place] = Some(Machine::default());
        self.rescue();
        true
    }

    pub fn learn(&mut self, item: usize) -> bool {
        let price = SHELF[item].unlock;
        if self.playing.is_some() || self.known[item] || self.money < price {
            return false;
        }
        self.money -= price;
        self.known[item] = true;
        self.rescue();
        true
    }

    // ── 手触り ────────────────────────────────────────────

    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        self.thud = self.thud.and_then(|(i, n)| (n > 1).then_some((i, n - 1)));
        if let Some(at) = self.playing {
            self.advance(at);
        }
        let view = self.size.get();
        let (x, y) = (touch.x * view.0, touch.y * view.1);
        match self.view {
            View::Town => {
                if touch.pressed {
                    if let Some(i) = (0..PLACES).find(|&i| inside(tile(view, i), x, y)) {
                        self.go(View::At(i));
                        sound::play(sound::CLICK);
                    }
                }
            }
            View::At(place) => self.handle(place, touch, view, x, y),
        }
    }

    fn advance(&mut self, at: u32) {
        let speed = if self.hurry { 4 } else { 1 };
        let next = at + speed;
        let sold = self.tally(None, self.shown_time()).sold;
        self.playing = Some(next);
        if self.tally(None, self.shown_time()).sold > sold && (at / 6) != (next / 6) {
            sound::play(sound::EMBER);
        }
        if next >= DAY_STEPS + 2 * WALK + STAND {
            self.playing = None;
            sound::play(sound::LEVEL_UP);
        }
    }

    fn handle(&mut self, place: usize, touch: Touch, view: (f32, f32), x: f32, y: f32) {
        if self.playing.is_some() || self.machines[place].is_none() {
            self.held = None;
            return;
        }
        let over = |x: f32, y: f32| (0..SLOTS).find(|&i| near(slot_at(view, i), x, y, 9.5, 11.5));
        if touch.pressed {
            if let Some(item) = (0..GOODS).find(|&i| near(tray_at(view, i), x, y, 8.2, 12.5)) {
                self.chosen = Some(item);
                if self.known[item] {
                    self.held = Some(Held { item, x, y, start: (x, y), moved: false });
                }
                sound::play(sound::CLICK);
            } else if let (Some(slot), Some(item)) = (over(x, y), self.chosen.filter(|&i| self.known[i])) {
                self.drop_in(place, slot, item);
            }
        }
        if let Some(h) = &mut self.held {
            if touch.down {
                (h.x, h.y) = (x, y);
                h.moved |= (x - h.start.0).hypot(y - h.start.1) > 4.0;
            }
            if touch.released || !touch.down {
                let h = *h;
                self.held = None;
                // 指の腹の下に缶が隠れるので、少し上に描いている。落とす場所もそこで見る。
                if let Some(slot) = over(h.x, h.y - LIFT).filter(|_| h.moved) {
                    self.drop_in(place, slot, h.item);
                }
            }
        }
    }

    fn drop_in(&mut self, place: usize, slot: usize, item: usize) {
        if self.place_can(place, slot, item) {
            self.thud = Some((slot, 14));
            sound::play(sound::PURCHASE);
        } else {
            sound::play(sound::ERROR);
        }
    }
}

/// 客を順にさばく。欲しい物が無ければ近い物で済ませ、それも無ければ帰る。
pub fn serve(guests: &[Guest], slots: &mut [Slot; SLOTS]) -> Vec<Visit> {
    guests
        .iter()
        .map(|g| {
            let want = g.taste[g.want];
            let worth = |i: usize| if i == g.want { f32::MAX } else { g.taste[i] };
            let best = (0..SLOTS)
                .filter(|&s| slots[s].left > 0)
                .filter_map(|s| slots[s].item.map(|i| (s, i)))
                .filter(|&(_, i)| i == g.want || (!g.again && (g.parched || g.taste[i] >= want - SETTLE)))
                .max_by(|a, b| worth(a.1).total_cmp(&worth(b.1)));
            let mut visit = Visit { at: g.at, person: g.person, want: g.want, again: g.again, got: None, slot: 0, paid: 0 };
            if let Some((slot, item)) = best {
                slots[slot].left -= 1;
                // 待っていた物が並んでいた客は、礼に倍を払う。
                let times = if g.again { 2 } else { 1 };
                (visit.got, visit.slot, visit.paid) = (Some(item), slot, SHELF[item].price * times);
            }
            visit
        })
        .collect()
}

// ── 置き場所 (点の座標) ─────────────────────────────────────

/// つまんだ缶を指より上に描くぶん。
pub const LIFT: f32 = 10.0;
/// 場所の画面の下に敷く、缶の棚の高さ。
pub const TRAY: f32 = 52.0;
/// 町の画面の上に敷く、予報の帯の高さ。
pub const BAND: f32 = 26.0;

type Box4 = (f32, f32, f32, f32);

fn inside((x, y, w, h): Box4, px: f32, py: f32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

fn near((x, y): (f32, f32), px: f32, py: f32, rx: f32, ry: f32) -> bool {
    (px - x).abs() < rx && (py - y).abs() < ry
}

/// 町の画面での各場所の枠 (左, 上, 幅, 高さ)。
pub fn tile((w, h): (f32, f32), i: usize) -> Box4 {
    let (tw, th) = (w / 2.0, (h - BAND) / 3.0);
    ((i % 2) as f32 * tw, BAND + (i / 2) as f32 * th, tw, th)
}

/// 自販機の枠 (左, 上, 幅, 高さ)。
pub fn cabinet((w, h): (f32, f32)) -> Box4 {
    let ground = h - TRAY - 6.0;
    let tall = 76.0_f32.min(ground - 8.0);
    ((w - 62.0 - (w - 99.0).max(0.0) * 0.4).floor(), (ground - tall).floor(), 60.0, tall)
}

pub fn slot_at(view: (f32, f32), i: usize) -> (f32, f32) {
    let (x, y, w, h) = cabinet(view);
    let gap = (h - 14.0) / 5.0 * 2.0;
    (x + w / 2.0 + ((i % 3) as f32 - 1.0) * 18.5, y + 8.0 + gap * (0.5 + (i / 3) as f32))
}

pub fn tray_at((w, h): (f32, f32), i: usize) -> (f32, f32) {
    let pitch = (w / 6.0).min(19.0);
    let left = (w - pitch * 6.0) / 2.0;
    (left + pitch * (0.5 + (i % 6) as f32), h - TRAY + 13.0 + 25.0 * (i / 6) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stocked(items: [usize; SLOTS]) -> State {
        let mut s = State::new(11);
        s.money = 50_000;
        for (slot, item) in items.into_iter().enumerate() {
            assert!(s.place_can(0, slot, item));
        }
        s
    }

    #[test]
    fn swapping_a_shelf_gives_back_the_old_cans_and_costs_only_the_new() {
        let mut s = State::new(1);
        let start = s.money;
        assert!(s.place_can(0, 0, 0));
        assert_eq!(s.money, start - DEPTH * SHELF[0].cost);
        assert!(s.place_can(0, 0, 2));
        assert_eq!(s.money, start - DEPTH * SHELF[2].cost);
        assert!(!s.place_can(0, 0, 2), "満ちた棚には何も起きない");
        assert!(!s.place_can(0, 1, GOODS - 1), "まだ仕入れられない缶");
    }

    #[test]
    fn the_truck_reaches_three_places_a_day() {
        let mut s = State::new(1);
        s.money = 1_000_000;
        (1..PLACES).for_each(|p| assert!(s.buy_place(p)));
        (0..3).for_each(|p| assert!(s.place_can(p, 0, 0)));
        assert!(!s.place_can(3, 0, 0));
        assert!(s.place_can(1, 1, 1), "もう行った所は何度でも触れる");
        s.run_day();
        assert!(s.place_can(3, 0, 0));
    }

    #[test]
    fn the_replay_ends_on_exactly_what_the_day_settled() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        let before = s.money;
        assert!(s.open_shop());
        assert_eq!((s.shown_money(), s.shown_slots(0)[0].left), (before, DEPTH));
        let settled = s.machines[0].as_ref().unwrap().slots;
        while s.playing.is_some_and(|p| p + 1 < DAY_STEPS + 2 * WALK + STAND) {
            s.step(Touch::default());
        }
        assert_eq!((s.shown_money(), s.shown_slots(0)), (s.money, settled));
        s.step(Touch::default());
        assert!(s.playing.is_none() && s.money > before);
    }

    #[test]
    fn someone_who_left_empty_handed_returns_and_pays_double_for_it() {
        let mut s = State::new(3);
        s.money = 50_000;
        s.machines[0].as_mut().unwrap().wishes = vec![(1, 2)];
        assert!(s.place_can(0, 0, 2));
        let guests = s.guests(0, s.day, 0);
        assert_eq!(guests.iter().filter(|g| g.again && g.want == 2).count(), 1);
        s.run_day();
        let v = s.machines[0].as_ref().unwrap().visits.iter().find(|v| v.again).copied().unwrap();
        assert_eq!((v.got, v.paid), (Some(2), SHELF[2].price * 2));
    }

    #[test]
    fn cans_left_on_the_shelf_grow_stale_and_recover_away_from_it() {
        let mut s = stocked([0, 0, 0, 0, 0, 0]);
        s.run_day();
        s.run_day();
        assert_eq!(s.machines[0].as_ref().unwrap().stale[0], 2);
        (0..SLOTS).for_each(|i| assert!(s.place_can(0, i, 1)));
        s.run_day();
        assert_eq!(s.machines[0].as_ref().unwrap().stale[0], 0);
    }

    #[test]
    fn days_away_run_the_shop_without_ever_leaving_the_player_broke() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.greet(100);
        assert_eq!(s.day, 0, "初めて開いた日は留守ではない");
        s.greet(107);
        assert_eq!((s.day, s.playing), (MAX_AWAY, Some(0)));

        for way in 0..3 {
            let mut poor = State::new(5);
            poor.today = 100;
            match way {
                0 => {
                    poor.money = 0;
                    poor.run_day();
                }
                1 => {
                    poor.money = SHELF[4].unlock + 10;
                    assert!(poor.learn(4));
                }
                _ => {
                    poor.money = 0;
                    poor.greet(101);
                }
            }
            assert!(poor.place_can(0, 0, 0) && poor.can_open(), "{way}");
        }
    }

    #[test]
    fn the_replay_is_shown_where_the_customers_are() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.go(View::At(1));
        assert!(s.open_shop());
        assert_eq!(s.view, View::At(0));

        // 棚をつまんだまま場所を離れても、次の日が止まらない。
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.held = Some(Held { item: 0, x: 0.0, y: 0.0, start: (0.0, 0.0), moved: true });
        s.go(View::Town);
        assert!(s.held.is_none());
    }

    #[test]
    fn a_can_dragged_from_the_tray_lands_on_the_shelf_at_any_size() {
        for size in [(96.0, 138.0), (99.0, 186.0), (120.0, 210.0), (99.0, 120.0)] {
            let mut s = State::new(1);
            s.size.set(size);
            let touch = |(x, y): (f32, f32), down, pressed, released| Touch { x: x / size.0, y: y / size.1, down, pressed, released };
            let (from, to) = (tray_at(size, 1), slot_at(size, 4));
            s.step(touch(from, true, true, false));
            let to = (to.0, to.1 + LIFT);
            s.step(touch(to, true, false, false));
            s.step(touch(to, false, false, true));
            assert_eq!(s.machines[0].as_ref().unwrap().slots[4].item, Some(1), "{size:?}");
            // 選んでから棚を押しても置ける。
            s.step(touch(slot_at(size, 0), true, true, false));
            assert_eq!(s.machines[0].as_ref().unwrap().slots[0].item, Some(1), "{size:?}");
        }
    }
}
