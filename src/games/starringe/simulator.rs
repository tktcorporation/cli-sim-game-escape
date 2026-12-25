//! 星環の自動プレイ。狙い方と砲の混ぜ方で、結果が変わることを守る。

use super::logic::{Buy, Gun, State};
use super::planet::{Dot, Kind, Planet, Seed};
use crate::games::kit::Touch;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    Core,
    Veins,
    /// 表に近い宝石だけ取って、芯へ向かう。
    Skim,
    Wander,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mix {
    Fit,
    Beams,
    Bombs,
    Half,
}

fn vein(s: &State) -> Option<(f32, f32)> {
    let p = &s.planet;
    (0..p.dots.len()).filter(|&i| p.dots[i] == Dot::Ore).map(|i| p.at(i)).max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
}

fn wants(s: &State, mix: Mix) -> Gun {
    let (beam, bomb) = s.planet.of.kind.weakness();
    match mix {
        Mix::Beams => Gun::Beam,
        Mix::Bombs => Gun::Bomb,
        Mix::Half => if s.count(Gun::Beam) > s.count(Gun::Bomb) { Gun::Bomb } else { Gun::Beam },
        Mix::Fit => if bomb > beam || (bomb == beam && s.count(Gun::Beam) > s.count(Gun::Bomb)) { Gun::Bomb } else { Gun::Beam },
    }
}

fn shop(s: &mut State, mix: Mix) {
    for _ in 0..12 {
        let gun = wants(s, mix);
        let gun = if gun == Gun::Beam { Buy::Beam } else { Buy::Bomb };
        let (g, p) = (if s.full() { None } else { s.cost(gun) }, s.cost(Buy::Power));
        let what = match (g, p) {
            (Some(g), Some(p)) if g <= p * 1.6 => gun,
            _ => Buy::Power,
        };
        if !s.buy(what) {
            break;
        }
    }
    if s.full() && mix != Mix::Half {
        let gun = if wants(s, mix) == Gun::Beam { Buy::Beam } else { Buy::Bomb };
        while s.planet.of.kind != Kind::Rock && s.buy(gun) {}
    }
}

fn play(seed: u32, minutes: u32, aim: Aim, mix: Mix, size: impl Fn(&State) -> usize) -> State {
    let mut s = State::new(seed);
    for t in 0..minutes * 60 {
        s.picked = size(&s);
        shop(&mut s, mix);
        steer(&mut s, aim, t);
        (0..60).for_each(|_| s.step(Touch::default()));
    }
    s
}

fn steer(s: &mut State, aim: Aim, t: u32) {
    match aim {
        Aim::Core => s.aim = None,
        Aim::Veins => s.aim = s.aim.or_else(|| vein(s)),
        Aim::Skim => s.aim = s.aim.or_else(|| vein(s).filter(|v| v.0.hypot(v.1) > s.planet.radius as f32 * 0.6)),
        Aim::Wander if t.is_multiple_of(4) => {
            let a = t as f32 * 2.4;
            s.aim = Some((a.cos() * 9.0, a.sin() * 9.0));
        }
        Aim::Wander => {}
    }
}

/// 5分以内に割れる中で、一番大きい星。
fn brisk(s: &State) -> usize {
    (0..3).rev().find(|&k| s.eta(&s.next[k]) < 300.0).unwrap_or(0)
}

fn total(s: &State) -> f64 {
    // 払った分も含めた稼ぎの代わりに、同じ買い方どうしで所持金と強さを比べる。
    (0..s.power).map(|l| 70.0 * 1.75f64.powi(l as i32)).sum::<f64>() + (1..s.guns.len()).map(|n| 30.0 * 3.0f64.powi(n as i32 - 1)).sum::<f64>() + s.coins
}

#[test]
#[ignore = "調整のための書き出し"]
fn report() {
    for (name, aim, mix) in [("芯だけ", Aim::Core, Mix::Fit), ("宝石", Aim::Veins, Mix::Fit), ("浅い宝石", Aim::Skim, Mix::Fit), ("でたらめ", Aim::Wander, Mix::Fit), ("芯+光線だけ", Aim::Core, Mix::Beams), ("芯+爆弾だけ", Aim::Core, Mix::Bombs), ("芯+半々", Aim::Core, Mix::Half)] {
        for m in [10, 60] {
            let mut v: Vec<(f64, u64, u64, u32)> = (0..3).map(|k| { let s = play(11 + k, m, aim, mix, brisk); (total(&s), s.stars.len(), s.stars.glory(), s.power) }).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            eprintln!("{name:>8} {m:>3}分 稼ぎ{:>14.0} 星{:>3} 重み{:>3} 威力{:>2}", v[1].0, v[1].1, v[1].2, v[1].3);
        }
    }
    for (name, size) in [("小だけ", 0usize), ("中だけ", 1), ("大だけ", 2)] {
        let s = play(11, 30, Aim::Core, Mix::Fit, |_| size);
        eprintln!("{name} 30分 稼ぎ{:.0} 星{} 重み{} 威力{} eta{:?}", total(&s), s.stars.len(), s.stars.glory(), s.power, s.next.iter().map(|p| s.eta(p) as u32).collect::<Vec<_>>());
    }
}

