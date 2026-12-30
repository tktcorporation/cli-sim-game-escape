//! 常夜灯 シミュレーションランナー。
//!
//! 長時間の自動プレイでパニックが起きないこと、状態の不変条件 (灯の範囲・
//! 座標の範囲など) が壊れないこと、および平均到達波数のような統計的な
//! バランスが意図した範囲に収まっていることを検証する。
//!
//! バランス調整の下調べには `cargo test everlight::simulator -- --nocapture`
//! でレポートを見ながら数値を調整するとよい。

#![cfg(test)]

use super::logic;
use super::state::{
    lane_center_x, BoonKind, EnemyKind, EverlightState, Phase, WeaponKind, AIM_HALF_WIDTH, COLUMNS, EMBER_REST_Y, LANTERN_Y,
    MAX_LEVEL, WORLD_W,
};

/// 拠点では買える強化を買い切り、解放済みの最大ランクを選んでから出陣し、
/// 夜番中は強化を武器優先 (`preferred_boon`) で受け取り、5tickごとに
/// `reposition_lantern` で灯を動かす自動プレイ方策。ランクを常に最大まで上げてから出るのは、
/// 長時間シミュレーションでランクスケーリングが破綻を起こさないか
/// (パニックしないか) を実際に踏ませて検証するため。
fn auto_play_tick(state: &mut EverlightState, tick_index: u64) {
    match state.phase {
        Phase::Camp => {
            // 使える手札を増やすのを先に、残りを恒久強化へ回す。
            while WeaponKind::all().iter().any(|&k| logic::purchase_weapon_unlock(state, k))
                || logic::purchase_extra_slot(state)
                || logic::purchase_extra_weapon_slot(state)
                || logic::purchase_light(state)
                || logic::purchase_power(state)
            {}
            logic::select_rank(state, state.camp.max_unlocked_rank);
            logic::start_vigil(state);
        }
        Phase::Vigil => {
            if state.pending_boons.is_some() {
                let pick = preferred_boon(state);
                logic::choose_boon(state, pick);
            } else if tick_index.is_multiple_of(5) {
                reposition_lantern(state);
            }
        }
    }
    logic::tick(state);
}

/// 人が指でやっていることを単純化した立ち回り。
///
///   1. 防衛線に迫っている敵が光の柱の外にいれば、そこへ向かう
///   2. 手前に宝箱が落ちてきていれば受け止める
///   3. 燻っている残り火を拾いに行く
///   4. どれも無ければ、敵が最も多く柱に入る位置へ寄せる
fn reposition_lantern(state: &mut EverlightState) {
    const DANGER_Y: f64 = LANTERN_Y - 45.0;
    let x = state.lantern.x;
    let danger = state
        .enemies
        .iter()
        .filter(|e| e.y > DANGER_Y && e.y < LANTERN_Y && (e.x - x).abs() > AIM_HALF_WIDTH * 0.8)
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .map(|e| e.x);
    let nearest = |xs: Vec<f64>| xs.into_iter().min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()));
    let chest = nearest(state.chests.iter().filter(|c| c.y > DANGER_Y).map(|c| c.x).collect());
    let ember = nearest(state.ember_drops.iter().filter(|d| !d.caught && d.y >= EMBER_REST_Y).map(|d| d.x).collect());
    let densest = || {
        (0..COLUMNS)
            .map(lane_center_x)
            .max_by_key(|&c| state.enemies.iter().filter(|e| (e.x - c).abs() <= AIM_HALF_WIDTH).count())
    };
    if let Some(target) = danger.or(chest).or(ember).or_else(densest) {
        logic::steer_lantern_to(state, target);
    }
}

