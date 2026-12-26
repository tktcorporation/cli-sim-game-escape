//! 自販機 — 遊びの芯 (純粋なロジック)。
//!
//! 店は閉まらない。客は途切れず来て、日は5分でひと回りし、軽トラが勝手に補充して
//! 回る。離れている間も同じ速さで進むので、人が決めるのは「何を並べるか」と
//! 「金を何に使うか」だけになる。
//!
//! 数字の刻みは2つある。日の巡り (`SUN`) は眺めている間に景色が変わる速さ、
//! 空模様 (`sky`) は次に開くまでの長さに合わせてある。並べ方の当たり外れは
//! 空模様で決まるので、出かける前に予報を見て並べておけば、張りつかなくてよい。

use std::cell::Cell;
use std::f32::consts::TAU;

use crate::games::proto::{Rng, Touch};
use crate::sound;

use super::goods::{about, craving, Sky, Town, FIRST_GOODS, GOODS, GOOD_COST, PEOPLE, PLACES, RANGE, SHELF, SITES, SITE_COST, TILES, TOWNS, TRUCK_COST};

pub const SLOTS: usize = 6;
/// 1つの棚に入る本数。人が寄る台ほど深くなる。
const DEPTH: u32 = 8;
pub const MAX_DEPTH: u32 = DEPTH + FANS.len() as u32;
/// 缶を替えた棚にすぐ入る本数。残りは軽トラが運んでくる。
const BY_HAND: u32 = 4;
const STEP: f32 = 1.0 / 60.0;
/// 日がひと回りする秒数。1回開いて眺める1〜2分の間に、景色がはっきり変わる長さ。
pub const SUN: f32 = 300.0;
/// 空模様が続く長さ。始めたばかりは短く、1日数回開く頃には2時間に落ち着く。
const FIRST_SKY: f64 = 240.0;
const SKY_GROWTH: f64 = 1.6;
pub const LONG_SKY: f64 = 7_200.0;
/// 空が移り変わるのにかける秒数。
const TURN: f64 = 8.0;
/// 歩いて来る / 自販機の前に立つ、にかける秒数。
pub const WALK: f32 = 1.5;
pub const STAND: f32 = 0.9;
/// 人出の目安1あたりの、1分に来る人数。
const PER_MINUTE: f32 = 0.68;
/// 軽トラが1か所を回るのにかける秒数。
const LEG: f32 = 45.0;
/// 軽トラが着く / 積み終える / 出ていく時刻。
pub const DOCK: (f32, f32, f32) = (1.8, 3.6, 5.4);
pub const MAX_TRUCKS: usize = 1 + TRUCK_COST.len();
/// 一番欲しい物との差がこれ以内なら、別の物で済ませる。
const SETTLE: f32 = 0.35;
/// 好みの気まぐれの幅。
const WHIM: f32 = 0.5;
/// のどが渇いていて、並んでいる中で一番ましな物を買う客の割合。
const PARCHED: f32 = 0.15;
/// 買えずに、台のそばで待っている客の上限。
pub const WISHES: usize = 2;
/// 待つ客が次に現れるまでの秒数。短いと、張りついて入れ替え続けるほど得になる。
pub const WISH_REST: f32 = 600.0;
const FIRST_WISH: f32 = 15.0;
/// 待っていた客が払う倍率と、ひいきになる度合い。
pub const THANKS: u64 = 10;
const THANKS_LOVE: f32 = 25.0;
/// 同じ台に並べ続けた缶は、`LONG_SKY` ごとにこの段だけ見飽きられる。
const BORED: f32 = 0.13;
pub const BORED_MAX: f32 = 5.0;
const FANS: [f32; 5] = [80.0, 1_000.0, 5_000.0, 20_000.0, 60_000.0];
/// 人が寄るようになった台の、1段ごとの客単価と人出の伸び。
const FAN_PAY: f32 = 0.10;
const FAN_CROWD: f32 = 0.05;
/// 次の町で上がる、売値と物価。
const PAY_GROWTH: u64 = 3;
/// 当たりの灯りが棚を回る順。
const RING: [usize; SLOTS] = [0, 1, 2, 5, 4, 3];
/// 台の前で眺めていると、買い物のたびにこの間を空けて「当たり」が回る (秒)。
const FIRST_SPIN: f32 = 12.0;
const SPIN_REST: (f32, f32) = (32.0, 55.0);
/// 灯りが1つ進むのにかける秒数。続けて当てるほど速くなる。
const HOP: f32 = 0.21;
const HASTE: f32 = 0.88;
pub const STREAK_MAX: u32 = 5;
/// 灯りが次へ移った直後に押した指は、前の棚を狙っていたとみなす (秒)。
const GRACE: f32 = 0.06;
/// 灯りが出た直後と消えた直後に、押した指の狙いを取り違えないための間 (秒)。
const EASE: f32 = 0.35;
/// 止めなければ消えるまでの秒数と、止めた後に見せる秒数。
const SPIN_LIFE: f32 = 7.0;
pub const SPIN_SHOW: f32 = 1.3;
/// 当てた時に駆けてくる友だちの数と、続けて当てるごとに増える数。
const FRIENDS: u32 = 3;
/// 留守の計算をさかのぼる上限。
const MAX_AWAY: f64 = 14.0 * 86_400.0;
/// これより長い留守は、戻った時に売上を見せる。
const HAUL_FROM: f64 = 120.0;
pub const HAUL_STEPS: u32 = 170;
/// 直近の売上を数える升。1つが10秒で、先頭がいま埋めている升。
const RECENT: usize = 7;
const RECENT_STEPS: u32 = 600;
/// 上の所持金と「毎分」を書き換える間隔。文字が1つ変わるとブラウザは画面全体を塗り直すので、
/// 売れるたびには書き換えない。
const BOARD_STEPS: u32 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slot {
    pub item: Option<usize>,
    pub left: u32,
}

/// 通りかかった客1人の好み。
#[derive(Clone, Copy, Debug)]
pub struct Guest {
    pub person: usize,
    pub want: usize,
    /// 好みから外れても何か買う。
    parched: bool,
    taste: [f32; GOODS],
}

/// 画面の中を歩いている客。
#[derive(Clone, Copy, Debug)]
pub struct Walker {
    pub guest: Guest,
    pub t: f32,
    pub lane: u32,
    pub right: bool,
    pub got: Option<usize>,
    /// 待っていた缶が並んで、買いに来た客。
    pub again: bool,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub slots: [Slot; SLOTS],
    /// 欲しい物が買えた客 (と、最初の1人) の累計。増えるほど人が寄る。
    pub love: f32,
    /// 買えずに待っている客 (誰が、何を)。
    pub wishes: Vec<(usize, usize)>,
    pub walkers: Vec<Walker>,
    /// 缶ごとの、見飽きられた度合い。並べている間は増え、外すと戻る。
    pub stale: [f32; GOODS],
    pub recent: [u64; RECENT],
    /// 手で缶を足した棚。次に軽トラが来るまで、入れ替えても増えない。
    handed: [bool; SLOTS],
    /// 棚を替えたので、軽トラに先に寄ってほしい。
    called: bool,
    /// 最後に補充された時刻。
    stocked: f64,
    due: f32,
    /// 待つ客が次に現れるまでの秒数。
    pub rest: f32,
    passed: u32,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            slots: Default::default(),
            love: 0.0,
            wishes: vec![],
            walkers: vec![],
            stale: [0.0; GOODS],
            recent: [0; RECENT],
            handed: [false; SLOTS],
            called: false,
            stocked: 0.0,
            due: 0.5,
            rest: FIRST_WISH,
            passed: 0,
        }
    }
}

