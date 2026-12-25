//! 自販機 — 自動プレイ。放っておく人・たまに手を入れる人・張りつく人を比べる。

use super::clerk::{arrange, best_shelves, invest, tend, VISITS};
use super::goods::{Sky, GOODS, PLACES, SHELF, SITES};
use super::logic::{Buy, Machine, State, MAX_TRUCKS, SLOTS};

const HOUR: f64 = 3_600.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    /// 最初に並べたきり、触らない。
    Leave,
    /// 1日4回覗いて、色あせた缶と待つ客、暑いか寒いかだけを見て並べ替える。
    Visit,
    /// 起きている16時間、10分ごとに同じように並べ替える。
    Glued,
    /// 1日4回、予報から一番売れる並びを読み切る。
    Read,
}

/// 天気を均した、その場所の定番の並び。
fn usual(s: &State, site: usize) -> [usize; SLOTS] {
    let mut calm = State::settle(s.seed, s.town);
    calm.known = s.known;
    calm.machines[site] = Some(Machine::default());
    best_shelves(&calm, site, 1)
}

/// 遊びの数字を知らない人の並べ替え。
fn glance(s: &mut State) {
    let coming = [s.air().0, s.forecast(1).0];
    let hot = coming.contains(&Sky::Hot);
    let cold = coming.iter().any(|k| matches!(k, Sky::Cold | Sky::Snow));
    for site in 0..PLACES {
        let Some(m) = s.machines[site].clone() else { continue };
        if m.empty() {
            let first = usual(s, site);
            arrange(s, site, first);
            continue;
        }
        let shown = |i: usize| m.slots.iter().any(|x| x.item == Some(i));
        let unfit = |i: usize| m.stale[i] > 2.5 || (hot && !cold && SHELF[i].hot) || (cold && !hot && !SHELF[i].hot);
        // 合わなくなった棚へ、待つ客の欲しい缶、次に1本の儲けが大きい缶の順に入れる。
        let mut fresh: Vec<usize> = (0..GOODS).filter(|&i| s.known[i] && !shown(i) && !unfit(i)).collect();
        let pull = |i: usize| SHELF[i].gain as f32 + if m.wishes.iter().any(|w| w.1 == i) { 1e6 } else { 0.0 };
        fresh.sort_by(|&a, &b| pull(b).total_cmp(&pull(a)));
        let mut slots: Vec<usize> = (0..SLOTS).filter(|&k| m.slots[k].item.is_some_and(unfit)).collect();
        if slots.is_empty() && fresh.first().is_some_and(|&i| pull(i) >= 1e6) {
            // 待つ客のために空けるのは、一番色あせた棚。
            let worn = |k: &usize| m.slots[*k].item.map_or(0.0, |i| m.stale[i]);
            slots.extend((0..SLOTS).max_by(|a, b| worn(a).total_cmp(&worn(b))));
        }
        for (slot, item) in slots.into_iter().zip(fresh) {
            s.put(site, slot, item);
        }
    }
}

fn day(s: &mut State, style: Style, grow: bool) {
    let look = |s: &mut State, hours: f64| {
        if grow {
            invest(s);
        }
        match style {
            Style::Leave => {}
            Style::Read => tend(s, 2),
            _ => glance(s),
        }
        s.away(hours * HOUR);
    };
    if style == Style::Glued {
        (0..96).for_each(|_| look(s, 1.0 / 6.0));
        look(s, 8.0);
    } else {
        VISITS.iter().for_each(|&h| look(s, h));
    }
}

/// 台も缶も軽トラも全部そろった町で、手の入れ方の違いだけを比べる。
fn full_town(seed: u32, style: Style, days: u32) -> f64 {
    let mut s = State::new(seed);
    s.money = 1_000_000_000;
    while let Some(b) = s.next_buys().into_iter().flatten().next() {
        s.buy(b);
    }
    for p in s.place().sites {
        let first = usual(&s, p);
        arrange(&mut s, p, first);
        s.machines[p].as_mut().unwrap().love = 5_000.0;
    }
    let start = s.money;
    (0..days).for_each(|_| day(&mut s, style, false));
    (s.money - start) as f64 / days as f64
}

fn mean(xs: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = xs.collect();
    v.iter().sum::<f64>() / v.len() as f64
}

fn income(style: Style) -> f64 {
    mean((1..=6).map(|seed| full_town(seed, style, 5)))
}