#[test]
fn long_run_never_panics_and_keeps_invariants() {
    let mut state = EverlightState::new();

    for i in 0..20_000u64 {
        auto_play_tick(&mut state, i);

        assert!(state.lantern.light >= 0, "灯が負になってはいけない");
        assert!(state.lantern.light <= state.lantern.light_max, "灯が最大値を超えてはいけない");
        assert!(
            (0.0..=WORLD_W).contains(&state.lantern.x),
            "灯のx座標が戦場の外に出た: {}",
            state.lantern.x
        );
        assert!(state.enemies.len() <= 200, "敵の数が上限を超えて増え続けている: {}", state.enemies.len());
        assert!(state.projectiles.len() <= 300, "弾の数が上限を超えて増え続けている: {}", state.projectiles.len());
        assert!(
            state.enemy_bullets.len() <= 300,
            "詠唱者の弾の数が上限を超えて増え続けている: {}",
            state.enemy_bullets.len()
        );
        assert!(state.camp.max_unlocked_rank >= 1, "解放済みランクは1未満にならないはず");
        assert!(
            state.camp.selected_rank <= state.camp.max_unlocked_rank,
            "選択中ランクが解放済み範囲を超えている: selected={} max={}",
            state.camp.selected_rank,
            state.camp.max_unlocked_rank
        );
        for w in &state.loadout.weapons {
            assert!(w.level >= 1 && w.level <= MAX_LEVEL, "武器レベルが範囲外: {}", w.level);
        }
    }

    assert!(state.best_wave >= 1 || state.ember > 0, "20000tick回しても何も進行していない");
}

/// 1回の夜番 (拠点で出陣してから灯が消えるまで) をシミュレートし、
/// 到達した波数と生存tick数を返す。無限ループ防止に `MAX_TICKS` で
/// 打ち切り、その場合も打ち切り時点の記録を返す。
fn simulate_one_vigil(seed: u32) -> (u32, u64) {
    const MAX_TICKS: u64 = 20_000;
    let mut state = EverlightState::new();
    state.rng_state = seed;
    // 直前の永続進行 (ember/camp) は毎回リセットしたシングルランで測る —
    // 恒久強化を積み上げた終盤ではなく「初回プレイの体感」を計測したいため。

    let mut i = 0u64;
    while state.phase != Phase::Vigil && i < 10 {
        auto_play_tick(&mut state, i);
        i += 1;
    }

    for t in 0..MAX_TICKS {
        auto_play_tick(&mut state, t);
        if state.phase == Phase::Camp {
            return (state.best_wave, state.best_survival_ticks);
        }
    }
    (state.wave, state.elapsed_ticks)
}

#[test]
fn average_survival_reaches_at_least_wave_three() {
    const RUNS: u32 = 40;
    let mut total_wave = 0u64;
    for seed in 1..=RUNS {
        let (wave, _) = simulate_one_vigil(seed);
        total_wave += wave as u64;
    }
    let avg = total_wave as f64 / RUNS as f64;
    assert!(
        avg >= 3.0,
        "初回プレイの平均到達波数が低すぎる (詰みに近い): avg_wave={avg:.2} (runs={RUNS})"
    );
}

/// `cargo test everlight::simulator::survival_balance_report -- --nocapture`
/// で確認できる、初回プレイの生存バランスの人間向けレポート。
#[test]
fn survival_balance_report() {
    const RUNS: u32 = 60;
    let mut waves = Vec::with_capacity(RUNS as usize);
    let mut survival_secs = Vec::with_capacity(RUNS as usize);
    for seed in 1..=RUNS {
        let (wave, ticks) = simulate_one_vigil(seed);
        waves.push(wave);
        survival_secs.push(ticks as f64 / 10.0);
    }
    waves.sort_unstable();
    survival_secs.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let median_wave = waves[waves.len() / 2];
    let p10_wave = waves[waves.len() / 10];
    let median_secs = survival_secs[survival_secs.len() / 2];

    eprintln!(
        "[everlight/survival] runs={RUNS} median_wave={median_wave} p10_wave={p10_wave} median_survival={median_secs:.1}s"
    );
}