impl Machine {
    pub fn fans(&self) -> usize {
        FANS.iter().filter(|&&f| self.love >= f).count()
    }

    pub fn depth(&self) -> u32 {
        DEPTH + self.fans() as u32
    }

    pub fn empty(&self) -> bool {
        self.slots.iter().all(|s| s.item.is_none())
    }

    fn fill(&mut self) {
        let depth = self.depth();
        self.slots.iter_mut().filter(|s| s.item.is_some()).for_each(|s| s.left = depth);
        self.handed = [false; SLOTS];
    }

    /// 買えなかった客が、その場で待つか。並んでいる缶は次の補充で買えるので待たない。
    /// まだ仕入れられない缶を待つ客は1人までにして、いま応えられる客の場所を空ける。
    fn waits_for(&self, want: usize, known: &[bool; GOODS]) -> bool {
        self.rest <= 0.0
            && self.wishes.len() < WISHES
            && self.slots.iter().all(|s| s.item != Some(want))
            && self.wishes.iter().all(|w| w.1 != want && (known[w.1] || known[want]))
    }

    fn wear(&mut self, secs: f64) {
        let days = (secs / LONG_SKY) as f32;
        for (i, stale) in self.stale.iter_mut().enumerate() {
            let shown = self.slots.iter().any(|s| s.item == Some(i));
            *stale = (*stale + if shown { days } else { -2.0 * days }).clamp(0.0, BORED_MAX);
        }
    }
}

/// 補充に回る軽トラ。`t` は今の行き先へ向かい始めてからの秒数。
#[derive(Clone, Copy, Debug)]
pub struct Truck {
    pub site: usize,
    pub t: f32,
}

/// 留守の間の売上。戻った時に、台から湧く金で見せる。
#[derive(Clone, Copy, Debug)]
pub struct Haul {
    pub by: [u64; PLACES],
    pub secs: f64,
    pub age: u32,
}

impl Haul {
    pub fn total(&self) -> u64 {
        self.by.iter().sum()
    }
}

/// 買い物のおまけに回る「当たり」。灯りが買われた缶の棚に来た時に止めると、
/// 友だちが駆けてくる。放っておいても何も失わない。
#[derive(Clone, Copy, Debug)]
pub struct Spin {
    pub goal: usize,
    /// 買われた缶。友だちも同じ物を買う。
    item: usize,
    /// 灯りが進んだ数。
    at: f32,
    /// 続けて当てた数で決まる、1つ進む秒数。
    hop: f32,
    age: f32,
    /// 止めてからの秒数と、当たったか。
    pub shown: Option<(f32, bool)>,
}

impl Spin {
    /// いま灯っている棚。
    pub fn lit(&self) -> usize {
        RING[self.at as usize % SLOTS]
    }

    fn hits(&self) -> bool {
        let before = RING[(self.at - GRACE / self.hop).max(0.0) as usize % SLOTS];
        self.lit() == self.goal || before == self.goal
    }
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

/// 金の使い道。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buy {
    Good(usize),
    Site(usize),
    Truck,
}

pub struct State {
    /// この町で過ぎた秒数。天気も日の巡りもここから決まる。
    pub time: f64,
    pub money: u64,
    /// いくつめの町か。
    pub town: u32,
    pub known: [bool; GOODS],
    pub machines: [Option<Machine>; PLACES],
    pub trucks: Vec<Truck>,
    /// 天気を決める種。
    pub seed: u32,
    pub view: View,
    pub chosen: Option<usize>,
    pub held: Option<Held>,
    pub haul: Option<Haul>,
    /// 町をゆずるボタンを1度押してからの残りステップ。
    pub leaving: u32,
    pub clock: u32,
    /// 棚へ缶を入れた直後の揺れ (棚, 残りステップ)。
    pub thud: Option<(usize, u32)>,
    pub spin: Option<Spin>,
    /// 次の「当たり」が回るまでの秒数。
    luck: f32,
    /// 灯りが消えた直後の、棚を触らせない残り秒数。
    calm: f32,
    /// 続けて当てた数。
    pub streak: u32,
    /// 「当たり」を止めたことがあるか。無いうちは指の絵で見せる。
    pub lucky: bool,
    pub size: Cell<(f32, f32)>,
    /// 上に出している所持金と、場所ごとの直近1分の売上。
    board: (u64, [u64; PLACES]),
    /// 最後に買い物をした時の `clock`。
    bought: u32,
    rng: Rng,
}

fn scramble(seed: u32, a: u32, b: u32) -> Rng {
    let mut h = seed ^ a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    Rng::new(h ^ (h >> 15))
}

/// 空模様の番号・始まり・長さ。
fn spell_at(time: f64) -> (u32, f64, f64) {
    let (mut i, mut start, mut len) = (0, 0.0, FIRST_SKY);
    while len < LONG_SKY {
        if time < start + len {
            return (i, start, len);
        }
        start += len;
        len = (len * SKY_GROWTH).min(LONG_SKY);
        i += 1;
    }
    let more = ((time - start) / LONG_SKY).max(0.0) as u32;
    (i + more, start + more as f64 * LONG_SKY, LONG_SKY)
}

/// 日の巡りの中の時刻 (0..1、0 が夜明け)。始まりは朝。
pub fn hour(time: f64) -> f32 {
    (time / SUN as f64 + 0.08).fract() as f32
}

impl State {
    pub fn new(seed: u32) -> Self {
        Self::settle(seed, 0)
    }

    /// `town` 番目の町で、台1つから始める。
    pub fn settle(seed: u32, town: u32) -> Self {
        let place = &TOWNS[town as usize % TOWNS.len()];
        let home = place.sites[0];
        let mut machines: [Option<Machine>; PLACES] = Default::default();
        machines[home] = Some(Machine::default());
        Self {
            time: 0.0,
            money: 0,
            town,
            known: std::array::from_fn(|i| place.goods[..FIRST_GOODS].contains(&i)),
            machines,
            trucks: vec![Truck { site: home, t: DOCK.2 }],
            seed,
            view: View::At(home),
            chosen: None,
            held: None,
            haul: None,
            leaving: 0,
            clock: 0,
            thud: None,
            spin: None,
            luck: FIRST_SPIN,
            calm: 0.0,
            streak: 0,
            lucky: false,
            size: Cell::new((99.0, 138.0)),
            board: (0, [0; PLACES]),
            bought: 0,
            rng: scramble(seed, 77, town),
        }
    }

