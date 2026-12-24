//! 星獣 — 自動プレイ。並べ方が勝敗を分けること、毎日覗けば先へ進めることを確かめる。

use super::beast::{Hue, BEASTS, COUNT};
use super::logic::{Phase, State, LAST_NIGHT, SLOTS};
use crate::games::proto::away::HOUR;
use crate::games::proto::Touch;

fn settle(s: &mut State) {
    for _ in 0..20_000 {
        if matches!(s.phase, Phase::Home) {
            return;
        }
        // 呼んだ獣の顔見せは、触ると閉じる。
        s.step(Touch { pressed: matches!(s.phase, Phase::Calling { .. }), ..Touch::default() });
    }
    panic!("戦いか呼び出しが終わらない");
}

/// 入れ替えて強くなる限り入れ替える。
fn arrange(s: &mut State) {
    loop {
        let mut best = (s.power(&s.slots), s.slots);
        for a in 0..SLOTS {
            for b in a + 1..SLOTS {
                let mut t = s.slots;
                t.swap(a, b);
                if s.power(&t) > best.0 * 1.0001 {
                    best = (s.power(&t), t);
                }
            }
            for beast in s.bench() {
                let mut t = s.slots;
                t[a] = Some(beast);
                if s.power(&t) > best.0 * 1.0001 {
                    best = (s.power(&t), t);
                }
            }
        }
        if best.1 == s.slots {
            return;
        }
        s.slots = best.1;
    }
}

fn fight(s: &mut State) -> bool {
    let night = s.night;
    assert!(s.challenge());
    settle(s);
    s.night > night || s.cleared
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    /// 夜ごとに並べ替える。
    Arranger,
    /// 最初に並んだまま動かさない。
    Careless,
}

fn visit(s: &mut State, style: Style) {
    s.collect();
    loop {
        // 呼べるだけ呼ぶ。仲間が揃ってきたら育てるほうへ回す。
        while s.can_call() && (s.free_calls > 0 || s.collection() < 9) {
            s.call();
            settle(s);
        }
        if style == Style::Arranger {
            arrange(s);
        }
        while s.train() {}
        if s.cleared || !fight(s) {
            return;
        }
    }
}

/// 1日3回覗いて `days` 日過ごす。覗くたびの到達した夜を返す。
fn live(seed: u32, days: u32, style: Style) -> (State, Vec<u32>) {
    let mut s = State::new(seed);
    let mut log = Vec::new();
    for day in 1..=days {
        for gone in [5.0, 6.0, 13.0] {
            s.greet(day);
            visit(&mut s, style);
            log.push(s.night);
            s.leave(gone * HOUR);
        }
    }
    (s, log)
}

#[test]
#[ignore = "人が読むための進行の書き出し"]
fn report() {
    for style in [Style::Careless, Style::Arranger] {
        for seed in [3, 11, 29, 77] {
            let (s, log) = live(seed, 8, style);
            let team: Vec<_> = s.slots.iter().flatten().map(|&b| BEASTS[b].name).collect();
            eprintln!("{} seed {seed} {log:?} 仲間{} 段{} {team:?} clear {}", if style == Style::Arranger { "並べる" } else { "放置  " }, s.collection(), s.level, s.cleared);
        }
    }
    let mut s = State::new(3);
    for n in 1..=LAST_NIGHT {
        s.night = n;
        eprint!("{}:{}{} ", n, s.foe_hue().name(), s.foe_power());
    }
    eprintln!();
}

#[test]
fn rearranging_carries_you_further_than_leaving_the_first_lineup() {
    for seed in [3, 11, 29] {
        let (a, b) = (live(seed, 3, Style::Arranger).1, live(seed, 3, Style::Careless).1);
        assert!(a.last() >= b.last().map(|n| n + 3).as_ref(), "seed {seed}: {a:?} vs {b:?}");
    }
}

#[test]
fn each_day_goes_further_and_the_end_takes_more_than_a_day() {
    for seed in [3, 11, 29] {
        let (s, log) = live(seed, 10, Style::Arranger);
        assert!(s.cleared, "seed {seed}: 10日で最後の夜に届かない {log:?}");
        assert!(log[2] < LAST_NIGHT, "seed {seed}: 初日で終わってしまう");
        assert!(log[0] >= 4, "seed {seed}: 最初の数分で進めない {log:?}");
    }
}

/// 同じ獣・同じ段でも、並べ方だけで勝ち負けが変わる。
#[test]
fn the_same_five_beasts_win_or_lose_by_where_they_stand() {
    let mut s = State::new(1);
    s.greet(1);
    let team = [0, 1, 2, 4, 5];
    for b in team {
        s.ranks[b] = 1;
    }
    s.slots = team.map(Some);
    let mut powers = Vec::new();
    for a in 0..SLOTS {
        for b in 0..SLOTS {
            s.slots.swap(a, b);
            powers.push(s.power(&s.slots));
        }
    }
    let (lo, hi) = powers.iter().fold((f32::MAX, 0.0_f32), |(l, h), &p| (l.min(p), h.max(p)));
    assert!(hi > lo * 1.12, "並べ方で強さが変わらない: {lo} vs {hi}");
}

#[test]
fn the_shown_strength_tells_who_wins() {
    let mut right = 0;
    let mut all = 0;
    for seed in [3, 11, 29, 77] {
        let (mut s, _) = live(seed, 1, Style::Arranger);
        s.harvest = None;
        for night in 1..=25 {
            s.night = night;
            arrange(&mut s);
            let ratio = s.my_power() as f32 / s.foe_power() as f32;
            if !(0.85..1.18).contains(&ratio) {
                all += 1;
                right += u32::from(fight(&mut s) == (ratio > 1.0));
            }
        }
    }
    assert!(right * 100 >= all * 90, "強さの数字と勝敗が合わない: {right}/{all}");
}

#[test]
fn calling_never_leaves_a_flock_of_only_common_beasts() {
    let mut s = State::new(9);
    s.greet(1);
    for _ in 0..40 {
        s.free_calls = 5;
        assert!(s.call());
        let Phase::Calling { got, .. } = &s.phase else { panic!() };
        assert!(got.iter().any(|c| BEASTS[c.beast].rarity >= 2));
        s.phase = Phase::Home;
    }
    assert!(s.collection() == COUNT, "200体呼んでも揃わない");
    assert!(Hue::ALL.iter().all(|h| h.weakness().beats(*h)));
}
