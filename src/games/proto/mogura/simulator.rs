//! もぐら — 自動プレイ。1日に何度か覗く人を模し、覗くたびに何かが変わっている
//! ことと、最後の名所までの長さを確かめる。

use super::logic::{State, Tool};
use super::world::Sight;
use crate::games::proto::away::HOUR;
use crate::games::proto::Touch;

fn wait(s: &mut State, secs: u32) {
    for _ in 0..secs * 60 {
        s.step(Touch::default());
    }
}

/// 次の名所へ向けて、線の長さいっぱいまで引く。
fn draw(s: &mut State) {
    let Some(next) = s.next_sight() else { return };
    let (gx, gy) = s.world.sights[next as usize];
    let near = |s: &State| {
        let d = |i: usize| (s.nodes[i].x - gx).hypot(s.nodes[i].y - gy);
        (0..s.nodes.len()).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap()
    };
    if s.routes.is_empty() {
        let from = near(s);
        let (fx, fy) = (s.nodes[from].x, s.nodes[from].y);
        // 途中に見えている鉱脈があれば寄っていく。
        let stop = s
            .world
            .veins
            .iter()
            .filter(|v| v.node.is_none() && v.y > fy && v.y < gy && (v.x - fx).hypot(v.y - fy) < 60.0)
            .filter(|v| super::world::index(v.x as i32, v.y as i32).is_some_and(|i| s.world.lit[i] > 0.1))
            .map(|v| (v.x, v.y))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let points: Vec<_> = stop.into_iter().chain([(gx, gy)]).collect();
        s.plan(from, &points);
    } else {
        s.draw_to(0, gx, gy);
    }
}

/// 買えるもののうち、安いものから買う。
fn shop(s: &mut State) {
    while let Some(tool) = Tool::ALL
        .into_iter()
        .filter(|&t| s.cost(t).is_some_and(|c| c <= s.coins))
        .min_by(|&a, &b| s.cost(a).unwrap().total_cmp(&s.cost(b).unwrap()))
    {
        s.buy(tool);
    }
}

struct Visit {
    hours: f64,
    found: usize,
    depth: i32,
    income: f64,
    levels: [u8; 3],
}

/// 朝昼晩と寝る前に2分ずつ覗く。
fn live(seed: u32, days: u32) -> Vec<Visit> {
    let mut s = State::new(seed);
    let (mut hours, mut log) = (0.0, Vec::new());
    for visit in 0..days * 4 {
        s.collect();
        for _ in 0..if visit == 0 { 10 } else { 4 } {
            shop(&mut s);
            draw(&mut s);
            wait(&mut s, 30);
        }
        shop(&mut s);
        draw(&mut s);
        log.push(Visit { hours, found: s.found.iter().filter(|&&f| f).count(), depth: s.deepest(), income: s.income(), levels: s.levels });
        if s.next_sight().is_none() {
            break;
        }
        let gone = [4.0, 5.0, 4.0, 11.0][visit as usize % 4];
        s.leave(gone * HOUR);
        hours += gone;
    }
    log
}

#[test]
#[ignore = "人が読むための進行の書き出し"]
fn report() {
    for seed in [3, 11, 29, 77] {
        eprintln!("seed {seed}");
        for v in live(seed, 14) {
            eprintln!("  {:>5.0}h 名所{} 深さ{:>3}m 稼ぎ{:.1}/秒 {:?}", v.hours, v.found, v.depth, v.income, v.levels);
        }
    }
}

#[test]
fn every_visit_finds_the_tunnel_deeper_and_the_dragon_is_days_away() {
    for seed in [3, 11, 29] {
        let log = live(seed, 14);
        let last = log.last().unwrap();
        assert_eq!(last.found, Sight::ALL.len(), "seed {seed}: 2週間で最後まで届かない ({}m)", last.depth);
        assert!(last.hours >= 36.0, "seed {seed}: {}時間で終わってしまう", last.hours);
        for w in log.windows(2) {
            assert!(w[1].depth > w[0].depth, "seed {seed}: {}h に戻っても掘り進んでいない", w[1].hours);
        }
    }
}

#[test]
fn the_first_sight_comes_within_the_first_session() {
    for seed in [3, 11, 29, 77] {
        assert!(live(seed, 1)[0].found >= 1, "seed {seed}: 最初の5分で何も見つからない");
    }
}

#[test]
fn staying_away_longer_never_earns_past_the_heap() {
    let earned = |hours: f64| {
        let mut s = State::new(3);
        draw(&mut s);
        wait(&mut s, 120);
        s.leave(hours * HOUR);
        s.harvest.unwrap().coins
    };
    assert!(earned(8.0) > earned(1.0) * 4.0, "{} vs {}", earned(8.0), earned(1.0));
    assert!(earned(40.0) <= earned(8.0) * 1.001);
}

#[test]
fn a_line_that_misses_every_vein_still_buys_the_first_tool() {
    for seed in [3, 11, 29, 77] {
        let mut s = State::new(seed);
        for v in &mut s.world.veins {
            v.y = -999.0;
        }
        draw(&mut s);
        s.leave(8.0 * HOUR);
        s.collect();
        assert!(Tool::ALL.iter().any(|&t| s.cost(t).is_some_and(|c| c <= s.coins)), "seed {seed}: ◆{} では何も買えない", s.coins);
    }
}