    pub fn place(&self) -> &'static Town {
        &TOWNS[self.town as usize % TOWNS.len()]
    }

    // ── 空と人出 ──────────────────────────────────────────

    /// `i` 番目の空模様。暑い時期と寒い時期が入れ替わりながら来る。
    pub fn sky(&self, i: u32) -> Sky {
        if i == 0 {
            return Sky::Mild;
        }
        let mut rng = scramble(self.seed, i, 101 + self.town);
        let phase = (self.seed % 97) as f32 / 97.0;
        let heat = ((i as f32 / 9.5 + phase) * TAU).sin() + rng.range(-0.5, 0.5) + self.place().heat;
        match (heat, rng.unit()) {
            (h, r) if h < -0.45 && r < 0.35 => Sky::Snow,
            (h, _) if h < -0.45 => Sky::Cold,
            (_, r) if r < self.place().rain => Sky::Rain,
            (h, _) if h > 0.45 => Sky::Hot,
            _ => Sky::Mild,
        }
    }

    pub fn now(&self) -> u32 {
        spell_at(self.time).0
    }

    /// いまの空・前の空・移り変わりの進み (0..1)。
    pub fn air(&self) -> (Sky, Sky, f32) {
        let (i, start, _) = spell_at(self.time);
        (self.sky(i), self.sky(i.saturating_sub(1)), ((self.time - start) / TURN).min(1.0) as f32)
    }

    /// 予報 (空、あと何秒で来るか)。次は当たり、先ほど外れる。
    pub fn forecast(&self, ahead: u32) -> (Sky, f64) {
        let now = self.now();
        let mut rng = scramble(self.seed, now + ahead, 200 + ahead);
        let miss = [0.0, 0.0, 0.2, 0.35][ahead.min(3) as usize];
        let sky = if rng.unit() < miss { self.sky(now + ahead + 40 + rng.below(9) as u32) } else { self.sky(now + ahead) };
        let mut at = self.time;
        for _ in 0..ahead {
            let (_, start, len) = spell_at(at);
            at = start + len + 0.001;
        }
        (sky, at - self.time)
    }

    /// 縁日の立つ場所。台のある所にだけ立つ。
    pub fn festival(&self, i: u32) -> Option<usize> {
        let mut rng = scramble(self.seed, i, 301 + self.town);
        let site = self.place().sites[rng.below(TILES)];
        (i > 1 && rng.unit() < 0.45 && self.machines[site].is_some()).then_some(site)
    }

    /// `i` 番目の空の下での、その場所の人出。
    pub fn crowd(&self, site: usize, i: u32, slots: &[Slot; SLOTS]) -> f32 {
        let p = &SITES[site];
        let fair = if self.festival(i) == Some(site) { 1.6 } else { 1.0 };
        let fans = self.machines[site].as_ref().map_or(0.0, |m| m.fans() as f32 * FAN_CROWD);
        let draw = slots.iter().filter_map(|s| s.item).map(|i| SHELF[i].draw).fold(0.0, f32::max);
        p.crowd * p.by_sky[self.sky(i) as usize] * fair * (1.0 + fans) * (1.0 + draw)
    }

    fn mix(&self, site: usize, i: u32) -> [f32; PEOPLE] {
        let mut mix = SITES[site].mix;
        if self.festival(i) == Some(site) {
            mix[1] += 3.0;
            mix[4] += 4.0;
        }
        mix
    }

    /// 1本の儲けに掛かる倍率 (町の格 × ひいきの多さ)。
    fn worth(&self, m: &Machine) -> f32 {
        PAY_GROWTH.pow(self.town.min(12)) as f32 * (1.0 + FAN_PAY * m.fans() as f32)
    }

    pub fn gain(&self, item: usize) -> u64 {
        SHELF[item].gain as u64 * PAY_GROWTH.pow(self.town.min(12))
    }

    /// 1つの台に補充が来る間隔 (秒)。軽トラは空の台へ寄らないので、缶のある台だけを数える。
    pub fn round(&self) -> f32 {
        let stops = self.machines.iter().flatten().filter(|m| !m.empty()).count();
        LEG * (stops as f32 / self.trucks.len() as f32).max(1.0)
    }

    // ── 店を回す ──────────────────────────────────────────

    /// `secs` 秒ぶんの客を1つの台でさばく。眺めている時と同じ客・同じ棚の決まりで、
    /// 長い留守は日の巡り1つぶんを実際にさばき、残りをその割合で延ばす。
    pub fn trade(&self, site: usize, i: u32, from: f64, secs: f64, dice: u32, slots: &mut [Slot; SLOTS]) -> Trade {
        let Some(m) = &self.machines[site] else { return Trade::default() };
        let mut rng = scramble(self.seed ^ dice, i, 900 + site as u32);
        let mut full = *slots;
        full.iter_mut().filter(|s| s.item.is_some()).for_each(|s| s.left = m.depth());
        let (sky, mix, worth) = (self.sky(i), self.mix(site, i), self.worth(m));
        let total: f32 = mix.iter().sum();
        let per_sec = self.crowd(site, i, slots) * PER_MINUTE / 60.0;
        let span = secs.min(SUN as f64) as f32;
        let round = self.round();
        let (mut out, mut t, mut truck, mut due) = (Trade::default(), 0.0, rng.unit() * round, rng.unit());
        // 客の並びは刻みで決まるので、短い刻みで人出の波をなぞる。
        while t < span {
            let step = 0.5f32.min(span - t);
            t += step;
            if t >= truck {
                *slots = full;
                truck += round;
            }
            let at = hour(from + t as f64);
            let weights: [f32; PEOPLE] = std::array::from_fn(|k| mix[k] * about(k, at));
            let bustle = weights.iter().sum::<f32>();
            due -= per_sec * bustle / total * step;
            while due <= 0.0 {
                due += rng.range(0.4, 1.6);
                let g = guest(&mut rng, &weights, bustle, site, sky, &m.stale, &self.place().goods);
                match serve(&g, slots) {
                    Some(slot) => {
                        let item = slots[slot].item.unwrap_or(0);
                        out.earned += SHELF[item].gain as f64 * worth as f64;
                        out.happy += if item == g.want { 1.0 } else { 0.0 };
                    }
                    None => {
                        out.missed[g.want] += 1.0;
                        out.who[g.want] = g.person;
                    }
                }
            }
        }
        out.stretch((secs / span.max(0.001) as f64) as f32);
        out
    }

    /// 見ていなかった間の店を回す。
    pub fn away(&mut self, secs: f64) {
        let secs = secs.clamp(0.0, MAX_AWAY);
        let mut haul = Haul { by: [0; PLACES], secs, age: 0 };
        let end = self.time + secs;
        // 出かけた時の棚の残りは最初の5分にだけ効く。そこを引き延ばすと、
        // 売り切れのまま出た留守がずっと売り切れになる。
        let mut first = true;
        while self.time < end - 0.001 {
            let (i, start, len) = spell_at(self.time);
            let span = (start + len - self.time).min(end - self.time).min(if first { SUN as f64 } else { f64::MAX }).max(0.001);
            first = false;
            for (site, by) in haul.by.iter_mut().enumerate() {
                let Some(mut slots) = self.machines[site].as_ref().map(|m| m.slots) else { continue };
                let trade = self.trade(site, i, self.time, span, self.time as u32, &mut slots);
                let Some(m) = &mut self.machines[site] else { continue };
                m.slots = slots;
                m.wear(span);
                m.love += trade.happy;
                *by += trade.earned as u64;
                // 目を離しただけなら、通りの客はそのまま歩き続ける。
                if secs >= HAUL_FROM {
                    m.handed = [false; SLOTS];
                    m.walkers.clear();
                }
                m.rest -= span as f32;
                let mut order: Vec<usize> = (0..GOODS).filter(|&k| trade.missed[k] > 0.0).collect();
                order.sort_by(|&a, &b| trade.missed[b].total_cmp(&trade.missed[a]));
                for want in order {
                    if m.waits_for(want, &self.known) {
                        m.wishes.push((trade.who[want], want));
                        m.rest += WISH_REST;
                    }
                }
                m.rest = m.rest.max(0.0);
            }
            self.time += span;
        }
        self.money = self.money.saturating_add(haul.total());
        self.warm_up();
        if secs >= HAUL_FROM && haul.total() > 0 {
            self.haul = Some(haul);
            self.go(if self.owned() > 1 { View::Town } else { self.view });
        }
    }

    /// 眺めている間の1歩。
    fn live(&mut self) {
        self.time += STEP as f64;
        let i = self.now();
        let (sky, at, sold) = (self.sky(i), hour(self.time), &self.place().goods);
        for site in 0..PLACES {
            let Some(shown) = self.machines[site].as_ref().map(|m| m.slots) else { continue };
            let (mix, per_sec) = (self.mix(site, i), self.crowd(site, i, &shown) * PER_MINUTE / 60.0);
            let weights: [f32; PEOPLE] = std::array::from_fn(|k| mix[k] * about(k, at));
            let bustle = weights.iter().sum::<f32>();
            let watched = self.view == View::At(site);
            let Some(mut m) = self.machines[site].take() else { continue };
            let worth = self.worth(&m);
            m.due -= per_sec * bustle / mix.iter().sum::<f32>() * STEP;
            m.rest = (m.rest - STEP).max(0.0);
            m.wear(STEP as f64);
            if self.clock.is_multiple_of(RECENT_STEPS) {
                m.recent.rotate_right(1);
                m.recent[0] = 0;
            }
            if m.due <= 0.0 {
                m.due += self.rng.range(0.4, 1.6);
                m.passed = m.passed.wrapping_add(1);
                let g = guest(&mut self.rng, &weights, bustle, site, sky, &m.stale, sold);
                m.walkers.push(Walker { guest: g, t: 0.0, lane: m.passed, right: m.passed % 4 == 3, got: None, again: false });
            }
            let mut stays = None;
            for (k, w) in m.walkers.iter_mut().enumerate() {
                let arrives = w.t < WALK && w.t + STEP >= WALK;
                w.t += STEP;
                if !arrives || w.again {
                    continue;
                }
                // 新しい台の最初の1人は、並べた物を必ず買う。棚へ入れた手応えをすぐ返す。
                let opening = m.love == 0.0;
                if let Some(slot) = serve(&w.guest, &mut m.slots).or_else(|| opening.then(|| take_any(&mut m.slots)).flatten()) {
                    let item = m.slots[slot].item.unwrap_or(0);
                    let paid = (SHELF[item].gain as f32 * worth).round() as u64;
                    w.got = Some(item);
                    m.love += if opening || item == w.guest.want { 1.0 } else { 0.0 };
                    m.recent[0] += paid;
                    self.money = self.money.saturating_add(paid);
                    if watched {
                        sound::play(sound::EMBER);
                        // 3棚は埋まっていないと、狙う的にならない。
                        if self.luck <= 0.0 && self.spin.is_none() && m.slots.iter().filter(|s| s.item.is_some()).count() >= 3 {
                            let hop = HOP * HASTE.powi(self.streak as i32);
                            // 的のちょうど反対から回り始める。
                            let from = (RING.iter().position(|&k| k == slot).unwrap_or(0) + SLOTS / 2) % SLOTS;
                            self.spin = Some(Spin { goal: slot, item, at: from as f32, hop, age: 0.0, shown: None });
                            self.luck = self.rng.range(SPIN_REST.0, SPIN_REST.1);
                            sound::play(sound::SELECT);
                        }
                    }
                } else {
                    stays = stays.or(Some(k));
                }
            }
            if let Some(k) = stays.filter(|&k| m.waits_for(m.walkers[k].guest.want, &self.known)) {
                m.rest = WISH_REST;
                let w = m.walkers.remove(k);
                m.wishes.push((w.guest.person, w.guest.want));
            }
            m.walkers.retain(|w| w.t < 2.0 * WALK + STAND);
            self.machines[site] = Some(m);
        }
        self.drive();
    }

    /// 「当たり」の灯りを進める。
    fn whirl(&mut self) {
        if self.spin.is_none() && matches!(self.view, View::At(_)) {
            self.luck -= STEP;
        }
        self.calm = (self.calm - STEP).max(0.0);
        let Some(spin) = &mut self.spin else { return };
        let over = match &mut spin.shown {
            Some((t, _)) => {
                *t += STEP;
                *t >= SPIN_SHOW
            }
            None => {
                let before = spin.at as usize;
                spin.at += STEP / spin.hop;
                spin.age += STEP;
                if spin.at as usize != before {
                    sound::play(sound::TICK);
                }
                spin.age >= SPIN_LIFE
            }
        };
        if over {
            self.spin = None;
            self.calm = EASE;
        }
    }

    /// 灯りを止める。当たれば、友だちが同じ缶を買いに駆けてくる。おまけなので、
    /// 棚の残りは減らさない。
    fn stop(&mut self, site: usize) {
        let Some(spin) = self.spin.as_mut().filter(|s| s.shown.is_none()) else { return };
        let (hit, item) = (spin.hits(), spin.item);
        spin.shown = Some((0.0, hit));
        self.lucky = true;
        let worth = self.machines[site].as_ref().map_or(1.0, |m| self.worth(m));
        let Some(m) = self.machines[site].as_mut().filter(|_| hit) else {
            self.streak = 0;
            sound::play(sound::CLICK);
            return;
        };
        let friends = FRIENDS + self.streak;
        self.streak = (self.streak + 1).min(STREAK_MAX);
        let paid = (SHELF[item].gain as f32 * worth).round() as u64 * friends as u64;
        self.money = self.money.saturating_add(paid);
        m.recent[0] += paid;
        m.love += friends as f32;
        let likely = SITES[site].mix.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0);
        for k in 0..friends {
            m.passed = m.passed.wrapping_add(1);
            let person = if k % 2 == 0 { likely } else { self.rng.below(PEOPLE) };
            let guest = Guest { person, want: item, parched: false, taste: [0.0; GOODS] };
            m.walkers.push(Walker { guest, t: WALK * 0.35 - 0.24 * k as f32, lane: k, right: k % 3 == 2, got: Some(item), again: true });
        }
        self.post();
        sound::play(if self.streak >= 3 { sound::VICTORY } else { sound::LEVEL_UP });
    }

    /// 開いた直後にも「毎分」が出るよう、いまの棚の売れ行きで直近1分を埋める。
    pub fn warm_up(&mut self) {
        let i = self.now();
        for site in 0..PLACES {
            let Some(mut slots) = self.machines[site].as_ref().map(|m| m.slots) else { continue };
            let trade = self.trade(site, i, self.time, SUN as f64, 0, &mut slots);
            if let Some(m) = &mut self.machines[site] {
                m.recent = [(trade.earned / SUN as f64 * 10.0) as u64; RECENT];
            }
        }
        self.post();
    }

    /// 上に出す数字を、いまの値に合わせる。
    fn post(&mut self) {
        // いま埋めている升のぶんだけ一番古い升を減らし、いつも60秒ぶんを足す。
        let old = 1.0 - (self.clock % RECENT_STEPS) as f64 / RECENT_STEPS as f64;
        let minute = |m: &Machine| m.recent[..RECENT - 1].iter().sum::<u64>() + (m.recent[RECENT - 1] as f64 * old) as u64;
        self.board = (self.money, std::array::from_fn(|p| self.machines[p].as_ref().map_or(0, minute)));
    }

    fn drive(&mut self) {
        for k in 0..self.trucks.len() {
            let Truck { site, t } = self.trucks[k];
            self.trucks[k].t += STEP;
            let loaded = (DOCK.0 + DOCK.1) / 2.0;
            if t < loaded && t + STEP >= loaded {
                if let Some(m) = &mut self.machines[site] {
                    m.fill();
                    (m.called, m.stocked) = (false, self.time);
                    if self.view == View::At(site) {
                        sound::play(sound::PURCHASE);
                    }
                }
            }
            if t >= LEG {
                let taken: Vec<usize> = self.trucks.iter().filter(|t| t.t < LEG).map(|t| t.site).collect();
                let next = (0..PLACES)
                    .filter(|p| !taken.contains(p))
                    .filter_map(|p| self.machines[p].as_ref().filter(|m| !m.empty()).map(|m| (p, m)))
                    .min_by(|(_, a), (_, b)| b.called.cmp(&a.called).then(a.stocked.total_cmp(&b.stocked)));
                if let Some((p, _)) = next {
                    self.trucks[k] = Truck { site: p, t: 0.0 };
                }
            }
        }
    }

    pub fn owned(&self) -> usize {
        self.machines.iter().flatten().count()
    }

    /// 直近1分の売上。
    pub fn rate(&self, site: Option<usize>) -> u64 {
        site.map_or_else(|| self.board.1.iter().sum(), |p| self.board.1[p])
    }

    /// 上に出す所持金。留守のぶんは、台から湧く金に合わせて数え上げる。
    pub fn shown_money(&self) -> u64 {
        let waiting = self.haul.map_or(0.0, |h| h.total() as f64 * (1.0 - (h.age as f64 / 90.0).min(1.0)));
        self.board.0.saturating_sub(waiting as u64)
    }

    // ── 決める ────────────────────────────────────────────

    pub fn go(&mut self, view: View) {
        (self.view, self.chosen, self.held, self.leaving, self.spin) = (view, None, None, 0, None);
    }

    /// 棚の缶を替える。待っていた客がいれば、その場で買いに来る。
    pub fn put(&mut self, site: usize, slot: usize, item: usize) -> bool {
        if !self.known[item] {
            return false;
        }
        let worth = self.machines[site].as_ref().map_or(1.0, |m| self.worth(m));
        let Some(m) = &mut self.machines[site] else { return false };
        if m.slots[slot].item == Some(item) {
            return false;
        }
        let by_hand = if m.handed[slot] { 0 } else { BY_HAND };
        m.slots[slot] = Slot { item: Some(item), left: m.slots[slot].left.max(by_hand) };
        m.handed[slot] = true;
        m.called = true;
        for k in (0..m.wishes.len()).rev() {
            if m.wishes[k].1 != item {
                continue;
            }
            let (person, want) = m.wishes.remove(k);
            let paid = (SHELF[item].gain as f32 * worth).round() as u64 * THANKS;
            self.money = self.money.saturating_add(paid);
            m.recent[0] += paid;
            m.love += THANKS_LOVE;
            m.slots[slot].left = m.slots[slot].left.saturating_sub(1);
            m.passed = m.passed.wrapping_add(1);
            let guest = Guest { person, want, parched: false, taste: [0.0; GOODS] };
            m.walkers.push(Walker { guest, t: WALK * 0.55, lane: 0, right: false, got: Some(item), again: true });
        }
        self.post();
        true
    }

    fn dear(&self, base: u64) -> u64 {
        base * PAY_GROWTH.pow(self.town.min(12))
    }

    pub fn price(&self, what: Buy) -> Option<u64> {
        let town = self.place();
        let base = match what {
            Buy::Good(g) if !self.known[g] => GOOD_COST[town.goods.iter().position(|&x| x == g)?.checked_sub(FIRST_GOODS)?],
            Buy::Site(p) if self.machines[p].is_none() => SITE_COST[town.sites.iter().position(|&x| x == p)?.checked_sub(1)?],
            Buy::Truck => *TRUCK_COST.get(self.trucks.len() - 1)?,
            _ => return None,
        };
        Some(self.dear(base))
    }

    /// 次に手の届く順の、缶・台・軽トラ。
    pub fn next_buys(&self) -> [Option<Buy>; 3] {
        let town = self.place();
        [
            town.goods.iter().copied().find(|&g| !self.known[g]).map(Buy::Good),
            town.sites.iter().copied().find(|&p| self.machines[p].is_none()).map(Buy::Site),
            (self.trucks.len() < MAX_TRUCKS).then_some(Buy::Truck),
        ]
    }

    /// 場所の画面に出す買い物。台が無ければその場所、あれば選んだ缶か次の缶。
    pub fn offer(&self, site: usize) -> Option<Buy> {
        if self.machines[site].is_none() {
            return Some(Buy::Site(site));
        }
        self.chosen.filter(|&g| !self.known[g]).map(Buy::Good).or(self.next_buys()[0])
    }

    pub fn affords(&self, what: Buy) -> bool {
        self.price(what).is_some_and(|p| self.money >= p)
    }

    pub fn buy(&mut self, what: Buy) -> bool {
        let Some(price) = self.price(what).filter(|&p| self.money >= p) else { return false };
        self.money -= price;
        self.bought = self.clock;
        self.post();
        match what {
            Buy::Good(g) => self.known[g] = true,
            Buy::Site(p) => self.machines[p] = Some(Machine::default()),
            Buy::Truck => self.trucks.push(Truck { site: self.trucks[0].site, t: LEG }),
        }
        true
    }

    pub fn complete(&self) -> bool {
        self.next_buys().iter().all(|b| b.is_none())
    }

    #[cfg(test)]
    pub fn bought_now(&mut self) {
        self.bought = self.clock;
    }

    /// 買い物の直後か。続けて押した指が、同じ所に出る「次の町へ」まで押さないようにする。
    pub fn just_bought(&self) -> bool {
        self.bought > 0 && self.clock.wrapping_sub(self.bought) < 60
    }

    /// 町をゆずって次の町へ移る。
    pub fn move_on(&mut self) -> bool {
        if !self.complete() {
            return false;
        }
        let (size, lucky) = (self.size.get(), self.lucky);
        *self = Self::settle(self.seed, self.town + 1);
        self.size.set(size);
        self.lucky = lucky;
        true
    }

    // ── 手触り ────────────────────────────────────────────

    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        self.thud = self.thud.and_then(|(i, n)| (n > 1).then_some((i, n - 1)));
        self.leaving = self.leaving.saturating_sub(1);
        self.haul = self.haul.and_then(|h| (h.age < HAUL_STEPS).then_some(Haul { age: h.age + 1, ..h }));
        self.live();
        self.whirl();
        if self.clock.is_multiple_of(BOARD_STEPS) {
            self.post();
        }
        let view = self.size.get();
        let (x, y) = (touch.x * view.0, touch.y * view.1);
        match self.view {
            View::Town => {
                if touch.pressed {
                    if let Some(i) = (0..TILES).find(|&i| inside(tile(view, i), x, y)) {
                        self.go(View::At(self.place().sites[i]));
                        sound::play(sound::CLICK);
                    }
                }
            }
            View::At(site) => self.handle(site, touch, view, x, y),
        }
    }

    fn handle(&mut self, site: usize, touch: Touch, view: (f32, f32), x: f32, y: f32) {
        if self.machines[site].is_none() {
            self.held = None;
            return;
        }
        let over = |x: f32, y: f32| slot_under(view, x, y);
        // 回っている間は、台のどこを押しても灯りが止まる。回り始めの指は棚を狙って
        // いたもの、消えた直後の指は灯りを狙っていたものとして扱う。
        if touch.pressed && inside(cabinet(view), x, y) {
            if self.spin.is_some_and(|s| s.shown.is_none() && s.age > EASE) {
                self.stop(site);
                return;
            }
            if self.spin.is_some_and(|s| s.shown.is_some()) || self.calm > 0.0 {
                return;
            }
        }
        if touch.pressed {
            if let Some(i) = (0..RANGE).find(|&i| near(tray_at(view, i), x, y, (view.0 / 12.0).min(8.2), tray_height(view.1) * 0.24)) {
                let item = self.place().goods[i];
                self.chosen = Some(item);
                if self.known[item] {
                    self.held = Some(Held { item, x, y, start: (x, y), moved: false });
                }
                sound::play(sound::CLICK);
            } else if let (Some(slot), Some(item)) = (over(x, y), self.chosen.filter(|&i| self.known[i])) {
                self.drop_in(site, slot, item);
            }
        }
        if let Some(h) = &mut self.held {
            if touch.down || touch.released {
                (h.x, h.y) = (x, y);
                h.moved |= (x - h.start.0).hypot(y - h.start.1) > 4.0;
            }
            if touch.released || !touch.down {
                let h = *h;
                self.held = None;
                // 指の腹の下に缶が隠れるので、少し上に描いている。落とす場所もそこで見る。
                if let Some(slot) = over(h.x, h.y - LIFT).filter(|_| h.moved) {
                    self.drop_in(site, slot, h.item);
                }
            }
        }
    }

    fn drop_in(&mut self, site: usize, slot: usize, item: usize) {
        let waited = self.machines[site].as_ref().is_some_and(|m| m.wishes.iter().any(|w| w.1 == item));
        if self.put(site, slot, item) {
            sound::play(if waited { sound::LEVEL_UP } else { sound::PURCHASE });
        } else {
            sound::play(sound::CLICK);
        }
        self.thud = Some((slot, 14));
    }
}