#[test]
fn a_few_looks_a_day_pay_off_and_watching_all_day_adds_little() {
    let [leave, visit, glued, read] = [Style::Leave, Style::Visit, Style::Glued, Style::Read].map(income);
    eprintln!("1日の儲け 放置{leave:.0} / たまに{:.2}倍 / 張りつき{:.2}倍 / 読み切り{:.2}倍", visit / leave, glued / leave, read / leave);
    assert!(visit > leave * 1.25, "たまの手入れに意味がある");
    assert!(glued < visit * 1.25, "張りつかなくても損をしない");
    assert!(read > visit, "予報を読むほど良くなる");
}

/// 全部そろうまでの日数 (実時間)。
fn days_to_finish(seed: u32, town: u32, style: Style) -> u32 {
    let mut s = State::settle(seed, town);
    let home = s.place().sites[0];
    let first = usual(&s, home);
    arrange(&mut s, home, first);
    (1..=60)
        .find(|_| {
            day(&mut s, style, true);
            s.complete()
        })
        .unwrap_or(99)
}

#[test]
fn every_town_finishes_in_days_not_hours_or_months() {
    for town in 0..4 {
        for seed in 1..=3 {
            let d = days_to_finish(seed, town, Style::Visit);
            assert!((4..=16).contains(&d), "町{town} 種{seed}: {d}日");
        }
    }
}

#[test]
fn the_first_visit_moves_on_every_few_minutes() {
    for seed in 1..=5 {
        let mut s = State::new(seed);
        let first = usual(&s, 0);
        arrange(&mut s, 0, first);
        let mut bought = vec![];
        for minute in 1..=60 {
            s.away(60.0);
            if invest(&mut s) {
                bought.push(minute);
            }
        }
        assert!(bought[0] <= 4 && bought.len() >= 3, "種{seed}: 買えた分 {bought:?}");
    }
}

#[test]
fn a_second_truck_and_a_deeper_shelf_are_worth_having() {
    let earn = |trucks: usize| {
        mean((1..=4).map(|seed| {
            let mut s = State::new(seed);
            s.money = 1_000_000_000;
            s.place().sites.iter().skip(1).for_each(|&p| assert!(s.buy(Buy::Site(p))));
            (1..trucks).for_each(|_| assert!(s.buy(Buy::Truck)));
            for p in s.place().sites {
                let first = usual(&s, p);
                arrange(&mut s, p, first);
            }
            let start = s.money;
            s.away(24.0 * HOUR);
            (s.money - start) as f64
        }))
    };
    let [one, two, three] = [1, 2, MAX_TRUCKS].map(earn);
    eprintln!("軽トラ 1台{one:.0} / 2台{:.2}倍 / 3台{:.2}倍", two / one, three / one);
    assert!(two > one * 1.15 && three > two * 1.03);
}

#[test]
#[ignore = "人が読むための進み方の一覧"]
fn report() {
    for town in 0..4 {
        for style in [Style::Leave, Style::Visit, Style::Glued, Style::Read] {
            let d: Vec<u32> = (1..=4).map(|seed| days_to_finish(seed, town, style)).collect();
            eprintln!("町{town} {style:?}: 全部そろうまで {d:?}日");
        }
    }
    let mut s = State::new(3);
    let first = usual(&s, 0);
    arrange(&mut s, 0, first);
    let mut at = 0.0;
    let mut log = String::new();
    for step in 0..2_000 {
        let gap = if at < 0.5 { 1.0 / 60.0 } else { 0.5 };
        glance(&mut s);
        for b in s.next_buys().into_iter().flatten() {
            if s.affords(b) && s.buy(b) {
                log += &format!("{at:.1}h {b:?} / ");
            }
        }
        s.away(gap * HOUR);
        at += gap;
        if s.complete() || step == 1_999 {
            break;
        }
    }
    eprintln!("30分おき: {log}");
    for (town, p) in (0..4).flat_map(|t| State::settle(3, t).place().sites.map(|p| (t, p))) {
        for sky in [Sky::Hot, Sky::Mild, Sky::Rain, Sky::Cold] {
            let mut calm = State::settle(3, town);
            calm.place().goods.iter().for_each(|&g| calm.known[g] = true);
            calm.machines[p] = Some(Machine::default());
            let Some(i) = (1..200).find(|&i| calm.sky(i) == sky) else { continue };
            while calm.now() < i {
                calm.time += 100.0;
            }
            let names: Vec<_> = best_shelves(&calm, p, 1).map(|i| SHELF[i].name).to_vec();
            eprintln!("町{town} {} {sky:?} 人出{:.0}: {}", SITES[p].name, calm.crowd(p, i, &Default::default()), names.join(" "));
        }
    }
    let skies: String = (0..60).map(|d| match s.sky(d) { Sky::Hot => '暑', Sky::Mild => '並', Sky::Rain => '雨', Sky::Cold => '寒', Sky::Snow => '雪' }).collect();
    eprintln!("{skies}");
}
