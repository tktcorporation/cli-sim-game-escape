//! もぐら — 自動プレイ。1日に何度か覗く人を模し、覗くたびに何かが変わっている
//! ことと、最後の名所までの長さを確かめる。

use super::logic::{Desk, State, Tool, FLARE, RUB_H, RUB_W};
use super::world::{index, Sight, HOME};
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
        let seen = |x: f32, y: f32| index(x as i32, y as i32).is_some_and(|i| s.world.lit[i] > 0.1);
        // 途中に見えている塊と鉱脈があれば寄っていく。
        let lump = s.world.lumps.iter().filter(|l| !l.taken && seen(l.x, l.y) && (l.x - fx).hypot(l.y - fy) < 40.0).map(|l| (l.x, l.y)).next();
        let stop = s
            .world
            .veins
            .iter()
            .filter(|v| v.node.is_none() && v.y > fy && v.y < gy && (v.x - fx).hypot(v.y - fy) < 60.0)
            .filter(|v| seen(v.x, v.y))
            .map(|v| (v.x, v.y))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let points: Vec<_> = lump.into_iter().chain(stop).chain([(gx, gy)]).collect();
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
    relics: usize,
}

/// 朝昼晩と寝る前に2分ずつ覗く。
fn live(seed: u32, days: u32) -> Vec<Visit> {
    climb_down(&mut State::new(seed), days)
}

/// 届いた塊を、棚に並べ終えるまでこする。
fn rub_all(s: &mut State) {
    while !s.bag.is_empty() {
        s.open_desk();
        let (left, top) = s.rub_corner();
        let (vw, vh) = s.view.get();
        for i in 0..400 {
            if matches!(&s.desk, Some(Desk::Rub(r)) if r.out > 0) {
                break;
            }
            let (x, y) = (left + (i * 5 % RUB_W) as f32, top + (i * 5 / RUB_W * 9 % RUB_H) as f32);
            s.step(Touch { x: x / vw, y: y / vh, down: true, pressed: false, released: false });
        }
        s.desk = None;
    }
}