/// レベルアップ選択肢が実際に武器/効果の獲得へつながっているかの回帰
/// テスト。ここが壊れると「宝箱を取っても何も強くならない」体感になる。
#[test]
fn boons_are_actually_acquired_over_a_long_vigil() {
    let mut state = EverlightState::new();
    logic::start_vigil(&mut state);
    for t in 0..6_000u64 {
        if state.phase != Phase::Vigil {
            break;
        }
        if state.pending_boons.is_some() {
            let pick = preferred_boon(&state);
            logic::choose_boon(&mut state, pick);
        } else if t.is_multiple_of(5) {
            reposition_lantern(&mut state);
        }
        logic::tick(&mut state);
    }
    let total_levels: u32 = state.loadout.weapons.iter().map(|w| w.level).sum::<u32>()
        + state.loadout.passives.iter().map(|p| p.level).sum::<u32>();
    assert!(
        state.loadout.weapons.len() + state.loadout.passives.len() > 1 || total_levels > 1,
        "宝箱を取り続けても装備が全く増減しなかった"
    );
}

/// 拠点の恒久強化が複数回の夜番を経て実際に積み上がることを確認する
/// (「投資が無意味」になっていないかの回帰)。
#[test]
fn camp_upgrades_accumulate_across_multiple_vigils() {
    let mut state = EverlightState::new();
    for i in 0..30_000u64 {
        auto_play_tick(&mut state, i);
    }
    let total_camp_levels = state.camp.light_level + state.camp.power_level + state.camp.extra_slot_level;
    assert!(total_camp_levels > 0, "30000tick経っても拠点強化が一度も購入されていない");
}

/// ランク1のマイルストーン (第15波) を、拠点強化を積みながら複数回の
/// 夜番に挑んで実際に突破できるかを検証する。「終わりを作った」つもりが
/// 事実上到達不可能では意味が無いため、寛容な回数の夜番を与えた上で
/// 次のランクまで解放できることを確認する。
#[test]
fn dawn_is_reachable_within_a_generous_number_of_vigils() {
    let mut state = EverlightState::new();
    for i in 0..80_000u64 {
        auto_play_tick(&mut state, i);
    }
    assert!(
        state.camp.max_unlocked_rank >= 2,
        "80000tick (拠点強化を積みながら複数回挑戦) してもランク2が解放されない — \
         マイルストーンが厳しすぎる可能性がある: max_unlocked_rank={}",
        state.camp.max_unlocked_rank
    );
}

/// `cargo test everlight::simulator::dawn_progression_report -- --nocapture`
/// で確認できる、ランク解放の進み具合の人間向けレポート。
#[test]
fn dawn_progression_report() {
    let mut state = EverlightState::new();
    let mut dawn_ticks: Vec<u64> = Vec::new();
    let mut last_dawn_count = 0u32;
    for i in 0..80_000u64 {
        auto_play_tick(&mut state, i);
        if state.dawn_count != last_dawn_count {
            dawn_ticks.push(i);
            last_dawn_count = state.dawn_count;
        }
    }
    eprintln!(
        "[everlight/dawn] final_max_unlocked_rank={} dawn_count={} dawn_ticks={:?}",
        state.camp.max_unlocked_rank, state.dawn_count, dawn_ticks
    );
}

/// `cargo test everlight::simulator::camp_progression_report -- --nocapture`
/// で確認できる、恒久強化 (`camp.power_level`/`camp.light_level`) が
/// Dawn (ランク解放) の節目ごとにどこまで積み上がるかの人間向けレポート。
/// `auto_play_tick` は拠点に戻るたび買えるだけ買う貪欲戦略なので、
/// 「積極的に稼いで積極的に強化を買い続けた場合の上限」の目安になる。
#[test]
fn camp_progression_report() {
    let mut state = EverlightState::new();
    let mut snapshots: Vec<(u32, u32, u32)> = Vec::new();
    let mut last_dawn_count = 0u32;
    for i in 0..80_000u64 {
        auto_play_tick(&mut state, i);
        if state.dawn_count != last_dawn_count {
            last_dawn_count = state.dawn_count;
            snapshots.push((state.camp.max_unlocked_rank, state.camp.power_level, state.camp.light_level));
        }
    }
    eprintln!(
        "[everlight/camp] final_power_level={} final_light_level={} (rank,power,light)_at_each_dawn={:?}",
        state.camp.power_level, state.camp.light_level, snapshots
    );
}

