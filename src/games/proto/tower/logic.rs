//! 自販機の塔 — 遊びの規則。描画も保存も知らない。

use super::data::*;
use crate::games::proto::away::HOUR;
use crate::games::proto::Rng;

/// 猫が呼ぶ客足と、続く秒数。
pub const CAT_RUSH: f64 = 7.0;
const CAT_SECS: f64 = 40.0;
/// 祭りの客足と、続く秒数。
pub const FEST_RUSH: f64 = 5.0;
const FEST_SECS: f64 = 60.0;
/// 祭りの支度に要る時間。閉じている間も進む。
const FEST_WAIT: f64 = 1.5 * HOUR;
/// 祭りを始められるようになる階。
pub const FEST_FLOOR: usize = 4;
/// 問屋のトラックが来る間隔。荷は1つだけ待っている。
const TRUCK_WAIT: f64 = 4.0 * HOUR;
/// トラックが来始める階と、最初の1台が来るまで。
pub const TRUCK_FLOOR: usize = 3;
const FIRST_TRUCK: f64 = 60.0;
/// 珍しい客が塔の前にいる秒数。
pub const GUEST_STAY: f64 = 13.0;
/// のれん1枚に要る、通算の稼ぎ。枚数は立方根で伸びる。
const NOREN_UNIT: f64 = 1.0e12;
/// のれん1枚ごとの稼ぎの上乗せ。
const NOREN_GAIN: f64 = 0.04;

/// 並んでいる強化の1つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    Better(usize),
    Sign,
    Tap,
    Bait,
    Frame,
}

/// トラックの荷。3つのうち1つだけ受け取る。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Crate {
    /// その階の稼ぎに、元の何倍ぶんを足すか。ずっと続く。
    Boost(usize, f64),
    /// その階の値段が、ずっと安い。
    Cheap(usize),
    /// 今の稼ぎの1時間半ぶん。
    Cash,
    /// 珍しい客がよく通る。
    Lure,
}

/// 画面へ知らせる出来事。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Bought(usize),
    Opened(usize),
    Ranked(usize, usize),
    Upgraded(Upgrade),
    Sticker(usize),
    Appeared(Guest),
    Caught(Guest),
    Truck,
    Took(Crate),
    Fest,
    FestReady,
    Moved,
    Tapped,
}

#[derive(Clone, Copy, Debug)]
pub struct Visit {
    pub guest: Guest,
    pub age: f64,
    /// 右から来るか。
    pub left: bool,
    /// 画面のどの高さを通るか (0..1)。
    pub lane: f32,
}