fn climb_down(s: &mut State, days: u32) -> Vec<Visit> {
    let (mut hours, mut log) = (0.0, Vec::new());
    for visit in 0..days * 4 {
        s.collect();
        rub_all(s);
        for _ in 0..if visit == 0 { 10 } else { 4 } {
            shop(s);
            draw(s);
            wait(s, 30);
        }
        shop(s);
        draw(s);
        log.push(Visit { hours, found: s.found.iter().filter(|&&f| f).count(), depth: s.deepest(), income: s.income(), levels: s.levels, relics: s.relics.iter().filter(|&&r| r).count() });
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
            eprintln!("  {:>5.0}h 名所{} 深さ{:>3}m 稼ぎ{:.1}/秒 {:?} 棚{}", v.hours, v.found, v.depth, v.income, v.levels, v.relics);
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

#[test]
fn the_shelf_starts_filling_on_the_first_day_and_the_first_mountain_never_finishes_it() {
    for seed in [3, 11, 29, 77] {
        let log = live(seed, 14);
        assert!(log.iter().any(|v| v.hours < 5.0 && v.relics > 0), "seed {seed}: 初日に掘り出し物が無い");
        let last = log.last().unwrap().relics;
        assert!((3..=12).contains(&last), "seed {seed}: 1つめの山で {last} 種");
    }
}

#[test]
fn the_next_mountain_keeps_the_shelf_and_goes_faster() {
    let mut s = State::new(3);
    let first = climb_down(&mut s, 14).last().unwrap().hours;
    wait(&mut s, 10);
    let shelf = s.relics;
    assert!(!s.climb(), "一度目は確かめるだけ");
    assert!(s.climb());
    assert_eq!((s.mountain, s.relics, s.coins), (1, shelf, 0.0));
    let second = climb_down(&mut s, 14).last().unwrap().hours;
    assert!(second < first, "{second}時間 vs {first}時間");
    assert!(s.relics.iter().filter(|&&r| r).count() > shelf.iter().filter(|&&r| r).count());
}

#[test]
fn the_replay_ends_by_itself_and_leaves_the_same_ground_as_collecting_at_once() {
    let away = || {
        let mut s = State::new(11);
        draw(&mut s);
        wait(&mut s, 20);
        s.leave(6.0 * HOUR);
        s
    };
    let (mut watched, mut skipped) = (away(), away());
    assert!(watched.replay().is_some());
    let hidden = watched.world.dug.iter().filter(|&&d| d).count();
    wait(&mut watched, 12);
    assert!(watched.replay().is_none(), "早回しが終わらない");
    watched.collect();
    skipped.collect();
    assert!(watched.world.dug.iter().filter(|&&d| d).count() > hidden);
    assert_eq!(watched.world.dug, skipped.world.dug);
    assert_eq!(watched.world.lit, skipped.world.lit);
}

#[test]
fn a_firefly_comes_while_watching_and_lights_the_dark_where_it_is_caught() {
    for seed in [3, 11, 29] {
        let mut s = State::new(seed);
        draw(&mut s);
        let mut waited = 0;
        while s.fly.as_ref().is_none_or(|f| f.age < 30) {
            s.step(Touch::default());
            waited += 1;
            assert!(waited < 60 * 60, "seed {seed}: 1分眺めても蛍が来ない");
        }
        let f = s.fly.as_ref().unwrap();
        let (x, y) = (f.x, f.y);
        let (vw, vh) = s.view.get();
        let lit = |s: &State| index(x as i32, (y + FLARE * 0.4) as i32).map_or(1.0, |i| s.world.lit[i]);
        let touch = Touch { x: (x - s.camera.0) / vw, y: (y - s.camera.1) / vh, down: true, pressed: true, released: false };
        s.step(touch);
        assert!(s.fly.is_none() && s.lamps.len() == 1);
        assert!(lit(&s) > 0.5);
    }
}

#[test]
fn pressing_the_mole_hurries_it_without_replacing_the_wait() {
    // 押し続けても数倍どまり。留守にして戻る理由を残す。
    let dug = |press: bool| {
        let mut s = State::new(3);
        s.levels = [2, 0, 4];
        s.refresh();
        let from = s.nodes.len() - 1;
        s.plan(from, &[(HOME.0, 900.0)]);
        for n in 0..20 * 60 {
            let mole = &s.nodes[s.routes[0].from];
            let (vw, vh) = s.view.get();
            let at = ((mole.x - s.camera.0) / vw, (mole.y - s.camera.1) / vh);
            s.step(Touch { x: at.0, y: at.1, down: press, pressed: press && n == 0, released: false });
        }
        s.nodes.len() as f32
    };
    let (still, pressed) = (dug(false), dug(true));
    assert!(pressed > still * 1.1, "{pressed} vs {still}");
    assert!(pressed < still * 6.0, "{pressed} vs {still}");
}

#[test]
fn rubbing_brings_out_the_relic_and_an_empty_bag_opens_the_shelf() {
    let mut s = State::new(3);
    s.bag = vec![5];
    s.open_desk();
    assert!(matches!(&s.desk, Some(Desk::Rub(r)) if !r.touched()));
    rub_all(&mut s);
    assert!(s.relics[5] && s.bag.is_empty());
    s.open_desk();
    assert!(matches!(s.desk, Some(Desk::Shelf)));
}

#[test]
fn closing_the_reveal_never_pays_for_the_same_lump_twice() {
    let mut s = State::new(3);
    s.bag = vec![5];
    rub_all(&mut s);
    let coins = s.coins;
    assert!(s.bag.is_empty() && s.dirty);
    s.open_desk();
    assert!(matches!(s.desk, Some(Desk::Shelf)));
    assert_eq!(s.coins, coins);
}

#[test]
fn work_goes_on_while_the_harvest_waits_to_be_collected() {
    let mut s = State::new(11);
    draw(&mut s);
    s.leave(60.0);
    wait(&mut s, 8);
    assert!(s.replay().is_none());
    let (coins, dug) = (s.coins, s.nodes.len());
    let waiting = s.harvest.clone().unwrap();
    draw(&mut s);
    wait(&mut s, 60);
    assert!(s.coins > coins && s.nodes.len() > dug);
    assert!(s.replay().is_none(), "後から掘った分で早回しが戻らない");
    assert_eq!(s.harvest.as_ref().unwrap().coins, waiting.coins);
}