/// 追加した敵種 (突進者/散甲兵/極甲兵/詠唱者) と新武器 (流星) が、実際の自動
/// プレイの中で到達可能なことを検証する回帰テスト。wave gateの閾値や
/// 武器スロット拡張のコストを調整した際、うっかり到達不能にしてしまう
/// (閾値が高すぎる/拡張枠が高価すぎる) 退行をここで検知する。
#[test]
fn new_enemy_kinds_and_meteor_weapon_appear_over_a_long_run() {
    let mut state = EverlightState::new();
    let mut seen_enemy_kinds = std::collections::HashSet::new();
    let mut seen_meteor = false;

    for i in 0..80_000u64 {
        auto_play_tick(&mut state, i);
        for e in &state.enemies {
            seen_enemy_kinds.insert(e.kind);
        }
        if !seen_meteor && state.loadout.weapons.iter().any(|w| w.kind == WeaponKind::Meteor) {
            seen_meteor = true;
        }
    }

    for kind in [
        EnemyKind::Charger,
        EnemyKind::Caster,
        EnemyKind::SprayShielded,
        EnemyKind::AuroraShielded,
        EnemyKind::Wraith,
        EnemyKind::Brute,
    ] {
        assert!(
            seen_enemy_kinds.contains(&kind),
            "{kind:?} が80000tickの自動プレイで一度も出現しなかった — wave gateが厳しすぎる可能性"
        );
    }
    assert!(seen_meteor, "流星が80000tickの自動プレイで一度も獲得されなかった — 武器スロット拡張が到達不能な可能性");

    for kind in [WeaponKind::Frost, WeaponKind::Chain, WeaponKind::Wave] {
        assert!(
            state.camp.is_weapon_unlocked(kind),
            "{kind:?} が80000tickの自動プレイで一度も解放されなかった — unlock_costが高すぎる可能性"
        );
    }
}