/// 1つの台の、ある長さの商いの結果。
#[derive(Clone, Debug, Default)]
pub struct Trade {
    pub earned: f64,
    pub happy: f32,
    pub missed: [f32; GOODS],
    /// その缶を買えなかった客。
    who: [usize; GOODS],
}

impl Trade {
    fn stretch(&mut self, k: f32) {
        self.earned *= k as f64;
        self.happy *= k;
        self.missed.iter_mut().for_each(|n| *n *= k);
    }
}

fn guest(rng: &mut Rng, weights: &[f32; PEOPLE], total: f32, site: usize, sky: Sky, stale: &[f32; GOODS], sold: &[usize; RANGE]) -> Guest {
    let mut pick = rng.unit() * total;
    let person = (0..PEOPLE)
        .find(|&k| {
            pick -= weights[k];
            pick < 0.0
        })
        .unwrap_or(0);
    // この町に無い缶は、思い浮かべもしない。
    let mut taste = [f32::NEG_INFINITY; GOODS];
    for &item in sold {
        taste[item] = craving(person, site, sky, item) - stale[item] * BORED + rng.range(-WHIM, WHIM);
    }
    let want = (0..GOODS).max_by(|&a: &usize, &b: &usize| f32::total_cmp(&taste[a], &taste[b])).unwrap_or(0);
    Guest { person, want, parched: rng.unit() < PARCHED, taste }
}

