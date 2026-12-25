//! 自販機 — 自動プレイ。毎日同じ棚を続ける人と、天気や客を見て変える人を比べる。



use super::clerk::{arrange, best_shelves, invest, tend};
use super::goods::{Sky, GOODS, PLACES, SHELF, TOWN};
use super::logic::{Machine, State, SLOTS, TRIPS};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    /// 並の日に一番売れる並びを場所ごとに決め、ずっと補充だけする。
    Fixed,
    /// どの場所も路地と同じ並びにする。
    Same,
    /// 遊びの数字を知らない人。売れ残りと買えなかった客、暑いか寒いかだけを見る。
    Watch,
    /// 天気・縁日・昨日の客から一番売れる並びを読む。
    Read,
}

/// 天気も曜日も均した、その場所の定番の並び。
fn usual(s: &State, place: usize) -> [usize; SLOTS] {
    let mut fresh = State::new(s.seed);
    fresh.machines[place] = Some(Machine::default());
    let calm = (1..60).find(|&d| fresh.sky(d) == Sky::Mild && !State::weekend(d) && fresh.festival(d).is_none()).unwrap();
    best_shelves(&fresh, place, calm, &s.known).0
}

fn round_robin(s: &State) -> Vec<usize> {
    let mut own: Vec<usize> = (0..PLACES).filter(|&p| s.machines[p].is_some()).collect();
    // 人が来るのに缶が少ない台から回る。
    own.sort_by(|&a, &b| {
        let need = |p: usize| s.crowd(p, s.day) * (1.5 - s.machines[p].as_ref().unwrap().cans() as f32 / 72.0);
        need(b).total_cmp(&need(a))
    });
    own.truncate(TRIPS as usize);
    own
}

fn watch(s: &mut State) {
    let sky = s.forecast(0);
    let (hot, cold) = (sky == Sky::Hot, matches!(sky, Sky::Cold | Sky::Snow));
    for place in round_robin(s) {
        let m = s.machines[place].clone().unwrap();
        let fits = |i: usize| s.known[i] && m.stale[i] < 3 && !(hot && SHELF[i].hot) && !(cold && !SHELF[i].hot);
        let mut sold = [0.0f32; GOODS];
        for v in &m.visits {
            // 買えた物は売れ行きとして、買えなかった物はそれより強い手がかりとして数える。
            if let Some(i) = v.got {
                sold[i] += 1.0;
            } else {
                sold[v.want] += 2.0;
            }
        }
        for (_, i) in &m.wishes {
            sold[*i] += 2.0;
        }
        let mut wanted = [0; SLOTS];
        for w in &mut wanted {
            let best = (0..GOODS).filter(|&i| fits(i)).max_by(|&a, &b| sold[a].total_cmp(&sold[b])).unwrap_or(0);
            *w = best;
            sold[best] = (sold[best] - 12.0).min(sold[best] * 0.5) - 0.1;
        }
        arrange(s, place, wanted);
    }
}

/// 金の使い道。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spend {
    PlacesFirst,
    GoodsFirst,
    Mixed,
}

fn spend(s: &mut State, how: Spend) {
    const KEEP: u32 = 1_500;
    if how == Spend::Mixed {
        invest(s);
        return;
    }
    loop {
        let place = (0..PLACES).find(|&p| s.machines[p].is_none());
        let item = (0..GOODS).find(|&g| !s.known[g]);
        let pick_place = place.is_some() && (how == Spend::PlacesFirst || item.is_none());
        let done = match (place, item) {
            (Some(p), _) if pick_place => s.money > TOWN[p].price + KEEP && s.buy_place(p),
            (_, Some(g)) => s.money > SHELF[g].unlock + KEEP && s.learn(g),
            _ => false,
        };
        if !done {
            return;
        }
    }
}

struct Run {
    s: State,
    income: Vec<u32>,
    swaps: u32,
    done: Option<u32>,
}

fn play(seed: u32, days: u32, style: Style) -> Run {
    play_with(seed, days, style, Spend::Mixed)
}

fn play_with(seed: u32, days: u32, style: Style, how: Spend) -> Run {
    let mut r = Run { s: State::new(seed), income: vec![], swaps: 0, done: None };
    for day in 0..days {
        spend(&mut r.s, how);
        let before = r.s.machines.clone();
        match style {
            Style::Read => tend(&mut r.s),
            Style::Watch => watch(&mut r.s),
            Style::Fixed | Style::Same => {
                for p in round_robin(&r.s) {
                    let w = usual(&r.s, if style == Style::Same { 0 } else { p });
                    arrange(&mut r.s, p, w);
                }
            }
        }
        for (a, b) in before.iter().zip(&r.s.machines) {
            if let (Some(a), Some(b)) = (a, b) {
                r.swaps += a.slots.iter().zip(&b.slots).filter(|(x, y)| x.item.is_some() && x.item != y.item).count() as u32;
            }
        }
        r.s.run_day();
        r.income.push(r.s.tally(None, f32::MAX).earned);
        if r.s.complete() && r.done.is_none() {
            r.done = Some(day + 1);
        }
    }
    r
}