/// 拠点の恒久強化 (`light_level`/`power_level`) には上限が無いため、波の
/// 難易度が波数に対して線形のままだと「十分積めばどこまでも夜番を
/// 続けられる」状態になり得る。マイルストーン波を大きく超える極端な
/// 投資 (`light_level`/`power_level` を150まで積む) を与えても、1回の
/// 夜番が有限tick以内に必ず終わる (灯が尽きる) ことを検証する。
///
/// 30seed試行する: 単一seedだと「ボスがいつ死ぬか」のようなtickの揺れが
/// その後のRNG消費順序を丸ごとずらし (バタフライ効果)、たまたま引いた
/// 1本の乱数列だけの結果に強く左右される。極端な投資は中央値でマイルス
/// トーン(35)の近くまで届く一方、実際に超えられるseedは半数に満たない
/// — ここで検証すべきは以下の2点で、意図的にどちらも「大半のseedで
/// 成立」までは求めない (それは実測される分布と矛盾するため):
/// - 「escalationはいつか必ず勝つ」→ 全seedで灯が尽きて終わるはず (必須)
/// - 「極端な投資は明らかに効いている」→ 中央値到達波がマイルストーンの
///   6割以上、かつ実際に突破できるseedも一定数(20%以上)存在するはず
///   (「壁になっていない」ことの確認。半数以上が突破する保証はしない)
#[test]
fn even_maxed_out_investment_eventually_ends_every_vigil() {
    const MAX_TICKS: u64 = 20_000;
    const SEEDS: u32 = 30;
    let milestone = logic::milestone_wave(5);
    let mut exceeded_milestone = 0u32;
    let mut waves: Vec<u32> = Vec::with_capacity(SEEDS as usize);

    for seed in 1..=SEEDS {
        let mut state = EverlightState::new();
        state.rng_state = seed;
        state.camp.light_level = 150;
        state.camp.power_level = 150;
        state.camp.max_unlocked_rank = 5;
        // 「極端な投資」の一部として、武器も全種解放し、武器/受動効果の
        // 拡張枠も両方買っておく — どれか未購入のままだと恒久強化をいくら
        // 積んでも装備が偏ったまま頭打ちになり、このテストが検証したい
        // 「escalationの強さ」自体を測れなくなる。
        state.camp.unlocked_weapons = WeaponKind::all().to_vec();
        state.camp.extra_weapon_slot_level = 1;
        state.camp.extra_slot_level = 1;
        logic::select_rank(&mut state, 5);
        logic::start_vigil(&mut state);

        let mut t = 0u64;
        while state.phase == Phase::Vigil && t < MAX_TICKS {
            if state.pending_boons.is_some() {
                let pick = preferred_boon(&state);
                logic::choose_boon(&mut state, pick);
            } else if t.is_multiple_of(5) {
                reposition_lantern(&mut state);
            }
            logic::tick(&mut state);
            t += 1;
        }

        assert_eq!(
            state.phase,
            Phase::Camp,
            "極端に投資したキャラクターでも{MAX_TICKS}tick以内に灯が尽きるはず (seed={seed}) — \
             尽きないなら難易度の指数関数的escalationが機能していない: final_wave={}",
            state.wave
        );
        waves.push(state.wave);
        if state.wave > milestone {
            exceeded_milestone += 1;
        }
    }

    waves.sort_unstable();
    let median_wave = waves[waves.len() / 2];
    assert!(
        median_wave as f64 >= milestone as f64 * 0.6,
        "極端な投資をしても中央値の到達波数がマイルストーン({milestone})の6割にも届かない — \
         escalationが厳しすぎる可能性: median_wave={median_wave} waves={waves:?}"
    );
    assert!(
        exceeded_milestone * 5 >= SEEDS,
        "極端な投資をしてもマイルストーン波({milestone})を超えられた試行が2割未満 — \
         escalationが完全な壁になっている可能性: {exceeded_milestone}/{SEEDS}"
    );
}

/// `cargo test everlight::simulator::enemy_density_report -- --nocapture`
/// で確認できる、waveが進むにつれて画面上の敵数がどう伸びるかのレポート。
/// Vampire Survivors的な「後半ほど物量が増える」体感を数値で追える。
#[test]
fn enemy_density_report() {
    let mut state = EverlightState::new();
    state.camp.light_level = 150;
    state.camp.power_level = 150;
    state.camp.max_unlocked_rank = 5;
    logic::select_rank(&mut state, 5);
    logic::start_vigil(&mut state);

    let mut max_enemies_by_wave: Vec<(u32, usize)> = Vec::new();
    let mut last_wave = 0u32;
    let mut t = 0u64;
    while state.phase == Phase::Vigil && t < 20_000 {
        if state.pending_boons.is_some() {
            let pick = preferred_boon(&state);
            logic::choose_boon(&mut state, pick);
        } else if t.is_multiple_of(5) {
            reposition_lantern(&mut state);
        }
        logic::tick(&mut state);
        t += 1;
        if state.wave != last_wave {
            last_wave = state.wave;
            max_enemies_by_wave.push((state.wave, state.enemies.len()));
        } else if let Some(last) = max_enemies_by_wave.last_mut() {
            last.1 = last.1.max(state.enemies.len());
        }
    }
    eprintln!("[everlight/density] enemies_on_field_by_wave={max_enemies_by_wave:?}");
}