/// 残っている棚から、先頭の1本を取る。
fn take_any(slots: &mut [Slot; SLOTS]) -> Option<usize> {
    let k = slots.iter().position(|s| s.item.is_some() && s.left > 0)?;
    slots[k].left -= 1;
    Some(k)
}

/// 客が買う棚。欲しい物が無ければ近い物で済ませ、それも無ければ帰る。
fn serve(g: &Guest, slots: &mut [Slot; SLOTS]) -> Option<usize> {
    let worth = |i: usize| if i == g.want { f32::MAX } else { g.taste[i] };
    let slot = (0..SLOTS)
        .filter(|&s| slots[s].left > 0)
        .filter_map(|s| slots[s].item.map(|i| (s, i)))
        .filter(|&(_, i)| i == g.want || g.parched || g.taste[i] >= g.taste[g.want] - SETTLE)
        .max_by(|a, b| worth(a.1).total_cmp(&worth(b.1)).then(slots[a.0].left.cmp(&slots[b.0].left)))?
        .0;
    slots[slot].left -= 1;
    Some(slot)
}

// ── 置き場所 (点の座標) ─────────────────────────────────────

/// つまんだ缶を指より上に描くぶん。
pub const LIFT: f32 = 10.0;
/// 場所の画面の下に敷く、缶の棚の高さ。背の低い電話では詰めて、自販機の高さを残す。
pub fn tray_height(h: f32) -> f32 {
    if h < 120.0 { 44.0 } else { 52.0 }
}
/// 自販機の前の、客が歩く道の幅。
const ROAD: f32 = 14.0;
/// 町の画面の上に敷く、予報の帯の高さ。
pub const BAND: f32 = 26.0;

