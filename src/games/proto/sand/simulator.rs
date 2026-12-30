//! 砂 — 自動プレイ。考えて置くほど長く続くことと、1回の長さを確かめる。

use super::logic::{State, RAINBOW, W};

const TRIES: usize = 11;

/// 落とした後の盤の良し悪し。つながりかけの色が横に長いほど高い。
fn worth(s: &State, before: u32) -> f32 {
    let mut span = 0;
    for color in 1..=s.color_count() as u8 {
        let mut seen = vec![false; s.grain.len()];
        for start in 0..s.grain.len() {
            if seen[start] || s.grain[start] != color {
                continue;
            }
            let (mut lo, mut hi, mut stack) = (W, 0, vec![start]);
            seen[start] = true;
            while let Some(i) = stack.pop() {
                let (x, y) = (i as i32 % W, i as i32 / W);
                (lo, hi) = (lo.min(x), hi.max(x));
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Some(j) = s.cell(x + dx, y + dy) {
                        if !seen[j] && (s.grain[j] == color || s.grain[j] == RAINBOW) {
                            seen[j] = true;
                            stack.push(j);
                        }
                    }
                }
            }
            span = span.max(hi - lo);
        }
    }
    (s.score - before) as f32 + span as f32 * 6.0 + s.peak() as f32 * 9.0
}

fn wait(s: &mut State) {
    for _ in 0..400 {
        s.advance();
        if s.at_rest() || s.over.is_some() {
            return;
        }
    }
}

fn play(seed: u32, thoughtful: bool, max_drops: u32) -> State {
    let mut s = State::new(seed, 0);
    s.advance();
    let mut pick = seed;
    while s.over.is_none() && s.drops < max_drops {
        let mut best = (f32::MIN, 0.0);
        if thoughtful {
            for k in 0..TRIES {
                let x = W as f32 * (k as f32 + 0.5) / TRIES as f32;
                let mut t = s.clone();
                t.nudge(-999.0);
                t.nudge(x);
                t.drop_ball();
                wait(&mut t);
                let v = if t.over.is_some() { f32::MIN } else { worth(&t, s.score) };
                if v > best.0 {
                    best = (v, x);
                }
            }
        } else {
            pick = pick.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            best.1 = (pick >> 16) as f32 % W as f32;
        }
        s.nudge(-999.0);
        s.nudge(best.1);
        s.drop_ball();
        wait(&mut s);
    }
    s
}

#[test]
#[ignore = "人が読むための進行の書き出し"]
fn report() {
    for thoughtful in [false, true] {
        for seed in [3, 11, 29, 77] {
            let s = play(seed, thoughtful, 220);
            eprintln!(
                "think {thoughtful} seed {seed}: drops {} score {} clears {} chain {} {:.1}min over {}",
                s.drops, s.score, s.clears, s.best_chain, s.clock as f32 / 3600.0, s.over.is_some()
            );
        }
    }
}

#[test]
fn choosing_where_to_drop_outlasts_dropping_anywhere() {
    const SEEDS: [u32; 2] = [3, 11];
    let careless = SEEDS.map(|seed| play(seed, false, 400));
    let careful = SEEDS.map(|seed| play(seed, true, 100));
    for (a, b) in careless.iter().zip(&careful) {
        assert!(a.over.is_some(), "でたらめに落としても終わらない");
        assert!(b.over.is_none() && b.drops > a.drops, "考えて置いても長く続かない: {} vs {}", b.drops, a.drops);
    }
}

#[test]
fn a_bridge_of_one_color_disappears_and_the_sand_above_falls() {
    let mut s = State::new(1, 0);
    s.advance();
    let floor = (s.h - 1) * W;
    for x in 0..W {
        s.grain[(floor + x) as usize] = 1;
        s.grain[(floor - W + x) as usize] = 2 + (x % 2) as u8;
    }
    for _ in 0..80 {
        s.advance();
    }
    assert_eq!(s.clears, 1);
    assert!(s.score >= W as u32);
    assert!((0..W).all(|x| s.grain[(floor + x) as usize] >= 2), "上の砂が床まで落ちる");
}

#[test]
fn rainbow_sand_joins_any_color_but_never_clears_alone() {
    let mut s = State::new(1, 0);
    s.advance();
    let floor = ((s.h - 1) * W) as usize;
    for x in 0..W as usize {
        s.grain[floor + x] = RAINBOW;
    }
    for _ in 0..40 {
        s.advance();
    }
    assert_eq!(s.clears, 0);
    s.grain[floor + 10] = 3;
    for _ in 0..60 {
        s.advance();
    }
    assert_eq!(s.clears, 1);
}

#[test]
fn sand_that_only_touches_the_same_wall_is_left_behind() {
    let mut s = State::new(1, 0);
    s.advance();
    let floor = ((s.h - 1) * W) as usize;
    for x in 0..W as usize {
        s.grain[floor + x] = 1;
    }
    // 橋と同じ色だが、間を別の色で隔てられた1粒。
    for up in 1..=3 {
        for x in 0..W as usize {
            s.grain[floor - up * W as usize + x] = if x < W as usize / 2 { 2 } else { 3 };
        }
    }
    s.grain[floor - 4 * W as usize] = 1;
    for _ in 0..6 {
        s.advance();
    }
    assert_eq!(s.flash.as_ref().map(|f| f.cells.len()), Some(W as usize));
}
