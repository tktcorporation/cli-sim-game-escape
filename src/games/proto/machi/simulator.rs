//! ひろがる街の自動プレイ。広がる間隔と、並べ方の差を確かめる。

use super::data::*;
use super::logic::*;
use crate::games::proto::Rng;

const DT: f32 = 0.1;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Style {
    /// 相性を予想し、見つけた相性が重なるように並べ直す。
    Clever,
    /// でたらめに動かす。
    Random,
    /// 手本どおりの最初の1手の後は、土地を開くだけ。
    Idle,
}

struct Player {
    s: State,
    style: Style,
    rng: Rng,
    /// 1手に掛ける時間 (秒)。
    pace: f32,
    wait: f32,
    log: Vec<(f64, String)>,
    moves: u32,
    /// 新しい相性のうち、駒を動かして見つけた数。
    aimed: u32,
}

impl Player {
    fn new(seed: u32, style: Style) -> Self {
        Self { s: State::new(seed), style, rng: Rng::new(seed ^ 0xBEEF), pace: 5.0, wait: 2.0, log: vec![], moves: 0, aimed: 0 }
    }

    /// 1手。人の手に合わせて、盤の一部だけを見て選ぶ。
    fn act(&mut self) {
        self.wait = self.pace;
        let sale: Vec<usize> = (0..PLOTS).filter(|&p| self.s.for_sale(p)).collect();
        if self.s.money >= self.s.price() && !sale.is_empty() {
            let p = sale[self.rng.below(sale.len())];
            self.s.buy(p);
            self.note(false);
            return;
        }
        let pieces: Vec<usize> = (0..CELLS).filter(|&c| self.s.movable(c)).collect();
        let spots: Vec<usize> = (0..CELLS).filter(|&c| self.s.is_open(c)).collect();
        let any = |v: &[usize], r: &mut Rng| v[r.below(v.len())];
        match self.style {
            Style::Idle if self.s.found > 0 => return,
            Style::Idle => {
                self.s.shift(7 * SIDE + 6, 7 * SIDE + 7);
            }
            Style::Random => {
                let (a, b) = (any(&pieces, &mut self.rng), any(&spots, &mut self.rng));
                self.s.shift(a, b);
            }
            Style::Clever => {
                let mut best = (self.s.rate * 1.001, None);
                for _ in 0..24 {
                    let (a, b) = (any(&pieces, &mut self.rng), any(&spots, &mut self.rng));
                    let mut t = self.s.clone();
                    if t.shift(a, b) && t.rate > best.0 {
                        best = (t.rate, Some((a, b)));
                    }
                }
                if let Some((a, b)) = best.1 {
                    self.s.shift(a, b);
                }
            }
        }
        self.moves += 1;
        self.note(true);
    }

    fn note(&mut self, by_hand: bool) {
        for e in std::mem::take(&mut self.s.events) {
            let line = match e {
                Event::Found { law, .. } => {
                    self.aimed += u32::from(by_hand);
                    format!("相性 {}{}", LAWS[law].name, if by_hand { "" } else { " (開いた時)" })
                }
                Event::Opened { plot } => format!("土地{} ({plot}) 毎秒{:.0}", self.s.opened(), self.s.rate),
                Event::Widened => "引く".into(),
                _ => continue,
            };
            self.log.push((self.s.time, line));
        }
    }

    fn watch(&mut self, secs: f64) {
        let end = self.s.time + secs;
        while self.s.time < end {
            self.s.step(DT);
            self.note(false);
            self.wait -= DT;
            if self.wait <= 0.0 {
                self.act();
            }
        }
    }

    fn when(&self, what: &str) -> Option<f64> {
        self.log.iter().find(|l| l.1.starts_with(what)).map(|l| l.0 / 60.0)
    }

    /// 1日4回、5分ずつ開く。
    fn live(&mut self, days: u32) {
        for i in 0..days * 4 {
            self.s.away([5.0, 5.0, 5.0, 8.7][i as usize % 4] * 3600.0);
            self.watch(300.0);
        }
    }
}

const SEEDS: std::ops::Range<u32> = 1..9;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// 買う順番しか決めることの無い遊びにしない。同じ土地の数でも、並べ方で稼ぎが開く。
#[test]
fn arranging_with_a_guess_beats_arranging_at_random() {
    let rate = |style| {
        median(SEEDS.map(|seed| {
            let mut p = Player::new(seed, style);
            p.watch(900.0);
            p.s.rate
        }).collect())
    };
    let (clever, random, idle) = (rate(Style::Clever), rate(Style::Random), rate(Style::Idle));
    assert!(clever > random * 3.0, "考えて並べた {clever:.0} / でたらめ {random:.0}");
    assert!(random > idle * 20.0, "でたらめ {random:.0} / 触らない {idle:.0}");
}