type Box4 = (f32, f32, f32, f32);

fn inside((x, y, w, h): Box4, px: f32, py: f32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

fn near((x, y): (f32, f32), px: f32, py: f32, rx: f32, ry: f32) -> bool {
    (px - x).abs() < rx && (py - y).abs() < ry
}

/// 町の画面での各場所の枠 (左, 上, 幅, 高さ)。`i` はひらく順。
pub fn tile((w, h): (f32, f32), i: usize) -> Box4 {
    let (tw, th) = (w / 2.0, (h - BAND) / 3.0);
    ((i % 2) as f32 * tw, BAND + (i / 2) as f32 * th, tw, th)
}

/// 自販機の枠 (左, 上, 幅, 高さ)。
pub fn cabinet((w, h): (f32, f32)) -> Box4 {
    let ground = h - tray_height(h) - ROAD;
    let tall = 76.0_f32.min(ground - 8.0).max(58.0_f32.min(ground - 2.0));
    ((w - 62.0 - (w - 99.0).max(0.0) * 0.4).floor(), (ground - tall).floor(), 60.0, tall)
}

/// 棚の1段の高さ。下には、客の頭が棚を隠さないだけの余白を残す。
pub fn shelf_gap((_, _, _, h): Box4) -> f32 {
    ((h - 26.0) / 2.0).clamp(16.0_f32.min((h - 18.0) / 2.0), 24.0)
}

pub fn slot_at(view: (f32, f32), i: usize) -> (f32, f32) {
    let frame = cabinet(view);
    let (x, y, w, _) = frame;
    (x + w / 2.0 + ((i % 3) as f32 - 1.0) * 18.5, y + 8.0 + shelf_gap(frame) * (0.5 + (i / 3) as f32))
}

/// 棚の上なら、その番号。
pub fn slot_under(view: (f32, f32), x: f32, y: f32) -> Option<usize> {
    let half = shelf_gap(cabinet(view)) / 2.0;
    (0..SLOTS).find(|&i| near(slot_at(view, i), x, y, 9.5, half + 0.5))
}

/// 缶の棚での置き場所。`i` は仕入れられるようになる順。
pub fn tray_at((w, h): (f32, f32), i: usize) -> (f32, f32) {
    let (pitch, tray) = ((w / 6.0).min(19.0), tray_height(h));
    let left = (w - pitch * 6.0) / 2.0;
    (left + pitch * (0.5 + (i % 6) as f32), h - tray * 0.75 + tray * 0.48 * (i / 6) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stocked(items: [usize; SLOTS]) -> State {
        let mut s = State::new(11);
        for (slot, item) in items.into_iter().enumerate() {
            assert!(s.put(0, slot, item));
        }
        s
    }

    fn watch(s: &mut State, secs: f32) {
        for _ in 0..(secs * 60.0) as u32 {
            s.step(Touch::default());
        }
    }

    #[test]
    fn someone_is_always_on_the_street_from_the_first_minute() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        let (mut still, mut longest) = (0, 0);
        for _ in 0..(SUN as u32 * 60) {
            s.step(Touch::default());
            let busy = s.machines[0].as_ref().is_some_and(|m| !m.walkers.is_empty()) || s.trucks.iter().any(|t| t.t < DOCK.2);
            still = if busy { 0 } else { still + 1 };
            longest = longest.max(still);
        }
        assert!(longest < 60 * 9, "誰も来ない間が{}秒", longest / 60);
        assert!(s.money > 1_500, "日がひと回りする間に、最初の缶が買える: {}", s.money);
    }

    #[test]
    fn leaving_earns_what_watching_would_have() {
        let secs = 1_200.0;
        let (mut seen, mut gone) = (stocked([0, 1, 2, 3, 0, 1]), stocked([0, 1, 2, 3, 0, 1]));
        // 待つ客の礼は、棚を触った人だけの取り分なので比べない。
        watch(&mut seen, secs);
        gone.away(secs as f64);
        let k = seen.money as f64 / gone.money as f64;
        assert!((0.88..1.12).contains(&k), "眺めた{} / 留守{}", seen.money, gone.money);
        assert!((seen.time - gone.time).abs() < 0.5);
        let (a, b) = (seen.machines[0].as_ref().unwrap(), gone.machines[0].as_ref().unwrap());
        assert!((a.stale[0] - b.stale[0]).abs() < 0.01);
    }

    #[test]
    fn a_machine_with_nothing_on_its_shelves_does_not_slow_the_others() {
        let earn = |machines: usize| {
            let mut s = State::new(11);
            assert!(s.put(0, 0, 0));
            (1..machines).for_each(|p| s.machines[p] = Some(Machine::default()));
            s.away(2.0 * 3_600.0);
            s.money
        };
        assert_eq!(earn(PLACES), earn(1), "軽トラは空の台へ寄らない");
    }

    #[test]
    fn many_short_absences_add_up_to_one_long_one() {
        let (mut once, mut often) = (stocked([0, 1, 2, 3, 0, 1]), stocked([0, 1, 2, 3, 0, 1]));
        once.away(8.0 * 3_600.0);
        (0..240).for_each(|_| often.away(120.0));
        let k = once.money as f64 / often.money as f64;
        assert!((0.93..1.07).contains(&k), "一度に{} / 細切れ{}", once.money, often.money);
    }

    #[test]
    fn someone_waiting_buys_at_once_when_their_can_appears() {
        let mut s = stocked([0, 0, 0, 0, 0, 0]);
        s.machines[0].as_mut().unwrap().wishes = vec![(1, 2), (2, 3)];
        assert!(s.put(0, 0, 2));
        assert_eq!(s.money, SHELF[2].gain as u64 * THANKS);
        let m = s.machines[0].as_ref().unwrap();
        assert_eq!(m.wishes, vec![(2, 3)]);
        assert!(m.walkers.iter().any(|w| w.again && w.got == Some(2)));
        assert!(!s.put(0, 0, 2), "同じ缶を入れ直しても増えない");
    }

    #[test]
    fn swapping_cans_back_and_forth_is_not_a_free_refill() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.machines[0].as_mut().unwrap().slots.iter_mut().for_each(|x| x.left = 0);
        (0..10).for_each(|k| assert!(s.put(0, 0, 1 + k % 2)));
        assert_eq!(s.machines[0].as_ref().unwrap().slots[0].left, 0);
        // 売り切れを見つけるたびに入れ替え続けても、待っている人とほとんど変わらない。
        let earn = |busy: bool| {
            let mut s = stocked([0, 1, 2, 3, 0, 1]);
            for _ in 0..1_200 {
                watch(&mut s, 1.0);
                let m = s.machines[0].as_mut().unwrap();
                m.wishes.clear();
                if let Some(k) = (0..SLOTS).find(|&k| busy && m.slots[k].left == 0) {
                    let item = m.slots[k].item.unwrap();
                    s.put(0, k, (item + 1) % 4);
                    s.put(0, k, item);
                }
            }
            s.money as f64
        };
        let k = earn(true) / earn(false);
        assert!(k < 1.12, "入れ替え続けると{k:.2}倍");
    }

    #[test]
    fn more_trucks_than_machines_still_keep_every_shelf_full() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.money = 1_000_000_000;
        assert!(s.buy(Buy::Truck) && s.buy(Buy::Truck));
        for _ in 0..10 {
            watch(&mut s, 60.0);
            assert!(s.time - s.machines[0].as_ref().unwrap().stocked < 3.0 * LEG as f64);
        }
    }

    #[test]
    fn leaving_with_empty_shelves_costs_only_the_first_minutes() {
        let earn = |left: u32| {
            let mut s = stocked([0, 1, 2, 3, 0, 1]);
            s.machines[0].as_mut().unwrap().slots.iter_mut().for_each(|x| x.left = left);
            s.away(2.0 * LONG_SKY);
            s.money as f64
        };
        assert!((0.9..1.05).contains(&(earn(0) / earn(DEPTH))));
    }

    #[test]
    fn nobody_waits_for_a_can_that_is_already_on_the_shelf() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        for _ in 0..12 {
            s.away(3_600.0);
            let m = s.machines[0].as_mut().unwrap();
            assert!(m.wishes.iter().all(|w| w.1 > 3), "{:?}", m.wishes);
            assert!(m.wishes.len() <= 1, "まだ仕入れられない缶を待つのは1人まで");
        }
    }

    #[test]
    fn the_truck_reaches_every_machine_and_fills_it() {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.money = 1_000_000_000;
        s.place().sites.iter().skip(1).for_each(|&p| assert!(s.buy(Buy::Site(p)) && s.put(p, 0, 0)));
        assert!(s.buy(Buy::Truck) && s.buy(Buy::Truck) && !s.buy(Buy::Truck));
        let rounds = s.round() * 3.0 + LEG;
        watch(&mut s, rounds);
        for m in s.machines.iter().flatten() {
            assert!(m.stocked > 0.0 && s.time - m.stocked < s.round() as f64 * 3.0);
        }
    }

    #[test]
    fn cans_left_on_the_shelf_grow_stale_and_recover_away_from_it() {
        let mut s = stocked([0, 0, 0, 0, 0, 0]);
        s.away(2.0 * LONG_SKY);
        assert!((s.machines[0].as_ref().unwrap().stale[0] - 2.0).abs() < 0.01);
        (0..SLOTS).for_each(|i| assert!(s.put(0, i, 1)));
        s.away(LONG_SKY);
        assert_eq!(s.machines[0].as_ref().unwrap().stale[0], 0.0);
    }

    #[test]
    fn the_forecast_for_the_next_sky_always_comes_true() {
        for seed in 1..40 {
            let mut s = State::new(seed);
            for _ in 0..12 {
                let (sky, wait) = s.forecast(1);
                s.away(wait + 1.0);
                assert_eq!(s.air().0, sky);
            }
        }
    }

    #[test]
    fn a_finished_town_is_handed_over_for_a_different_one() {
        let mut s = State::new(5);
        assert!(!s.move_on());
        s.money = u64::MAX / 2;
        while let Some(b) = s.next_buys().into_iter().flatten().next() {
            assert!(s.buy(b));
        }
        assert!(s.complete() && s.move_on());
        assert_eq!((s.town, s.owned(), s.money), (1, 1, 0));
        assert!(s.known[4] && !s.known[2], "北の町は温かい缶から始まる");
        assert_eq!(s.gain(0), SHELF[0].gain as u64 * PAY_GROWTH);
    }

    #[test]
    fn a_can_dragged_from_the_tray_lands_on_the_shelf_at_any_size() {
        for size in [(96.0, 132.0), (99.0, 186.0), (120.0, 210.0), (99.0, 120.0), (93.0, 102.0)] {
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

    #[test]
    fn the_first_guest_after_the_first_can_always_buys() {
        for seed in 1..40 {
            let mut s = State::new(seed);
            for _ in 0..200 {
                s.step(Touch::default());
            }
            s.put(0, 0, 0);
            for _ in 0..60 * 15 {
                s.step(Touch::default());
            }
            assert!(s.money > 0, "種 {seed}");
        }
    }

    fn spinning(goal: usize) -> State {
        let mut s = stocked([0, 1, 2, 3, 0, 1]);
        s.spin = Some(Spin { goal, item: [0, 1, 2, 3, 0, 1][goal], at: 0.0, hop: HOP, age: EASE + 0.01, shown: None });
        s
    }

    fn press_machine(s: &mut State) {
        let view = s.size.get();
        let (x, y) = slot_at(view, 4);
        s.step(Touch { x: x / view.0, y: y / view.1, down: true, pressed: true, released: false });
    }

    #[test]
    fn stopping_the_light_on_the_can_brings_friends_and_missing_costs_nothing() {
        let mut s = spinning(RING[2]);
        s.chosen = Some(3);
        while s.spin.unwrap().lit() != RING[2] {
            s.step(Touch::default());
        }
        let before = s.money;
        press_machine(&mut s);
        assert_eq!((s.streak, s.lucky), (1, true));
        assert!(s.money >= before + SHELF[2].gain as u64 * FRIENDS as u64);
        assert_eq!(s.machines[0].as_ref().unwrap().slots[4].item, Some(0), "止める指で棚の缶は替わらない");
        let mut miss = spinning(RING[4]);
        press_machine(&mut miss);
        assert_eq!((miss.streak, miss.money, miss.spin.unwrap().shown.unwrap().1), (0, 0, false));
        watch(&mut miss, SPIN_SHOW + 0.1);
        assert!(miss.spin.is_none());
    }

    #[test]
    fn a_finger_aiming_at_the_shelf_or_at_the_light_does_only_that() {
        let mut s = spinning(0);
        s.spin.as_mut().unwrap().age = 0.0;
        s.chosen = Some(3);
        press_machine(&mut s);
        assert_eq!(s.machines[0].as_ref().unwrap().slots[4].item, Some(3), "回り始めに押した指は、缶を置く");
        assert!(s.spin.unwrap().shown.is_none());
        s.chosen = Some(2);
        s.spin.as_mut().unwrap().age = SPIN_LIFE;
        s.step(Touch::default());
        press_machine(&mut s);
        assert_eq!(s.machines[0].as_ref().unwrap().slots[4].item, Some(3), "消えた直後に押しても替わらない");
        watch(&mut s, EASE + 0.1);
        press_machine(&mut s);
        assert_eq!(s.machines[0].as_ref().unwrap().slots[4].item, Some(2));
    }

    #[test]
    fn a_light_left_alone_goes_out_by_itself() {
        let mut s = spinning(0);
        s.streak = 2;
        watch(&mut s, SPIN_LIFE + 0.1);
        assert!(s.spin.is_none() && s.streak == 2);
    }

    #[test]
    fn the_light_comes_around_while_watching_and_not_from_the_town() {
        let mut seen = stocked([0, 1, 2, 3, 0, 1]);
        let mut far = stocked([0, 1, 2, 3, 0, 1]);
        far.go(View::Town);
        let count = |s: &mut State| {
            let (mut n, mut on) = (0, false);
            for _ in 0..60 * 180 {
                s.step(Touch::default());
                n += u32::from(s.spin.is_some() && !on);
                on = s.spin.is_some();
            }
            n
        };
        let (n, none) = (count(&mut seen), count(&mut far));
        assert!((3..=6).contains(&n) && none == 0, "3分で{n}回 / 町では{none}回");
    }

    #[test]
    fn stopping_every_light_helps_a_little_and_is_never_required() {
        let earn = |skilled: bool, full: bool| {
            (1..=4).map(|seed| {
                let mut s = State::new(seed);
                if full {
                    s.money = u64::MAX / 4;
                    while let Some(b) = s.next_buys().into_iter().flatten().next() {
                        s.buy(b);
                    }
                }
                let start = s.money;
                for site in s.place().sites {
                    (0..SLOTS).for_each(|k| _ = s.put(site, k, k % 4));
                }
                for _ in 0..60 * 900 {
                    s.step(Touch::default());
                    if skilled && s.spin.is_some_and(|p| p.shown.is_none() && p.age > 0.5 && p.lit() == p.goal) {
                        press_machine(&mut s);
                    }
                }
                (s.money - start) as f64
            }).sum::<f64>()
        };
        let [one, all] = [false, true].map(|full| earn(true, full) / earn(false, full));
        eprintln!("全部当てると、台1つで{one:.2}倍 / 6つで{all:.2}倍");
        assert!((1.1..1.8).contains(&one) && (1.0..1.25).contains(&all), "{one:.2}倍 / {all:.2}倍");
    }
}
