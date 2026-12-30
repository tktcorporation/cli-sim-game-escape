//! 自販機の塔 — 自動プレイ。新しいことが何分おきに起きるかを測る。

use super::data::*;
use super::logic::{Event, State, Upgrade};
use crate::games::proto::away::HOUR;

/// 起きた新しいこと。大きな物 (初めての階・客・仕組み) と、小さな物 (強化・飾り・図鑑)。
#[derive(Clone, Debug)]
struct News {
    at: f64,
    big: bool,
    what: String,
}

struct Player {
    s: State,
    /// 遊び始めからの秒数と、画面を見ていた秒数。
    clock: f64,
    watched: f64,
    seen: Vec<String>,
    news: Vec<News>,
}

impl Player {
    fn new(seed: u32) -> Self {
        Self { s: State::new(seed), clock: 0.0, watched: 0.0, seen: vec![], news: vec![] }
    }

    fn note(&mut self) {
        for e in std::mem::take(&mut self.s.events) {
            let (big, what) = match e {
                Event::Opened(k) => (true, format!("階 {}", TOWER[k].item)),
                Event::Ranked(k, r) => (false, format!("飾り{r} {}", TOWER[k].item)),
                Event::Upgraded(Upgrade::Better(k)) => (false, format!("改良{} {}", self.s.better[k], TOWER[k].item)),
                Event::Upgraded(u) => (false, format!("強化 {u:?}{}", self.s.signs + self.s.tap_level + self.s.baits + self.s.frames)),
                Event::Sticker(i) => (false, format!("図鑑{i} {:?}", super::album::mark(i))),
                Event::Appeared(g) => (true, format!("客 {g:?}")),
                Event::Truck => (true, "トラック".into()),
                Event::FestReady => (true, "祭り".into()),
                Event::Moved => (true, format!("町{}", self.s.town)),
                _ => continue,
            };
            if !self.seen.contains(&what) {
                self.seen.push(what.clone());
                self.news.push(News { at: self.clock, big, what });
            }
        }
    }

    /// 元を取るのが早い順に買う。貯めてでも買う方が良い時は待つ。指は1秒に1度しか動かない。
    fn shop(&mut self) {
        if let Some((buy, price)) = best(&self.s) {
            if self.s.money >= price {
                match buy {
                    // 台数が増えた後は、まとめ買いを使う。
                    Choice::Floor(k) => (self.s.machines() >= 30 && self.s.buy(k, 10)) || self.s.buy(k, 1),
                    Choice::Upgrade(u) => self.s.upgrade(u),
                };
            }
        }
        if self.s.cargo.is_some() {
            self.s.take(0);
        }
        self.note();
    }

    /// 画面を見て遊ぶ。最初の数分だけ、指でも売る。
    fn watch(&mut self, secs: f64) {
        for i in 0..secs as u32 {
            if self.clock < 240.0 && i % 2 == 0 {
                self.s.tap();
            }
            self.s.step(1.0);
            self.clock += 1.0;
            self.watched += 1.0;
            if self.s.visit.is_some_and(|v| v.age > 3.0) {
                self.note();
                self.s.catch();
                if self.s.rush.is_some() {
                    self.s.start_fest();
                }
            }
            self.shop();
        }
        self.s.start_fest();
        self.note();
    }

    fn leave(&mut self, secs: f64) {
        self.s.away(secs);
        self.clock += secs;
        self.note();
    }

