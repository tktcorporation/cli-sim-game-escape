//! 短夜の自動プレイ。夜の数・持ち帰り・夜明けまでの長さを測る。

use super::super::state::{LANTERN_Y, WORLD_W};
use super::logic::*;

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    /// 灯を動かさない。
    Still,
    /// 何も見ずに左右へ往復する。
    Sweep,
    /// 0.4秒ごとに行き先を決め直す人間らしい手。
    Clumsy,
    /// 毎tick最善の場所を選ぶ手。
    Sharp,
}

/// その場所を照らした時の見返り。焼ける魔物と、拾える火種を足す。
fn worth(n: &Night, p: &Progress, x: f64) -> f64 {
    let burnable: f64 = beams(x, p)
        .iter()
        .map(|c| {
            n.shades
                .iter()
                .filter(|s| (s.x - c).abs() <= p.half_width() && s.y > 0.0)
                .map(|s| (s.value.max(1) as f64 / s.hp.max(4.0)) * (1.0 + s.y / LANTERN_Y))
                .sum::<f64>()
        })
        .sum();
    let moon = n.shades.iter().any(|s| s.max_hp > 3000.0 && (s.x - x).abs() <= p.half_width());
    let gatherable: f64 =
        n.embers.iter().filter(|e| !e.caught && e.y > LANTERN_Y - 25.0 && (e.x - x).abs() < 8.0).map(|e| e.value as f64).sum();
    burnable * 6.0 + gatherable * 0.8 + if moon { 50.0 } else { 0.0 } - (x - n.x).abs() * 0.01
}

fn play_night(game: &mut ShortNight, hand: Hand) -> f64 {
    game.start_night();
    let mut ticks = 0;
    while let Some(n) = &game.night {
        let every = match hand {
            Hand::Still | Hand::Sweep => u32::MAX,
            Hand::Clumsy => 4,
            Hand::Sharp => 1,
        };
        if every != u32::MAX && ticks % every == 0 {
            let best = (0..=30)
                .map(|i| i as f64 / 30.0 * WORLD_W)
                .max_by(|a, b| worth(n, &game.progress, *a).total_cmp(&worth(n, &game.progress, *b)))
                .unwrap_or(0.0);
            game.steer(best);
        }
        if hand == Hand::Sweep {
            game.steer(WORLD_W * (0.5 + 0.45 * (ticks as f64 * 0.09).sin()));
        }
        game.tick();
        ticks += 1;
        assert!(ticks < 5000, "夜が終わらない");
    }
    ticks as f64 / TICKS_PER_SEC
}

/// 買えるものを安い順に買う。`lean` の枝を優先する。
fn shop(p: &mut Progress, lean: usize) -> Vec<&'static str> {
    let mut bought = Vec::new();
    loop {
        // 満月に届いたら、そのぶんは取り崩さない。
        if p.affordable(Node::Moon) {
            p.buy(Node::Moon);
            bought.push(Node::Moon.name());
            continue;
        }
        let pick = Node::ALL
            .into_iter()
            .filter(|&n| n != Node::Moon && p.affordable(n))
            .min_by_key(|&n| p.cost(n).unwrap() * if n.place().0 as usize == lean { 2 } else { 3 });
        match pick {
            Some(n) => {
                p.buy(n);
                bought.push(n.name());
            }
            None => return bought,
        }
    }
}

struct Career {
    nights: u32,
    minutes: f64,
    gains: Vec<u64>,
    empty_handed: u32,
}

fn career(seed: u32, hand: Hand, lean: usize, log: bool) -> Career {
    let mut game = ShortNight::default();
    game.progress.seed = seed;
    let (mut secs, mut gains, mut empty_handed) = (0.0, Vec::new(), 0);
    while game.progress.dawn.is_none() && game.progress.nights < 120 {
        secs += play_night(&mut game, hand);
        let last = game.last.unwrap();
        gains.push(last.gained);
        let bought = shop(&mut game.progress, lean);
        if bought.is_empty() {
            empty_handed += 1;
        }
        if log {
            eprintln!(
                "{:>3}夜 {:>4.0}秒 +{:<5} 撃破{:<4} 連{:<3} {}",
                game.progress.nights, secs, last.gained, last.kills, last.best_chain, bought.join(" ")
            );
        }
    }
    Career { nights: game.progress.nights, minutes: secs / 60.0, gains, empty_handed }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// 灯を動かすことが結果に効く。何も見ずに往復するより、見て動かす方が稼げる。
#[test]
fn looking_where_to_shine_pays_from_the_first_night() {
    let first = |hand| median((1..=24).map(|s| career_nights(s * 977, hand, 1)[0] as f64).collect());
    let (still, sweep, look) = (first(Hand::Still), first(Hand::Sweep), first(Hand::Clumsy));
    assert!(look >= still * 3.0, "見て動かす {look} / 動かさない {still}");
    assert!(look >= sweep * 1.3, "見て動かす {look} / 往復 {sweep}");
}

/// どの枝を先に伸ばしても夜明けに届き、どれか1本だけが正解にならない。
#[test]
fn every_branch_reaches_dawn_in_one_sitting() {
    let nights: Vec<f64> = (0..3)
        .map(|lean| {
            let runs: Vec<Career> = (1..=12).map(|s| career(s * 977, Hand::Clumsy, lean, false)).collect();
            let minutes = median(runs.iter().map(|r| r.minutes).collect());
            assert!((5.0..=20.0).contains(&minutes), "枝{lean}: 夜明けまで {minutes:.1}分");
            assert!(runs.iter().all(|r| r.empty_handed <= 2), "枝{lean}: 何も買えない夜が続く");
            median(runs.iter().map(|r| r.nights as f64).collect())
        })
        .collect();
    let (min, max) = (nights.iter().copied().fold(f64::MAX, f64::min), nights.iter().copied().fold(0.0, f64::max));
    assert!(max <= min * 1.6, "枝ごとの夜の数が離れすぎている: {nights:?}");
}

fn career_nights(seed: u32, hand: Hand, count: u32) -> Vec<u64> {
    let mut game = ShortNight::default();
    game.progress.seed = seed;
    (0..count)
        .map(|_| {
            play_night(&mut game, hand);
            game.last.map_or(0, |o| o.gained)
        })
        .collect()
}

/// 伸ばしきった木でも、夜は必ず終わる。
#[test]
fn a_fully_grown_tree_still_has_a_night_that_ends() {
    let mut game = ShortNight::default();
    for node in Node::ALL {
        game.progress.levels[node.index()] = node.max_level();
    }
    let secs = play_night(&mut game, Hand::Sharp);
    assert!(secs < 120.0, "{secs}秒");
}

#[test]
#[ignore]
fn career_report() {
    career(7, Hand::Clumsy, 1, true);
    for hand in [("動かさない", Hand::Still), ("往復", Hand::Sweep), ("ふつう", Hand::Clumsy), ("上手", Hand::Sharp)] {
        for lean in 0..3 {
            let runs: Vec<Career> = (1..=12).map(|s| career(s * 977, hand.1, lean, false)).collect();
            eprintln!(
                "{} 枝{lean}: 夜明けまで {:.0}夜 {:.1}分  最初の夜 {:.0}  手ぶら {:.0}夜",
                hand.0,
                median(runs.iter().map(|r| r.nights as f64).collect()),
                median(runs.iter().map(|r| r.minutes).collect()),
                median(runs.iter().map(|r| r.gains[0] as f64).collect()),
                median(runs.iter().map(|r| r.empty_handed as f64).collect()),
            );
        }
    }
}