/// 初めて遊ぶ人の立ち回り。`reposition_lantern` と同じ狙いを持つが、
/// 1.5秒に1度しか判断せず、止める位置も最大1レーン強ずれる。
fn clumsy_reposition(state: &mut EverlightState) {
    if !state.elapsed_ticks.is_multiple_of(15) {
        return;
    }
    reposition_lantern(state);
    let slip = (state.elapsed_ticks / 15).wrapping_mul(7919) % 25;
    let x = state.lantern.target_x + slip as f64 - 12.0;
    logic::steer_lantern_to(state, x);
}

/// 強化を何も買っていない最初の夜番を1回遊んだ記録。
struct FirstNight {
    wave: u32,
    survival_ticks: u64,
    boon_ticks: Vec<u64>,
    kills_in_first_30s: u32,
    /// 最初の30秒に画面にいた敵の平均。
    early_density: f64,
    /// 波ごとの、画面にいた敵の平均。
    density_by_wave: Vec<f64>,
    ember: u32,
    chests: u32,
    kills: u32,
}

/// 武器を伸ばす選択肢があればそれを、無ければ先頭を取る。
fn preferred_boon(state: &EverlightState) -> usize {
    let is_weapon =
        |k: BoonKind| matches!(k, BoonKind::NewWeapon(_) | BoonKind::LevelWeapon(_) | BoonKind::Evolve(_));
    state.pending_boons.and_then(|options| options.iter().position(|o| is_weapon(o.kind))).unwrap_or(0)
}

fn play_first_night(
    seed: u32,
    steer: impl Fn(&mut EverlightState),
    choose: impl Fn(&EverlightState) -> usize,
) -> FirstNight {
    let mut state = EverlightState::new();
    state.rng_state = seed;
    logic::start_vigil(&mut state);
    let mut boon_ticks = Vec::new();
    let (mut early_sum, mut kills_in_first_30s) = (0usize, 0);
    let mut by_wave: Vec<(usize, usize)> = Vec::new();
    while state.phase == Phase::Vigil && state.elapsed_ticks < 20_000 {
        if state.pending_boons.is_some() {
            boon_ticks.push(state.elapsed_ticks);
            let pick = choose(&state);
            logic::choose_boon(&mut state, pick);
            continue;
        }
        if state.elapsed_ticks.is_multiple_of(5) {
            steer(&mut state);
        }
        logic::tick(&mut state);
        if state.elapsed_ticks <= 300 {
            early_sum += state.enemies.len();
            kills_in_first_30s = state.kill_count;
        }
        let w = state.wave as usize - 1;
        by_wave.resize(by_wave.len().max(w + 1), (0, 0));
        by_wave[w].0 += state.enemies.len();
        by_wave[w].1 += 1;
    }
    FirstNight {
        wave: state.best_wave,
        survival_ticks: state.best_survival_ticks,
        boon_ticks,
        kills_in_first_30s,
        early_density: early_sum as f64 / 300.0,
        density_by_wave: by_wave.iter().map(|&(sum, n)| sum as f64 / n.max(1) as f64).collect(),
        ember: state.ember,
        chests: state.chest_caught_count,
        kills: state.kill_count,
    }
}

fn quantile<T: PartialOrd + Copy>(mut v: Vec<T>, q: f64) -> T {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[(v.len() as f64 * q) as usize]
}

fn median<T: PartialOrd + Copy>(v: Vec<T>) -> T {
    quantile(v, 0.5)
}