    /// 最初の日は20分、あとは1日4回、5分ずつ。
    fn days(&mut self, days: u32, renew: bool) {
        self.watch(1_200.0);
        for i in 0..days * 4 {
            self.leave([5.0, 6.0, 8.0, 5.0][i as usize % 4] * HOUR);
            if renew && self.s.noren_ready() >= 5.max(self.s.noren) {
                self.s.move_on();
            }
            (0..PERKS.len()).for_each(|p| _ = self.s.learn(p));
            self.watch(300.0);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Choice {
    Floor(usize),
    Upgrade(Upgrade),
}

fn best(s: &State) -> Option<(Choice, f64)> {
    let now = s.calm_rate();
    let mut list: Vec<(Choice, f64, f64)> = (0..FLOORS)
        .filter(|&k| s.can_build(k))
        .map(|k| {
            let mut t = s.clone();
            t.count[k] += 1;
            (Choice::Floor(k), s.price(k), t.calm_rate() - now)
        })
        .collect();
    for (u, price) in s.offers() {
        let gain = match u {
            Upgrade::Better(k) => s.floor_rate(k),
            Upgrade::Sign => now * (SIGN_GAIN - 1.0),
            Upgrade::Frame => now * 0.01 * s.sticker_count() as f64,
            Upgrade::Tap | Upgrade::Bait => now * 0.05,
        };
        list.push((Choice::Upgrade(u), price, gain));
    }
    let score = |c: &(Choice, f64, f64)| ((c.1 - s.money).max(0.0) + c.1) / c.2.max(1e-9);
    list.into_iter().min_by(|a, b| score(a).total_cmp(&score(b))).map(|c| (c.0, c.1))
}

fn spell(at: f64) -> String {
    match at {
        t if t < HOUR => format!("{:.1}分", t / 60.0),
        t if t < 48.0 * HOUR => format!("{:.1}時間", t / HOUR),
        t => format!("{:.1}日", t / 24.0 / HOUR),
    }
}

/// 隣り合う出来事の、一番長い間隔 (秒)。
fn longest_gap(at: impl Iterator<Item = f64>, until: f64) -> f64 {
    let mut last = 0.0;
    let mut most = 0.0f64;
    for t in at.filter(|&t| t <= until).chain([until]) {
        most = most.max(t - last);
        last = t;
    }
    most
}

#[test]
fn the_first_twenty_minutes_never_go_quiet() {
    for seed in 1..=5 {
        let mut p = Player::new(seed);
        p.watch(1_200.0);
        let any = longest_gap(p.news.iter().map(|n| n.at), 1_200.0);
        let big = longest_gap(p.news.iter().filter(|n| n.big).map(|n| n.at), 1_200.0);
        let many = p.news.iter().filter(|n| n.big).count();
        assert!(any <= 240.0 && big <= 420.0 && many >= 11, "種{seed}: 空き {any}秒 / 大 {big}秒 / {many}個");
    }
}

#[test]
fn a_new_purchase_waits_at_almost_every_visit_of_the_first_week() {
    for seed in 1..=3 {
        let mut p = Player::new(seed);
        p.watch(1_200.0);
        let mut dull = 0;
        for i in 0..28 {
            p.leave([5.0, 6.0, 8.0, 5.0][i % 4] * HOUR);
            if p.s.noren_ready() >= 5.max(p.s.noren) {
                p.s.move_on();
            }
            (0..PERKS.len()).for_each(|k| _ = p.s.learn(k));
            let (before, rate) = (p.news.len(), p.s.calm_rate());
            p.watch(300.0);
            dull += u32::from(p.news.len() == before && p.s.calm_rate() < rate * 1.2);
        }
        assert!(dull <= 3, "種{seed}: 何も変わらない回が {dull}");
    }
}

#[test]
fn the_tower_keeps_growing_for_a_month_and_reaches_the_hidden_floors() {
    let mut p = Player::new(3);
    p.days(28, true);
    let first = |what: &str| p.news.iter().find(|n| n.what == what).map(|n| n.at / 86_400.0);
    let (town, hidden) = (first("町1").unwrap(), first("階 うらがわ").unwrap());
    assert!((0.8..3.0).contains(&town), "最初ののれん分け {town}日");
    assert!((7.0..21.0).contains(&hidden), "裏の階 {hidden}日");
    assert!(p.s.ever.is_finite() && p.s.calm_rate() > 0.0);
}

/// 珍しい客を全部つかまえても、放っておく人の数倍にはならない。
#[test]
fn watching_helps_but_leaving_is_fine() {
    let mut p = Player::new(4);
    p.watch(1_800.0);
    let mut idle = p.s.clone();
    let start = p.s.money;
    for _ in 0..7_200 {
        p.s.step(1.0);
        if p.s.visit.is_some_and(|v| v.age > 3.0) {
            p.s.catch();
        }
    }
    idle.away(7_200.0);
    let gain = (p.s.money - start) / (idle.money - start);
    eprintln!("つきっきり / 放置 = {gain:.2}");
    assert!((1.2..3.0).contains(&gain));
}

#[test]
#[ignore = "人が読むための進み方の一覧"]
fn report() {
    let mut p = Player::new(3);
    p.watch(3.0 * HOUR);
    let mut last = 0.0;
    for n in &p.news {
        eprintln!("見続け{:>8} (+{:>7}) {} {}", spell(n.at), spell(n.at - last), if n.big { "■" } else { " " }, n.what);
        last = n.at;
    }
    for renew in [false, true] {
        let mut p = Player::new(3);
        p.days(if renew { 28 } else { 10 }, renew);
        let mut last = 0.0;
        for n in p.news.iter().filter(|n| n.big || n.at < 1_300.0) {
            eprintln!("{:>8} (+{:>7}) {} {}", spell(n.at), spell(n.at - last), if n.big { "■" } else { " " }, n.what);
            last = n.at;
        }
        for day in 0..28 {
            let count = |big: bool| p.news.iter().filter(|n| n.big == big && (n.at / 86_400.0) as u32 == day).count();
            eprintln!("{}日目: 大{} 小{}", day + 1, count(true), count(false));
        }
        eprintln!("階{} 台{:?} 秒{:.2e} 通算{:.2e} のれん{} 町{}", p.s.open(), p.s.count, p.s.calm_rate(), p.s.ever, p.s.noren, p.s.town);
    }
}
