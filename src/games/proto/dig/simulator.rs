//! 掘る — 自動プレイ。帰り時の判断が効くことと、核まで届く長さを確かめる。

use super::logic::{Core, Phase, State, Tool};
use super::world::{Ore, SURFACE};

/// どこまで粘ってから帰るか。帰るのに要る時間へ足す余裕 (秒)。
fn play(seed: u32, margin: f32, limit_secs: f32) -> (State, f32, Vec<u32>) {
    let mut s = State::new(seed);
    let mut earned = Vec::new();
    let mut last_dives = 0;
    let mut target: Option<usize> = None;
    let mut given_up = Vec::new();
    let mut chasing = 0;
    while s.core != Core::Home && (s.clock as f32) < limit_secs * 60.0 {
        match s.phase {
            Phase::Home => {
                if s.cargo.is_empty() {
                    while let Some(t) = Tool::ALL.into_iter().filter(|&t| s.cost(t).is_some_and(|c| c <= s.coins)).min_by_key(|&t| s.cost(t)) {
                        s.buy(t);
                    }
                    s.advance(Some((s.x, s.y + 40.0)));
                } else {
                    s.advance(None);
                }
            }
            Phase::Faint(_) => s.advance(None),
            Phase::Dive => {
                let full = s.cargo.len() >= s.bag_max();
                if s.homing || full || s.core == Core::Carried || s.air < s.way_home() + margin {
                    s.go_home();
                    s.advance(None);
                    continue;
                }
                if target.is_none_or(|i| s.world.nuggets[i].taken) || chasing > 480 {
                    if chasing > 480 {
                        given_up.extend(target);
                    }
                    chasing = 0;
                    let here = (s.x, s.y);
                    target = s
                        .world
                        .nuggets
                        .iter()
                        .enumerate()
                        .filter(|(i, n)| !n.taken && !given_up.contains(i))
                        .max_by(|(_, a), (_, b)| {
                            let score = |n: &super::world::Nugget| n.ore.value() as f32 / (20.0 + (n.x - here.0).hypot(n.y - here.1)).powf(1.6);
                            score(a).total_cmp(&score(b))
                        })
                        .map(|(i, _)| i);
                }
                let reach = s.air_max() * 14.0;
                let goal = if s.world.core.1 - (s.y) < reach && s.levels[0] >= 3 {
                    s.world.core
                } else {
                    target.map(|i| (s.world.nuggets[i].x, s.world.nuggets[i].y)).unwrap_or(s.world.core)
                };
                s.advance(Some(goal));
                chasing += 1;
            }
        }
        if s.dives != last_dives {
            last_dives = s.dives;
            given_up.clear();
            earned.push(s.best_depth);
        }
    }
    let secs = s.clock as f32 / 60.0;
    (s, secs, earned)
}

#[test]
#[ignore = "人が読むための進行の書き出し"]
fn report() {
    for margin in [0.5, 2.0, 6.0] {
        for seed in [3, 11, 29, 77] {
            let (s, secs, depths) = play(seed, margin, 1800.0);
            eprintln!(
                "margin {margin} seed {seed}: core {:?} dives {} {:.1}min levels {:?} coins {} depths {:?}",
                s.core, s.dives, secs / 60.0, s.levels, s.coins, depths
            );
        }
    }
}

#[test]
fn the_core_is_reachable_and_takes_more_than_a_few_dives() {
    for seed in [3, 11, 29] {
        let (s, secs, _) = play(seed, 2.0, 2400.0);
        assert_eq!(s.core, Core::Home, "seed {seed}: 核まで届かない (最深 {}m)", s.best_depth);
        assert!(s.dives >= 6 && secs > 240.0, "seed {seed}: 届くのが早すぎる ({}回 {secs:.0}秒)", s.dives);
    }
}

#[test]
fn a_heavy_bag_makes_the_way_home_longer() {
    let mut s = State::new(5);
    while s.depth_m() < 20 && s.phase != Phase::Faint(0) {
        s.advance(Some((s.x, s.y + 40.0)));
        assert!(s.y > SURFACE as f32 - 10.0);
        if s.clock > 3000 {
            break;
        }
    }
    for _ in 0..10 {
        s.advance(None);
    }
    s.cargo.clear();
    let light = s.way_home();
    s.cargo = vec![Ore::Copper; 8];
    assert!(light > 0.5 && s.way_home() > light * 1.3);
}

#[test]
fn running_out_of_air_drops_the_bag_but_keeps_the_tunnel() {
    let mut s = State::new(5);
    while !matches!(s.phase, Phase::Faint(_)) {
        s.advance(Some((s.x, s.y + 40.0)));
    }
    let dug = s.world.dug.iter().filter(|d| **d).count();
    while s.phase != Phase::Home {
        s.advance(None);
    }
    assert!(s.cargo.is_empty() && dug > 200);
    assert_eq!(s.world.dug.iter().filter(|d| **d).count(), dug);
}