/// 留守の間の稼ぎ。
#[derive(Clone, Copy, Debug)]
pub struct Haul {
    pub coins: f64,
    pub secs: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub time: f64,
    pub money: f64,
    /// この塔での稼ぎと、のれん分け前も含めた通算。
    pub earned: f64,
    pub ever: f64,
    pub count: [u32; FLOORS],
    pub better: [usize; FLOORS],
    pub boost: [f64; FLOORS],
    pub cheap: [u32; FLOORS],
    pub signs: usize,
    pub tap_level: usize,
    pub baits: usize,
    pub frames: usize,
    pub lure: u32,
    pub taps: u32,
    pub caught: [u32; 6],
    pub fests: u32,
    pub crates: u32,
    /// 倍率と残り秒数。
    pub rush: Option<(f64, f64)>,
    pub fest: f64,
    pub queue: Option<(usize, f64)>,
    pub sale: f64,
    pub charge: f64,
    pub truck: f64,
    pub cargo: Option<[Crate; 3]>,
    pub visit: Option<Visit>,
    pub next_visit: f64,
    pub stickers: u64,
    pub town: u32,
    pub noren: u32,
    pub perks: u8,
    pub haul: Option<Haul>,
    pub longest_away: f64,
    pub events: Vec<Event>,
    pub rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut count = [0; FLOORS];
        count[0] = 1;
        Self {
            time: 0.0,
            money: 0.0,
            earned: 0.0,
            ever: 0.0,
            count,
            better: [0; FLOORS],
            boost: [1.0; FLOORS],
            cheap: [0; FLOORS],
            signs: 0,
            tap_level: 0,
            baits: 0,
            frames: 0,
            lure: 0,
            taps: 0,
            caught: [0; 6],
            fests: 0,
            crates: 0,
            rush: None,
            fest: 0.0,
            queue: None,
            sale: 0.0,
            charge: 0.95,
            truck: FIRST_TRUCK,
            cargo: None,
            visit: None,
            next_visit: 150.0,
            stickers: 1,
            town: 0,
            noren: 0,
            perks: 0,
            haul: None,
            longest_away: 0.0,
            events: vec![],
            rng: Rng::new(seed),
        }
    }

    pub fn has(&self, perk: usize) -> bool {
        self.perks >> perk & 1 == 1
    }

    /// 建てられる階の数。裏の階は、のれんで開けた分だけ増える。
    pub fn limit(&self) -> usize {
        OPEN_FLOORS + PERK_FLOORS.iter().take_while(|&&p| self.has(p)).count()
    }

    /// 開いている階の数。下から順に開く。
    pub fn open(&self) -> usize {
        self.count.iter().take_while(|&&n| n > 0).count()
    }

    pub fn machines(&self) -> u32 {
        self.count.iter().sum()
    }

    pub fn title(&self) -> &'static str {
        title(self.open())
    }

    pub fn sticker_count(&self) -> u32 {
        self.stickers.count_ones()
    }

    /// 塔全体にかかる倍率 (一時の客足は含まない)。
    pub fn whole(&self) -> f64 {
        let album = 1.0 + self.sticker_count() as f64 * (0.02 + 0.01 * self.frames as f64);
        SIGN_GAIN.powi(self.signs as i32) * album * (1.0 + self.noren as f64 * NOREN_GAIN)
    }

    /// その階の、いつもの1秒の稼ぎ。
    pub fn floor_rate(&self, k: usize) -> f64 {
        let doubled = rank(self.count[k]) + self.better[k];
        TOWER[k].earn * self.count[k] as f64 * 2f64.powi(doubled as i32) * self.boost[k] * self.whole()
    }

    pub fn calm_rate(&self) -> f64 {
        (0..FLOORS).map(|k| self.floor_rate(k)).sum()
    }

    /// 今かかっている客足の倍率。猫と祭りは重なる。
    pub fn fever(&self) -> f64 {
        self.rush.map_or(1.0, |r| r.0) * if self.fest > 0.0 { FEST_RUSH } else { 1.0 }
    }

    pub fn rate(&self) -> f64 {
        let queue = self.queue.map_or(0.0, |(k, _)| self.floor_rate(k) * self.queue_gain(k));
        (self.calm_rate() + queue) * self.fever()
    }

    /// 狐の行列。台が多い階ほど長く並ぶ。
    fn queue_gain(&self, k: usize) -> f64 {
        4.0 + self.count[k] as f64 * 0.2
    }

    pub fn price(&self, k: usize) -> f64 {
        self.price_at(k, self.count[k])
    }

    fn price_at(&self, k: usize, n: u32) -> f64 {
        let off = 0.8f64.powi(self.cheap[k] as i32) * if self.sale > 0.0 { 0.7 } else { 1.0 };
        (TOWER[k].cost * DEARER.powi(n as i32) * off).ceil()
    }

    /// まとめて `n` 台の値段。
    pub fn price_of(&self, k: usize, n: u32) -> f64 {
        (0..n).map(|i| self.price_at(k, self.count[k] + i)).sum()
    }

    /// 次に建つ階か、もう開いている階だけ買える。
    pub fn can_build(&self, k: usize) -> bool {
        k < self.limit() && k <= self.open()
    }

    /// 次の階の正体が分かるのは、値段の4分の1を稼いだ時から。前の町で見た階は初めから分かる。
    pub fn known(&self, k: usize) -> bool {
        k < self.open() || self.stickers >> k & 1 == 1 || (k == self.open() && self.earned >= TOWER[k].cost * 0.25)
    }

    pub fn buy(&mut self, k: usize, n: u32) -> bool {
        let price = self.price_of(k, n);
        if n == 0 || !self.can_build(k) || self.money < price {
            return false;
        }
        self.money -= price;
        self.add(k, n);
        true
    }

    fn add(&mut self, k: usize, n: u32) {
        let (before, first) = (rank(self.count[k]), self.count[k] == 0);
        self.count[k] += n;
        let now = rank(self.count[k]);
        self.events.push(if first { Event::Opened(k) } else { Event::Bought(k) });
        if now > before {
            self.events.push(Event::Ranked(k, now));
        }
    }

    /// 並べられる強化を安い順に。まだ条件に届かない物は出さない。
    pub fn offers(&self) -> Vec<(Upgrade, f64)> {
        let mut list: Vec<(Upgrade, f64)> = (0..FLOORS)
            .filter_map(|k| BETTER.get(self.better[k]).filter(|b| self.count[k] >= b.0).map(|b| (Upgrade::Better(k), TOWER[k].cost * b.1)))
            .collect();
        let mut line = |what: Upgrade, table: &[(u32, f64)], level: usize, have: u32| {
            if let Some(&(_, price)) = table.get(level).filter(|t| have >= t.0) {
                list.push((what, price));
            }
        };
        line(Upgrade::Sign, &SIGNS, self.signs, self.machines());
        line(Upgrade::Tap, &TAPS, self.tap_level, self.taps);
        line(Upgrade::Bait, &BAITS, self.baits, self.caught.iter().sum());
        line(Upgrade::Frame, &FRAMES, self.frames, self.sticker_count());
        list.sort_by(|a, b| a.1.total_cmp(&b.1));
        list
    }

    pub fn upgrade(&mut self, what: Upgrade) -> bool {
        let Some((_, price)) = self.offers().into_iter().find(|o| o.0 == what && self.money >= o.1) else { return false };
        self.money -= price;
        match what {
            Upgrade::Better(k) => self.better[k] += 1,
            Upgrade::Sign => self.signs += 1,
            Upgrade::Tap => self.tap_level += 1,
            Upgrade::Bait => self.baits += 1,
            Upgrade::Frame => self.frames += 1,
        }
        self.events.push(Event::Upgraded(what));
        true
    }

    /// 手で1本売った額。稼ぎに応じて伸びるので、眺めている間の手遊びとして残る。
    pub fn tap_value(&self) -> f64 {
        (4f64.powi(self.tap_level as i32) + self.calm_rate() * (0.02 + 0.02 * self.tap_level as f64)) * self.fever()
    }

    pub fn tap(&mut self) {
        self.taps += 1;
        self.earn(self.tap_value());
        self.events.push(Event::Tapped);
    }

    fn earn(&mut self, coins: f64) {
        self.money += coins;
        self.earned += coins;
        self.ever += coins;
    }

    pub fn catch(&mut self) -> Option<Guest> {
        let guest = self.visit.take()?.guest;
        self.caught[guest as usize] += 1;
        let long = if self.has(PERK_LUCK) { 2.0 } else { 1.0 };
        match guest {
            Guest::Cat => self.rush = Some((CAT_RUSH, CAT_SECS * long)),
            Guest::Balloon => self.earn(self.calm_rate() * 420.0 * long + 15.0),
            Guest::Fox => {
                let best = (0..FLOORS).max_by(|&a, &b| self.floor_rate(a).total_cmp(&self.floor_rate(b))).unwrap_or(0);
                self.queue = Some((best, 45.0 * long));
            }
            Guest::Tanuki => self.sale = 45.0 * long,
            Guest::Whale => self.earn(self.calm_rate() * 1_200.0 * long),
            Guest::Alien => {
                let top = self.open() - 1;
                self.add(top, 2 * long as u32);
            }
        }
        self.events.push(Event::Caught(guest));
        self.schedule();
        Some(guest)
    }

    fn schedule(&mut self) {
        let often = (1.0 + 0.25 * self.baits as f64) * (1.0 + 0.1 * self.lure as f64) * if self.has(PERK_CATS) { 1.5 } else { 1.0 };
        self.next_visit = (self.rng.range(120.0, 220.0) as f64 / often).max(35.0);
    }

    fn appear(&mut self) {
        let met: u32 = self.caught.iter().sum();
        let known: Vec<Guest> = Guest::ALL.into_iter().filter(|g| self.count[g.home()] > 0).collect();
        // 初めての客は必ず先に来る。最初の1匹は猫。
        let fresh = known.iter().copied().find(|&g| self.caught[g as usize] == 0);
        let guest = match fresh {
            Some(g) => g,
            None if met.is_multiple_of(2) => Guest::Cat,
            None => known[self.rng.below(known.len())],
        };
        let (left, lane) = (self.rng.unit() < 0.5, self.rng.range(0.25, 0.75));
        self.visit = Some(Visit { guest, age: 0.0, left, lane });
        self.events.push(Event::Appeared(guest));
    }

    pub fn fest_open(&self) -> bool {
        self.count[FEST_FLOOR] > 0
    }

    pub fn start_fest(&mut self) -> bool {
        if !self.fest_open() || self.charge < 1.0 {
            return false;
        }
        self.charge = 0.0;
        self.fest = FEST_SECS * if self.has(PERK_DRUM) { 2.0 } else { 1.0 };
        self.fests += 1;
        self.events.push(Event::Fest);
        true
    }

    fn load_truck(&mut self) {
        let open = self.open();
        let mut picks: Vec<Crate> = vec![];
        let low = self.rng.below(open.saturating_sub(2).max(1));
        // 上の階は少し、下の階は大きく伸びる。どれを育てたいかで選ぶ。
        picks.push(Crate::Boost(open - 1 - self.rng.below(2.min(open)), 0.5));
        picks.push(match self.rng.below(2) {
            0 => Crate::Boost(low, 2.0 + (open - low) as f64 * 0.5),
            _ => Crate::Cheap(open - 1 - self.rng.below(3.min(open))),
        });
        picks.push(if self.lure < 8 && self.rng.below(2) == 0 { Crate::Lure } else { Crate::Cash });
        self.cargo = Some([picks[0], picks[1], picks[2]]);
        self.events.push(Event::Truck);
    }

    pub fn take(&mut self, i: usize) -> bool {
        let Some(&pick) = self.cargo.as_ref().and_then(|c| c.get(i)) else { return false };
        self.cargo = None;
        match pick {
            Crate::Boost(k, by) => self.boost[k] += by,
            Crate::Cheap(k) => self.cheap[k] += 1,
            Crate::Cash => self.earn(self.calm_rate() * 1.5 * HOUR),
            Crate::Lure => self.lure += 1,
        }
        self.crates += 1;
        self.truck = TRUCK_WAIT * if self.has(PERK_TRUCK) { 0.5 } else { 1.0 };
        self.events.push(Event::Took(pick));
        true
    }

    /// 今のれん分けをすると増える枚数。
    pub fn noren_ready(&self) -> u32 {
        ((self.ever / NOREN_UNIT).cbrt() as u32).saturating_sub(self.noren)
    }

    /// 次の1枚までの進み (0..1)。
    pub fn noren_progress(&self) -> f64 {
        (self.ever / NOREN_UNIT).cbrt().fract()
    }

    /// まだ使っていないのれん。
    pub fn noren_free(&self) -> u32 {
        let spent: u32 = PERKS.iter().enumerate().filter(|(i, _)| self.has(*i)).map(|(_, p)| p.1).sum();
        self.noren.saturating_sub(spent)
    }

    /// 塔をゆずり、新しい町で建て直す。のれんと図鑑と出会いは残る。
    pub fn move_on(&mut self) -> bool {
        let gain = self.noren_ready();
        if gain == 0 {
            return false;
        }
        let old = std::mem::replace(self, State::new(0));
        self.rng = old.rng;
        self.time = old.time;
        self.ever = old.ever;
        self.noren = old.noren + gain;
        self.town = old.town + 1;
        (self.perks, self.stickers) = (old.perks, old.stickers);
        (self.taps, self.caught, self.fests, self.crates) = (old.taps, old.caught, old.fests, old.crates);
        self.longest_away = old.longest_away;
        if self.has(PERK_REGULARS) {
            self.start_kit();
        }
        self.events.push(Event::Moved);
        true
    }

    /// 常連がついて来て、下の階がもう開いている。
    fn start_kit(&mut self) {
        for (k, n) in [15, 12, 8, 5, 1].into_iter().enumerate() {
            self.count[k] = self.count[k].max(n);
        }
    }

    pub fn learn(&mut self, perk: usize) -> bool {
        let Some(&(_, price)) = PERKS.get(perk) else { return false };
        // 裏の階は下から順に開く。
        let order = PERK_FLOORS.iter().position(|&p| p == perk).is_none_or(|i| i == 0 || self.has(PERK_FLOORS[i - 1]));
        if self.has(perk) || !order || self.noren_free() < price {
            return false;
        }
        self.perks |= 1 << perk;
        if perk == PERK_REGULARS {
            self.start_kit();
        }
        true
    }

    /// 離れていた間も、同じ速さで売れ続ける。
    pub fn away(&mut self, secs: f64) {
        let coins = self.calm_rate() * secs;
        self.earn(coins);
        self.haul = Some(Haul { coins, secs });
        self.longest_away = self.longest_away.max(secs);
        self.visit = None;
        self.next_visit = self.next_visit.min(25.0);
        self.pass(secs);
        self.review();
    }

    /// 時計で進む物。
    fn pass(&mut self, secs: f64) {
        self.time += secs;
        let fade = |left: &mut f64| *left = (*left - secs).max(0.0);
        fade(&mut self.fest);
        fade(&mut self.sale);
        self.rush = self.rush.map(|(m, t)| (m, t - secs)).filter(|r| r.1 > 0.0);
        self.queue = self.queue.map(|(k, t)| (k, t - secs)).filter(|q| q.1 > 0.0);
        if self.fest_open() && self.fest <= 0.0 && self.charge < 1.0 {
            self.charge = (self.charge + secs / FEST_WAIT).min(1.0);
            if self.charge >= 1.0 {
                self.events.push(Event::FestReady);
            }
        }
        if self.count[TRUCK_FLOOR] > 0 && self.cargo.is_none() {
            self.truck -= secs;
            if self.truck <= 0.0 {
                self.load_truck();
            }
        }
    }

    /// 眺めている間の1歩。
    pub fn step(&mut self, secs: f64) {
        self.earn(self.rate() * secs);
        self.pass(secs);
        match &mut self.visit {
            Some(v) => {
                v.age += secs;
                if v.age > GUEST_STAY {
                    self.visit = None;
                    self.schedule();
                }
            }
            None => {
                self.next_visit -= secs;
                if self.next_visit <= 0.0 {
                    self.appear();
                }
            }
        }
        self.review();
    }

    /// 図鑑に貼れる物が無いか見る。
    fn review(&mut self) {
        for i in 0..super::album::STICKERS {
            if self.stickers >> i & 1 == 0 && super::album::earned(self, i) {
                self.stickers |= 1 << i;
                self.events.push(Event::Sticker(i));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_open_in_order_and_show_their_name_only_when_near() {
        let mut s = State::new(1);
        s.money = 1e9;
        assert!(!s.buy(2, 1), "1つ飛ばしては建てられない");
        assert!(!s.known(1));
        assert!(s.buy(1, 1) && s.buy(2, 1));
        assert_eq!(s.open(), 3);
    }

    #[test]
    fn buying_ten_costs_the_same_as_ten_times_one() {
        let mut one = State::new(1);
        one.money = 1e6;
        let mut ten = one.clone();
        (0..10).for_each(|_| assert!(one.buy(0, 1)));
        assert!(ten.buy(0, 10));
        assert_eq!((one.money, one.count), (ten.money, ten.count));
    }

    #[test]
    fn a_rank_doubles_the_floor() {
        let mut s = State::new(1);
        s.count[0] = 9;
        let before = s.floor_rate(0) / 9.0;
        s.money = 1e9;
        s.buy(0, 1);
        assert!((s.floor_rate(0) / 10.0 / before - 2.0).abs() < 1e-9);
        assert!(s.events.contains(&Event::Ranked(0, 1)));
    }

    #[test]
    fn the_cat_and_the_festival_multiply_and_both_run_out() {
        let mut s = State::new(1);
        s.count[..5].fill(5);
        s.charge = 1.0;
        s.visit = Some(Visit { guest: Guest::Cat, age: 0.0, left: true, lane: 0.5 });
        assert!(s.start_fest() && s.catch() == Some(Guest::Cat));
        assert_eq!(s.fever(), CAT_RUSH * FEST_RUSH);
        (0..70).for_each(|_| s.step(1.0));
        assert_eq!(s.fever(), 1.0);
        assert!(!s.start_fest(), "続けては始められない");
    }

    #[test]
    fn a_new_town_starts_over_but_keeps_what_was_met() {
        let mut s = State::new(1);
        assert!(!s.move_on());
        s.count[..8].fill(40);
        s.caught[0] = 3;
        s.away(60.0);
        s.ever = 8.5 * NOREN_UNIT;
        assert_eq!(s.noren_ready(), 2);
        let stickers = s.stickers;
        assert!(s.move_on());
        assert_eq!((s.machines(), s.noren, s.town, s.noren_ready()), (1, 2, 1, 0));
        assert!(s.stickers == stickers && s.caught[0] == 3 && s.known(7));
        assert!(s.learn(PERK_REGULARS) && s.open() == 5 && !s.learn(PERK_CATS));
    }

    #[test]
    fn hidden_floors_open_one_by_one() {
        let mut s = State::new(1);
        s.noren = 1_000;
        assert!(!s.learn(PERK_FLOORS[1]), "下の階が先");
        assert!(s.learn(PERK_FLOORS[0]) && s.limit() == OPEN_FLOORS + 1);
        assert!(s.learn(PERK_FLOORS[1]) && s.learn(PERK_FLOORS[2]) && s.limit() == FLOORS);
    }

    #[test]
    fn every_crate_helps_and_the_next_truck_takes_its_time() {
        for i in 0..3 {
            let mut s = State::new(9);
            s.count[..6].fill(20);
            s.truck = 0.5;
            s.step(1.0);
            assert!(s.cargo.is_some());
            let price: f64 = (0..6).map(|k| s.price(k)).sum();
            let (rate, money, lure) = (s.calm_rate(), s.money, s.lure);
            assert!(s.take(i) && !s.take(i));
            let cheaper = (0..6).map(|k| s.price(k)).sum::<f64>() < price;
            assert!(s.calm_rate() > rate || s.money > money || s.lure > lure || cheaper);
            assert!(s.truck >= HOUR);
        }
    }
}
