//! 花火 — 自動プレイ。選んでつけた火が、でたらめな火より報われることを確かめる。

use super::logic::{Flame, Phase, State};

/// その玉に今つけたら、いくつ咲くか。
fn foresee(s: &State, i: usize) -> u32 {
    let mut t = s.clone();
    t.ignite(i);
    for _ in 0..3000 {
        t.advance();
        if t.phase != Phase::Burning {
            break;
        }
    }
    t.chain - s.chain
}

/// 広がりの届く数だけを見て選ぶ、人の目に近い読み。
fn eyeball(s: &State, i: usize) -> f32 {
    let a = &s.shells[i];
    let near = |x: f32, y: f32| {
        s.shells.iter().filter(|b| b.flame == Flame::Waiting && (b.x - x).hypot(b.y - y) < 20.0).count() as f32
    };
    near(a.x, a.y) + 0.15 * s.reach(a.kind)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Skill {
    Random,
    Eye,
    Perfect,
}

fn play(seed: u32, skill: Skill, max_nights: u32) -> State {
    let mut s = State::new(seed, 0);
    let mut pick = seed as usize;
    while !matches!(s.phase, Phase::Over(_)) && s.night < max_nights {
        match s.phase.clone() {
            Phase::Aim => {
                let waiting: Vec<usize> = (0..s.shells.len()).filter(|&i| s.shells[i].flame == Flame::Waiting).collect();
                pick = pick.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
                let i = match skill {
                    Skill::Random => waiting[(pick >> 8) % waiting.len()],
                    Skill::Eye => waiting.iter().copied().max_by(|&a, &b| eyeball(&s, a).total_cmp(&eyeball(&s, b))).unwrap(),
                    Skill::Perfect => waiting.iter().copied().max_by_key(|&i| foresee(&s, i)).unwrap(),
                };
                s.ignite(i);
            }
            Phase::Draft(_) => {
                pick = pick.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
                s.choose((pick >> 8) % 3);
            }
            _ => s.advance(),
        }
    }
    s
}

#[test]
#[ignore = "人が読むための進行の書き出し"]
fn report() {
    for skill in [Skill::Random, Skill::Eye, Skill::Perfect] {
        let mut nights: Vec<u32> = (1..=24).map(|seed| play(seed * 7 + 1, skill, 30).night).collect();
        nights.sort_unstable();
        eprintln!("{skill:?}: 中央値 第{}夜  {nights:?}", nights[12]);
    }
    for seed in 1..=9 {
        let s = State::new(seed * 13, 0);
        let eye = (0..s.shells.len()).max_by(|&a, &b| eyeball(&s, a).total_cmp(&eyeball(&s, b))).unwrap();
        let mut all: Vec<u32> = (0..s.shells.len()).map(|i| foresee(&s, i)).collect();
        all.sort_unstable();
        eprintln!("第1夜 玉{} 目標{} 目で選ぶと{} 玉ごとの連鎖 {all:?}", s.shells.len(), s.goal, foresee(&s, eye));
    }
}

#[test]
fn choosing_the_shell_carries_you_further_than_luck() {
    let median = |skill| {
        let mut n: Vec<u32> = (1..=11).map(|seed| play(seed * 7 + 1, skill, 30).night).collect();
        n.sort_unstable();
        n[5]
    };
    let (luck, perfect) = (median(Skill::Random), median(Skill::Perfect));
    assert!(perfect >= luck + 3, "玉を選ぶ意味が薄い: {perfect} vs {luck}");
}

#[test]
fn every_run_ends_and_the_last_night_is_reachable() {
    assert!((1..=8).any(|seed| play(seed, Skill::Perfect, 30).finished()), "最後の夜に届かない");
    for seed in 1..=8 {
        let s = play(seed, Skill::Random, 30);
        assert!(matches!(s.phase, Phase::Over(_)), "seed {seed}: 第{}夜まで終わらない", s.night);
    }
}

#[test]
fn a_shell_drifting_into_a_lingering_bloom_still_joins_the_chain() {
    let mut s = State::new(3, 0);
    s.shells.truncate(1);
    s.shells[0].kind = super::logic::Kind::Botan;
    s.ignite(0);
    for _ in 0..80 {
        s.advance();
        assert_eq!(s.phase, Phase::Burning, "牡丹がまだ燃えているのに夜が終わる");
    }
}