/// 同じ砲・同じ星で、狙い方だけを変えた時の1秒あたりの稼ぎ。
fn yield_of(seed: u32, size: usize, kind: Kind, guns: &[Gun], aim: Aim) -> (f64, f64) {
    let mut s = State::new(seed);
    s.guns = guns.to_vec();
    s.planet = Planet::new(Seed { kind, size, tier: 0, seed });
    s.power = [0, 9, 20][size];
    let mut secs = 0.0;
    while s.stars.is_empty() && secs < 4_000.0 {
        steer(&mut s, aim, secs as u32);
        (0..60).for_each(|_| s.step(Touch::default()));
        secs += 1.0;
    }
    (secs, s.coins / secs)
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
fn where_you_aim_changes_what_you_earn() {
    let earn = |aim| median((0..7).map(|k| yield_of(31 + k * 7, 0, Kind::Rock, &[Gun::Beam], aim).1).collect());
    let (core, gems) = (earn(Aim::Core), earn(Aim::Veins));
    eprintln!("芯だけ{core:.1}/秒 宝石{gems:.1}/秒");
    assert!(gems > core * 1.25, "宝石を狙っても{:.2}倍", gems / core);
}

#[test]
fn matching_the_guns_to_the_planet_beats_sticking_to_one_kind() {
    let earn = |mix| median((0..5).map(|k| total(&play(11 + k, 20, Aim::Core, mix, brisk))).collect());
    let (fit, beams, bombs) = (earn(Mix::Fit), earn(Mix::Beams), earn(Mix::Bombs));
    eprintln!("合わせる{fit:.2e} 光線だけ{beams:.2e} 爆弾だけ{bombs:.2e}");
    assert!(fit > beams * 1.2 && fit > bombs * 1.2);
}

/// 1日4回だけ開いて、買い足して離れる人の1週間。
#[test]
fn four_visits_a_day_keep_breaking_planets_that_keep_getting_harder() {
    for size in 0..3 {
        let mut s = play(11, 5, Aim::Skim, Mix::Fit, brisk);
        let mut days = vec![];
        for visit in 0..28 {
            shop(&mut s, Mix::Fit);
            s.picked = size;
            s.away(6.0 * 3_600.0);
            if visit % 4 == 3 {
                days.push((s.stars.len(), s.power, s.eta(&s.next[size])));
            }
        }
        eprintln!("大きさ{size}: {}", days.iter().map(|d| format!("★{}/威{}/{:.0}分", d.0, d.1, d.2 / 60.0)).collect::<Vec<_>>().join("  "));
        assert!(days.windows(2).all(|d| d[1].0 > d[0].0 && d[1].1 > d[0].1), "進まない日がある");
        assert!(days[6].2 > 120.0, "1週間後の星が、すぐ割れてしまう");
    }
}

/// 長い留守では、大きい星は金、小さい星は夜空の数で勝る。
#[test]
fn big_planets_pay_and_small_planets_fill_the_sky() {
    let night = |size: usize| {
        let mut s = play(11, 10, Aim::Skim, Mix::Fit, brisk);
        s.picked = size;
        let (coins, glory) = (s.coins, s.stars.glory());
        s.away(8.0 * 3_600.0);
        (s.coins - coins, s.stars.glory() - glory)
    };
    let (small, big) = (night(0), night(2));
    eprintln!("小{small:?} 大{big:?}");
    assert!(big.0 > small.0 * 1.1 && small.1 > big.1);
}

#[test]
#[ignore = "調整のための書き出し"]
fn months() {
    for size in 0..3 {
        let mut s = play(11, 5, Aim::Skim, Mix::Fit, brisk);
        for visit in 0..60 * 4 {
            shop(&mut s, Mix::Fit);
            s.picked = size;
            s.away(6.0 * 3_600.0);
            if [28, 56, 120, 239].contains(&visit) {
                eprintln!("大きさ{size} {:>3}日 ★{} 威{} 小{:.1} 中{:.1} 大{:.1}時間", visit / 4, s.stars.len(), s.power, s.eta(&s.next[0]) / 3600.0, s.eta(&s.next[1]) / 3600.0, s.eta(&s.next[2]) / 3600.0);
            }
        }
    }
}