fn mean(xs: impl Iterator<Item = f32>) -> f32 {
    let v: Vec<f32> = xs.collect();
    v.iter().sum::<f32>() / v.len() as f32
}

/// 台も品も全部そろった町で、並べ方の違いだけを比べる。
fn full_town(seed: u32, style: Style, days: u32) -> f32 {
    let mut s = State::new(seed);
    s.money = 3_000_000;
    for p in 1..PLACES {
        s.buy_place(p);
    }
    for g in 0..GOODS {
        s.learn(g);
    }
    let start = s.money;
    for _ in 0..days {
        match style {
            Style::Read => tend(&mut s),
            Style::Watch => watch(&mut s),
            Style::Fixed | Style::Same => {
                for p in round_robin(&s) {
                    let w = usual(&s, if style == Style::Same { 0 } else { p });
                    arrange(&mut s, p, w);
                }
            }
        }
        s.run_day();
    }
    (s.money as f32 - start as f32) / days as f32
}

#[test]
fn changing_the_shelves_with_the_day_beats_repeating_them() {
    let gain = |style| mean((1..=8).map(|seed| full_town(seed, style, 40)));
    let (same, fixed, watch, read) = (gain(Style::Same), gain(Style::Fixed), gain(Style::Watch), gain(Style::Read));
    assert!(fixed > same * 1.3, "場所ごとに並べ分ける意味がある: {fixed} / {same}");
    assert!(watch > fixed * 1.2, "客と天気を見るだけで定番を上回る: {watch} / {fixed}");
    assert!(read > fixed * 1.5, "読み切れば大きく上回る: {read} / {fixed}");
}

#[test]
fn a_watchful_player_grows_the_town_in_about_a_month_and_never_stalls() {
    for seed in 1..=12 {
        let r = play(seed, 60, Style::Watch);
        let done = r.done.unwrap_or(99);
        assert!((25..=50).contains(&done), "種{seed}: {done}日で全部そろう");
        assert!(r.income.iter().all(|&i| i > 0), "種{seed}: 1本も売れない日がある {:?}", r.income);
        assert!(play(seed, 11, Style::Watch).s.owned() >= 2, "種{seed}: 2台目が遅い");
    }
}

#[test]
fn money_has_to_be_shared_between_places_and_goods() {
    let days = |how| mean((1..=8).map(|seed| play_with(seed, 80, Style::Watch, how).done.unwrap_or(80) as f32));
    let (places, goods, mixed) = (days(Spend::PlacesFirst), days(Spend::GoodsFirst), days(Spend::Mixed));
    eprintln!("全部そろうまで 台だけ先に{places:.0}日 / 品だけ先に{goods:.0}日 / 両方{mixed:.0}日");
    assert!(places.min(goods) > mixed * 1.15, "どちらかに寄せると遅れる: {places} {goods} {mixed}");
}

#[test]
#[ignore = "人が読むための進み方の一覧"]
fn report() {
    for style in [Style::Same, Style::Fixed, Style::Watch, Style::Read] {
        let runs: Vec<Run> = (1..=8).map(|seed| play(seed, 60, style)).collect();
        let at = |d: usize| mean(runs.iter().map(|r| r.income[d - 3..d].iter().sum::<u32>() as f32 / 3.0));
        let own = |d: u32| mean((1..=4).map(|seed| play(seed, d, style).s.owned() as f32));
        let done: Vec<_> = runs.iter().map(|r| r.done).collect();
        eprintln!(
            "{style:?}: 売上 3日{:.0} 7日{:.0} 14日{:.0} 30日{:.0} / 台 7日{:.1} 14日{:.1} 30日{:.1} / 入替 {:.1}/日 / 全部そろう {done:?} / そろった町の儲け {:.0}/日",
            at(3), at(7), at(14), at(30), own(7), own(14), own(30),
            mean(runs.iter().map(|r| r.swaps as f32 / 60.0)),
            mean((1..=8).map(|seed| full_town(seed, style, 40))),
        );
    }
    let s = State::new(3);
    let all = [true; GOODS];
    for (p, place) in TOWN.iter().enumerate() {
        for sky in [Sky::Hot, Sky::Mild, Sky::Cold] {
            let d = (1..90).find(|&d| s.sky(d) == sky && !State::weekend(d)).unwrap();
            let names: Vec<_> = best_shelves(&s, p, d, &all).0.map(|i| SHELF[i].name).to_vec();
            eprintln!("{} {sky:?}: {}", place.name, names.join(" "));
        }
    }
    let skies: String = (0..40).map(|d| match s.sky(d) { Sky::Hot => '暑', Sky::Mild => '並', Sky::Rain => '雨', Sky::Cold => '寒', Sky::Snow => '雪' }).collect();
    eprintln!("{skies}");
}