/// 出だしは次々に起き、20分までは間が空きすぎない。
#[test]
fn something_new_keeps_coming_for_the_first_twenty_minutes() {
    for seed in SEEDS {
        let mut p = Player::new(seed, Style::Clever);
        p.watch(1200.0);
        let pull = p.when("引く").unwrap();
        assert!((2.0..8.0).contains(&pull), "種{seed}: 画面が引くのは {pull:.1}分");
        let mut last = 0.0;
        for (t, what) in &p.log {
            let limit = if *t < 300.0 { 120.0 } else { 420.0 };
            assert!(t - last < limit, "種{seed}: {what} まで {:.1}分 空いた", (t - last) / 60.0);
            last = *t;
        }
    }
}

/// どの相性も見つけられ、そのほとんどは土地を開いた時の偶然でなく、手で並べて見つかる。
#[test]
fn most_laws_are_found_by_hand() {
    let mut p = Player::new(2, Style::Clever);
    p.watch(1200.0);
    p.live(4);
    assert_eq!((p.s.found_count() as usize, p.s.opened()), (LAWS.len(), PLOTS));
    assert!(p.aimed as usize * 4 > LAWS.len() * 3, "手で見つけたのは{}", p.aimed);
}

/// 触らなくても土地は開き続け、どこから遊んでも止まらない。
#[test]
fn a_long_absence_never_stalls_or_breaks_the_town() {
    for style in [Style::Clever, Style::Random, Style::Idle] {
        let mut p = Player::new(11, style);
        let mut land = 0;
        for _ in 0..6 {
            p.watch(300.0);
            p.s.away(30.0 * 86_400.0);
            assert!(p.s.money.is_finite() && p.s.opened() >= land);
            land = p.s.opened();
        }
        assert!(land > TOWN_PLOTS, "{style:?}: 土地{land}");
    }
}

#[test]
#[ignore = "人が読むための進み方の書き出し"]
fn report() {
    for style in [Style::Clever, Style::Random, Style::Idle] {
        let mut p = Player::new(5, style);
        p.watch(1500.0);
        let mut last = 0.0;
        for (t, what) in &p.log {
            eprintln!("■ {:6.1}分 (+{:5.1}) {what}", t / 60.0, (t - last) / 60.0);
            last = *t;
        }
        eprintln!("■ {style:?} 25分: 土地{} 相性{} 満開{} 住人{} 毎秒{:.0} 手{} 狙い{}", p.s.opened(), p.s.found_count(), p.s.blooms(), p.s.people, p.s.rate, p.moves, p.aimed);
        for day in 1..=5 {
            p.live(1);
            eprintln!("■ {style:?} {day}日目: 土地{} 相性{} 満開{} 住人{} 毎秒{:.2e} 値段{:.2e}", p.s.opened(), p.s.found_count(), p.s.blooms(), p.s.people, p.s.rate, p.s.price());
        }
    }
}

/// 途中の街を、ブラウザで開いて見るためのセーブとして書き出す。
#[test]
#[ignore = "途中の街のセーブの書き出し"]
fn towns() {
    let mut p = Player::new(3, Style::Clever);
    let write = |p: &Player, name: &str| std::fs::write(format!("target/town-{name}.json"), super::codec::encode(&p.s, Default::default()).unwrap()).unwrap();
    p.watch(45.0);
    write(&p, "early");
    while p.s.opened() < TOWN_PLOTS - 1 {
        p.watch(5.0);
    }
    p.watch(40.0);
    write(&p, "before");
    while p.s.opened() < TOWN_PLOTS {
        p.watch(1.0);
    }
    write(&p, "wide");
    p.watch(600.0);
    write(&p, "region");
    p.live(4);
    write(&p, "late");
}

#[test]
#[ignore = "人が読むための、種ごとのばらつき"]
fn spread() {
    for style in [Style::Clever, Style::Random, Style::Idle] {
        for seed in [1, 2, 3, 4] {
            let mut p = Player::new(seed, style);
            p.watch(1800.0);
            eprintln!("■ {style:?} 種{seed} 引く{:?}分 相性9まで{:?} 30分: 土地{} 相性{} 狙い{} 毎秒{:.0}", p.when("引く").map(|m| m.round()), p.log.iter().filter(|l| l.1.starts_with("相性")).nth(8).map(|l| (l.0 / 60.0).round()), p.s.opened(), p.s.found_count(), p.aimed, p.s.rate);
        }
    }
}
