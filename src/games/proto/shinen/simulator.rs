//! 深淵潜行の自動プレイ。引き返す深さと持ち物で、結果が変わることを守る。

use super::deep::{Gear, GAP};
use super::logic::{Buy, State, LEAST_TURN, SLOTS};

/// 痛みの見込みが `nerve` を超えない一番深い所。
fn edge(s: &State, kit: &[Gear], nerve: f32) -> f32 {
    let n = s.perils(kit, s.floor()).iter().take_while(|&&p| p < nerve).count();
    (n as f32 * GAP).max(LEAST_TURN)
}

/// 見込みの稼ぎが一番よい持ち物。
fn best_kit(s: &State, nerve: f32) -> Vec<Gear> {
    let have: Vec<Gear> = Gear::ALL.into_iter().filter(|&g| s.found[g as usize]).collect();
    let mut best = (0.0, s.plan.clone());
    for bits in 0u32..64 {
        let kit: Vec<Gear> = have.iter().copied().filter(|&g| bits >> g as u32 & 1 == 1).collect();
        if kit.len() != have.len().min(SLOTS) {
            continue;
        }
        let v = s.income(&kit, edge(s, &kit, nerve));
        if v > best.0 {
            best = (v, kit);
        }
    }
    best.1
}

#[derive(Clone, Copy, PartialEq)]
enum Kit {
    Best,
    Fixed([Gear; 3]),
}

fn visit(s: &mut State, kit: Kit, nerve: f32) {
    for _ in 0..200 {
        match kit {
            Kit::Best => s.plan = best_kit(s, nerve),
            Kit::Fixed(want) => s.plan = want.into_iter().filter(|&g| s.found[g as usize]).collect(),
        }
        // 1枚あたりの稼ぎの伸びが一番よい物を買う。
        let now = s.income(&s.plan, edge(s, &s.plan, nerve));
        let mut pick: Option<(f64, Buy)> = None;
        for b in [Buy::Slot(0), Buy::Slot(1), Buy::Slot(2), Buy::Body] {
            let Some(cost) = s.cost(b).filter(|&c| c <= s.coins) else { continue };
            let (level, body) = (s.level, s.body);
            match b {
                Buy::Body => s.body += 1,
                Buy::Slot(k) => s.level[s.plan[k] as usize] += 1,
            }
            let gain = (s.income(&s.plan, edge(s, &s.plan, nerve)) - now).max(now * 1e-4) / cost;
            (s.level, s.body) = (level, body);
            if pick.is_none_or(|p| gain > p.0) {
                pick = Some((gain, b));
            }
        }
        let Some((_, b)) = pick else { break };
        s.buy(b);
    }
    s.turn = edge(s, &s.plan, nerve);
}

fn play(seed: u32, visits: &[(u32, f64)], kit: Kit, nerve: f32) -> State {
    let mut s = State::new(seed);
    for &(n, gap) in visits {
        for _ in 0..n {
            s.away(gap);
            visit(&mut s, kit, nerve);
        }
    }
    s
}

/// 5つの種の真ん中。その後の4時間の、1秒あたりの稼ぎと最深。
fn middle(visits: &[(u32, f64)], kit: Kit, nerve: f32) -> (f64, f32) {
    let mut r: Vec<(f64, f32)> = (0..5)
        .map(|k| {
            let mut s = play(3 + k * 7, visits, kit, nerve);
            let coins = s.coins;
            s.away(4.0 * 3_600.0);
            ((s.coins - coins) / (4.0 * 3_600.0), s.deepest)
        })
        .collect();
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    r[2]
}

const TEN_MINUTES: &[(u32, f64)] = &[(30, 20.0)];
const A_WEEK: &[(u32, f64)] = &[(60, 60.0), (28, 6.0 * 3_600.0)];

/// 浅すぎても深すぎても損で、ほどよい賭けが一番稼げる。
#[test]
fn turning_back_too_early_or_too_late_both_cost() {
    let [timid, bold, reckless] = [0.5, 0.9, 1.5].map(|nerve| middle(TEN_MINUTES, Kit::Best, nerve).0);
    assert!(bold > timid * 1.8 && bold > reckless * 1.8, "慎重{timid:.0} / ほどよい{bold:.0} / 無謀{reckless:.0}");
}

