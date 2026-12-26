//! 西へ、コンビニ — 自動プレイ。棚を選ぶことが効くか、次の街までの間が空きすぎないかを測る。

use super::data::*;
use super::logic::State;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Bot {
    /// 棒を見て、売れる物へ入れ替える。
    Reader,
    /// 空いた棚を届いた順に埋めるだけで、入れ替えない。
    Filler,
    /// 前の街と同じ物を並べる。
    Copier,
}

fn tend(s: &mut State, bot: Bot) {
    let known: Vec<Good> = s.known(s.here).iter().map(|k| k.0).collect();
    let slots = s.shop().slots();
    match bot {
        Bot::Reader => {
            let heat = s.shop().heat;
            let mut order = known.clone();
            order.sort_by(|a, b| heat[*b as usize].total_cmp(&heat[*a as usize]));
            let keep: Vec<Good> = order.into_iter().take(slots).collect();
            // 1度に動かすのは1つ。
            let Some(&new) = keep.iter().find(|g| !s.shop().has(**g)) else { return };
            let slot = s.free_slot().or_else(|| (0..slots).find(|&i| s.shop().shelf[i].is_some_and(|g| !keep.contains(&g))));
            if let Some(slot) = slot {
                s.put(slot, new);
            }
        }
        Bot::Filler | Bot::Copier => {
            let Some(slot) = s.free_slot() else { return };
            let before: Vec<Good> = if bot == Bot::Copier && s.here > 0 { s.shops[s.here - 1].shelf.iter().flatten().copied().collect() } else { vec![] };
            let next = before.iter().chain(&known).copied().find(|g| known.contains(g) && !s.shop().has(*g));
            if let Some(g) = next {
                s.put(slot, g);
            }
        }
    }
}

struct Run {
    /// 街へ着いた時刻 (分)。
    reached: Vec<f64>,
    /// 何かが起きた時刻と名前。
    log: Vec<(f64, String)>,
    end: State,
}

/// `secs` 秒、見続けて遊ぶ。`pause` 秒ごとに1手。
fn play(bot: Bot, seed: u32, secs: u32, pause: u32) -> Run {
    let mut s = State::new(seed);
    let (mut reached, mut log, mut guest) = (vec![0.0], vec![], 0.0f32);
    for t in 0..secs * 2 {
        let min = t as f64 / 120.0;
        s.step(0.5);
        guest += s.shop().pace() * 0.5;
        while guest >= 1.0 {
            guest -= 1.0;
            let want = s.wish();
            if let Some(g) = s.serve(want).got {
                s.pay(s.here, g);
            }
        }
        if t % (pause * 2) != 0 {
            continue;
        }
        if s.advance() {
            reached.push(min);
            log.push((min, format!("{}へ", CITIES[s.here].name)));
        } else {
            let gifts = s.shop().gifts();
            // 次の街の値段の半分までは店を増やし、あとは貯める。
            let save = s.frontier().is_some_and(|n| s.branch_cost(s.here) > CITIES[n].entry * 0.35);
            if !save && s.branch() && s.shop().gifts() > gifts {
                log.push((min, format!("{:?} ({}で{}回目)", GIFTS[gifts].1, CITIES[s.here].name, s.shop().branches)));
            }
        }
        tend(&mut s, bot);
    }
    Run { reached, log, end: s }
}

#[test]
#[ignore = "人が進み方を読むための書き出し"]
fn report() {
    for bot in [Bot::Reader, Bot::Copier, Bot::Filler] {
        for seed in 1..=3 {
            let r = play(bot, seed, 5400, 4);
            eprintln!("■ {bot:?} 種{seed} 街に着く分 {:.1?} 90分後 毎秒{:.3e} 店{}", r.reached, r.end.rate(), r.end.all_stores());
        }
    }
    let r = play(Bot::Reader, 1, 5400, 4);
    let mut last = 0.0;
    for (t, what) in r.log {
        eprintln!("■ {t:6.1}分 (+{:4.1}) {what}", t - last);
        last = t;
    }
}

/// 棚を選ぶことが遊びの芯なので、選ぶ人は、埋めるだけの人よりはっきり早く西へ着く。
#[test]
fn reading_the_guests_reaches_the_west_sooner() {
    for seed in 1..=3 {
        let osaka = |bot| play(bot, seed, 7200, 4).reached.get(3).copied().unwrap_or(120.0);
        let (reader, copier, filler) = (osaka(Bot::Reader), osaka(Bot::Copier), osaka(Bot::Filler));
        assert!(reader * 1.25 < copier && reader * 1.25 < filler, "種{seed}: {reader} {copier} {filler}");
    }
}

/// 最初の10分は、新しいことが2分と空かずに起きる。
#[test]
fn something_new_keeps_arriving_in_the_first_minutes() {
    let r = play(Bot::Reader, 2, 600, 4);
    let times: Vec<f64> = std::iter::once(0.0).chain(r.log.iter().map(|l| l.0)).collect();
    let widest = times.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    assert!(widest < 2.0, "{widest} {:?}", r.log);
    assert!(r.reached.len() >= 2);
}