/// 最初の夜番の手応えのレポート。
/// `cargo test everlight::simulator::first_night_report -- --nocapture`
#[test]
fn first_night_report() {
    type Steer = fn(&mut EverlightState);
    type Choose = fn(&EverlightState) -> usize;
    let policies: [(&str, Steer, Choose); 4] = [
        ("still", |_| {}, preferred_boon),
        ("clumsy, random boons", clumsy_reposition, |_| 0),
        ("clumsy", clumsy_reposition, preferred_boon),
        ("skilled", reposition_lantern, preferred_boon),
    ];
    for (name, steer, choose) in policies {
        let nights: Vec<FirstNight> = (1..=60).map(|seed| play_first_night(seed, steer, choose)).collect();
        let boon = |i: usize| {
            median(nights.iter().map(|n| n.boon_ticks.get(i).copied().unwrap_or(n.survival_ticks)).collect()) / 10
        };
        let density: Vec<String> = (0..12)
            .filter_map(|w| {
                let v: Vec<f64> = nights.iter().filter_map(|n| n.density_by_wave.get(w).copied()).collect();
                (v.len() > 10).then(|| format!("{:.0}", v.iter().sum::<f64>() / v.len() as f64))
            })
            .collect();
        eprintln!(
            "[everlight/first_night] {name}: wave={} (p25 {}, p75 {}) survival={}s boons={} (1st {}s, 2nd {}s, 3rd {}s, 5th {}s) \
             kills30s={} early_density={:.1} ember={} chests={} kills={} density_by_wave={}",
            median(nights.iter().map(|n| n.wave).collect()),
            quantile(nights.iter().map(|n| n.wave).collect(), 0.25),
            quantile(nights.iter().map(|n| n.wave).collect(), 0.75),
            median(nights.iter().map(|n| n.survival_ticks).collect::<Vec<_>>()) / 10,
            median(nights.iter().map(|n| n.boon_ticks.len()).collect()),
            boon(0),
            boon(1),
            boon(2),
            boon(4),
            median(nights.iter().map(|n| n.kills_in_first_30s).collect()),
            median(nights.iter().map(|n| n.early_density).collect()),
            median(nights.iter().map(|n| n.ember).collect()),
            median(nights.iter().map(|n| n.chests).collect()),
            median(nights.iter().map(|n| n.kills).collect()),
            density.join("/"),
        );
    }
}

/// 灯を動かすことが結果に効くことの検証。動かさなくても同じだけ進めるなら、
/// 唯一の操作に意味が無い。
#[test]
fn moving_the_lantern_beats_standing_still() {
    let wave_with = |steer: fn(&mut EverlightState)| {
        median((1..=40).map(|seed| play_first_night(seed, steer, preferred_boon).wave).collect())
    };
    let (still, clumsy) = (wave_with(|_| {}), wave_with(clumsy_reposition));
    assert!(clumsy >= still + 4, "動かした時の到達波数 {clumsy} が、動かさない時 {still} と大差ない");
}

/// 最初の1分に手応えがあることの検証: 画面に常に敵がいて、強化がすぐ選べる。
#[test]
fn first_minute_is_busy_and_rewards_quickly() {
    let nights: Vec<FirstNight> =
        (1..=40).map(|seed| play_first_night(seed, clumsy_reposition, preferred_boon)).collect();
    let boon = |i: usize| median(nights.iter().map(|n| n.boon_ticks.get(i).copied().unwrap_or(u64::MAX)).collect());
    assert!(boon(0) <= 150, "最初の強化まで{}tick", boon(0));
    assert!(boon(2) <= 450, "3つめの強化まで{}tick", boon(2));
    let density = median(nights.iter().map(|n| n.early_density).collect());
    assert!(density >= 3.0, "最初の30秒の敵が平均{density:.1}体しか居ない");
}

/// 装備が揃った後半ほど画面が埋まっていくことの検証。
#[test]
fn enemies_keep_growing_denser_through_the_first_night() {
    let nights: Vec<FirstNight> =
        (1..=40).map(|seed| play_first_night(seed, reposition_lantern, preferred_boon)).collect();
    let density = |wave: usize| {
        median(nights.iter().filter_map(|n| n.density_by_wave.get(wave - 1).copied()).collect::<Vec<_>>())
    };
    let (early, late) = (density(2), density(10));
    assert!(late >= early * 2.0, "第2波 {early:.1}体 → 第10波 {late:.1}体で、賑やかになっていない");
}