/// 海に合わせて持ち替える人が、同じ物を持ち続ける人よりはっきり稼ぐ。
#[test]
fn changing_what_you_carry_beats_any_fixed_kit() {
    let swap = middle(A_WEEK, Kit::Best, 0.8).0;
    for kit in [[Gear::Spear, Gear::Net, Gear::Fin], [Gear::Suit, Gear::Lamp, Gear::Shell], [Gear::Suit, Gear::Fin, Gear::Net]] {
        let fixed = middle(A_WEEK, Kit::Fixed(kit), 0.8).0;
        assert!(swap > fixed * 3.0, "持ち替え{swap:.0} / {kit:?} {fixed:.0}");
    }
}

/// 1日4回のぞくだけでも、行ける所が深くなり続ける。
#[test]
fn four_visits_a_day_keep_reaching_deeper() {
    let deep = |days: u32| middle(&[(60, 60.0), (days * 4, 6.0 * 3_600.0)], Kit::Best, 0.8).1;
    let (first, third, tenth) = (deep(0), deep(3), deep(10));
    assert!(third > first * 1.5 && tenth > third * 1.1, "1時間{first:.0}m / 3日{third:.0}m / 10日{tenth:.0}m");
}

/// はじめの1分で、買い物か新しい装備が来る。
#[test]
fn the_first_minute_brings_something_new() {
    for seed in 1..=12 {
        let mut s = State::new(seed);
        s.turn = 40.0;
        s.away(59.0);
        assert!(s.found[Gear::Fin as usize] || s.coins >= 16.0, "種{seed}: 金{:.0} 最深{:.0}", s.coins, s.deepest);
    }
}

#[test]
#[ignore = "調整のための書き出し"]
fn report() {
    let hour = 3_600.0;
    for (name, kit, nerve) in [
        ("慎重", Kit::Best, 0.5), ("ほどほど", Kit::Best, 0.8), ("攻め", Kit::Best, 1.0), ("無謀", Kit::Best, 1.3),
        ("網と鰭で固定", Kit::Fixed([Gear::Spear, Gear::Net, Gear::Fin]), 0.8), ("守りで固定", Kit::Fixed([Gear::Suit, Gear::Lamp, Gear::Shell]), 0.8),
    ] {
        let mut line = String::new();
        for v in [vec![(30u32, 20.0)], vec![(60, 60.0)], vec![(60, 60.0), (28, 6.0 * hour)]] {
            let mut r: Vec<(f32, f64, u32, u32, u32)> = (0..5).map(|k| { let mut s = play(3 + k * 7, &v, kit, nerve); let (c, n, l) = (s.coins, s.dives, s.lost); s.away(4.0 * hour); (s.deepest, (s.coins - c) / 4.0 / hour, s.dives - n, s.lost - l, s.level.iter().sum()) }).collect();
            r.sort_by(|a, b| a.1.total_cmp(&b.1));
            let m = r[2];
            line += &format!("  | 最深{:.0}m 稼ぎ{:.1e}/秒 沈{}/{} 段{}", m.0, m.1, m.3, m.2, m.4);
        }
        eprintln!("{name:>8}{line}");
    }
    let mut s = State::new(3);
    let mut found = s.found;
    for t in 1..=720 {
        s.away(10.0);
        visit(&mut s, Kit::Best, 0.8);
        if s.found != found || [6, 30, 60, 120, 360, 720].contains(&t) {
            found = s.found;
            eprintln!("{:>5.1}分 最深{:.0}m 引返{:.0}m {:?} 段{:?} 体{} 金{:.0}", t as f64 / 6.0, s.deepest, s.turn, s.plan, s.level, s.body, s.coins);
        }
    }
    let mut s = play(3, &[(60, 60.0)], Kit::Best, 0.8);
    for d in 1..=28 {
        s.away(6.0 * hour);
        visit(&mut s, Kit::Best, 0.8);
        if d % 4 == 0 {
            eprintln!("{}日 最深{:.0}m {:?} 段{:?} 体{}", d / 4, s.deepest, s.plan, s.level, s.body);
        }
    }
}
