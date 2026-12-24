//! 常夜灯 — 降り注ぐ魔物から最後の灯を守り抜く、縦画面バレットヘヴン×
//! タワーディフェンス。
//!
//! コアループ:
//!   1. 拠点で残光を払って恒久強化を整え、挑戦ランクを選んで夜番へ出る
//!   2. 灯を左右のレーンへ動かしながら、自動発砲する武器で敵を迎撃する
//!   3. 精鋭/魔王を倒すと宝箱が落ちる。受け止めるとレベルアップ選択肢が
//!      開き、新しい武器/効果を得るか既存を強化するかを選ぶ
//!   4. ランクの最終波 (`logic::milestone_wave`) の最終ボスを倒すと
//!      「Dawn」を達成し、次のランクが解放される (プレイは続行可能)
//!   5. 灯が0になる、または自ら撤退すると拠点へ戻る。波数と生存時間の
//!      自己ベストが記録される (残光・解放ランクは失われない)

pub mod actions;
pub mod effects;
pub mod logic;
pub mod render;
mod scene;
pub mod short_night;
pub mod save;
pub mod state;

#[cfg(test)]
mod simulator;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use crate::effects::FrameClock;
use crate::games::{Game, GameChoice};
use crate::input::{ClickState, InputEvent};
use crate::sound;
use crate::time;

use actions::*;
use effects::EverlightEffects;
use short_night::logic::{Node, ShortNight};
use state::{Phase, WORLD_W};

/// 短夜の夜の途中で保存する間隔 (tick)。1夜が30秒前後と短いので、夜番の
/// 自動保存より細かくする。
const SHORT_NIGHT_SAVE_TICKS: u64 = 30;

pub struct EverlightGame {
    pub state: state::EverlightState,
    effects: RefCell<EverlightEffects>,
    prev: Cell<PrevSnapshot>,
    frame_clock: FrameClock,
    save_countdown: u32,
    /// 短夜を遊んでいる間だけ `Some`。入力・時間・描画をすべて引き受ける。
    short_night: Option<ShortNight>,
}

/// 前フレームのカウンタのスナップショット。render 毎に差分を見て演出を
/// トリガする (`detect_transitions`)。値そのものではなく単調増加カウンタの
/// 差分を見るのは、1回のrenderに複数tickがまとまった時に演出の発火を
/// 取りこぼさないため (state.rsのコメント参照)。
#[derive(Clone, Copy)]
struct PrevSnapshot {
    phase: Phase,
    wave: u32,
    light_hit_count: u32,
    dawn_count: u32,
}

impl PrevSnapshot {
    fn capture(state: &state::EverlightState) -> Self {
        Self {
            phase: state.phase,
            wave: state.wave,
            light_hit_count: state.light_hit_count,
            dawn_count: state.dawn_count,
        }
    }
}

/// 戦闘の出来事を音と振動へ変えるためのカウンタ。`PrevSnapshot` と同じく
/// 単調増加カウンタの差分だけを見る。演出と違ってtickの直後に鳴らすのは、
/// 描画を待つと最大1フレーム遅れて「当たった瞬間」からずれるため。
#[derive(Clone, Copy)]
struct SoundCounters {
    vigil: bool,
    kills: u32,
    embers: u32,
    light_hits: u32,
    boons: u32,
    bosses: u32,
    dawns: u32,
}

impl SoundCounters {
    fn capture(state: &state::EverlightState) -> Self {
        Self {
            vigil: state.phase == Phase::Vigil,
            kills: state.kill_count,
            embers: state.ember_caught_count,
            light_hits: state.light_hit_count,
            boons: state.boon_open_count,
            bosses: state.boss_spawn_count,
            dawns: state.dawn_count,
        }
    }

    /// 同じtickに重なった出来事は、大きい方だけを鳴らす。全部鳴らすと
    /// 節目の音が撃破音に埋もれる。撃破と回収だけは重ねてよい軽い音にして
    /// あり、敵が多いほど自然に賑やかになる。
    fn sounds_since(&self, now: &Self) -> Vec<&'static str> {
        if self.vigil && !now.vigil {
            return vec![sound::DEFEAT];
        }
        if now.dawns != self.dawns {
            return vec![sound::VICTORY];
        }
        if now.bosses != self.bosses {
            return vec![sound::BOSS_APPEAR];
        }
        if now.boons != self.boons {
            return vec![sound::LEVEL_UP];
        }
        if now.light_hits != self.light_hits {
            return vec![sound::DAMAGE];
        }
        let mut out = Vec::new();
        if now.kills > self.kills {
            out.push(sound::KILL);
        }
        if now.embers != self.embers {
            out.push(sound::EMBER);
        }
        out
    }

    fn play_changes(&self, now: &Self) {
        for name in self.sounds_since(now) {
            sound::play(name);
        }
    }
}

impl Default for EverlightGame {
    fn default() -> Self {
        Self::new()
    }
}

impl EverlightGame {
    pub fn new() -> Self {
        #[allow(unused_mut)]
        let mut state = state::EverlightState::new();
        #[cfg(target_arch = "wasm32")]
        save::load_game(&mut state);
        let prev = PrevSnapshot::capture(&state);
        Self {
            state,
            effects: RefCell::new(EverlightEffects::new()),
            prev: Cell::new(prev),
            frame_clock: FrameClock::new(),
            save_countdown: save::AUTOSAVE_INTERVAL,
            short_night: None,
        }
    }

    fn open_short_night(&mut self) -> bool {
        #[allow(unused_mut)]
        let mut game = ShortNight::default();
        #[cfg(target_arch = "wasm32")]
        if let Some(progress) = short_night::save::load() {
            game.progress = progress;
        }
        self.short_night = Some(game);
        sound::play(sound::SELECT);
        true
    }

    fn save_short_night(&self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(game) = &self.short_night {
            short_night::save::save(&game.banked());
        }
    }

    /// 短夜の操作。キーも同じIDへ写して1か所で扱う。
    fn act_in_short_night(&mut self, action_id: u16) -> bool {
        let Some(game) = &mut self.short_night else { return false };
        if game.night.is_some() {
            if let Some(ratio) = steer_ratio(action_id) {
                game.steer(ratio * WORLD_W);
                return true;
            }
            if action_id == SHORT_NIGHT_END {
                game.end_early();
                return true;
            }
            return false;
        }
        if game.guard > 0 {
            return true;
        }
        match action_id {
            SHORT_NIGHT_GO => {
                game.start_night();
                sound::play(sound::SELECT);
            }
            SHORT_NIGHT_LEAVE => {
                self.save_short_night();
                self.short_night = None;
                short_night::render::leave();
                sound::play(sound::CLICK);
            }
            id => {
                let Some(node) = id.checked_sub(SHORT_NIGHT_NODE_BASE).and_then(|i| Node::from_index(i as usize)) else {
                    return false;
                };
                sound::play(if game.touch(node) { sound::PURCHASE } else { sound::CLICK });
                self.save_short_night();
            }
        }
        true
    }

    fn tick_short_night(&mut self, delta_ticks: u32) {
        let Some(game) = &mut self.short_night else { return };
        for _ in 0..delta_ticks {
            let before = game.night.as_ref().map(|n| (n.tally, n.afterglow.is_some(), n.moon_felled));
            game.tick();
            let after = game.night.as_ref().map(|n| (n.tally, n.afterglow.is_some(), n.moon_felled));
            let (Some((was, was_out, _)), Some((now, is_out, dawn))) = (before, after) else {
                if before.is_some() {
                    // 夜が終わり、持ち帰りが確定した。
                    self.save_short_night();
                }
                break;
            };
            if is_out && !was_out {
                sound::play(if dawn { sound::VICTORY } else { sound::DEFEAT });
                continue;
            }
            if now.leaks > was.leaks {
                sound::play(sound::DAMAGE);
            }
            if now.meteors > was.meteors {
                sound::play(sound::CRITICAL);
            }
            if now.kills > was.kills {
                sound::play(sound::KILL);
            }
            if now.embers > was.embers {
                sound::play(sound::EMBER);
            }
        }
        // 夜の途中で端末に閉じられても、拾ったぶんを失わせない。
        if self.short_night.as_ref().is_some_and(|g| g.night.is_some() && g.clock.is_multiple_of(SHORT_NIGHT_SAVE_TICKS)) {
            self.save_short_night();
        }
    }

    fn handle_key(&mut self, ch: char) -> bool {
        if let Some(game) = &mut self.short_night {
            let in_night = game.night.is_some();
            return match ch {
                'h' if in_night => {
                    game.nudge(-9.0);
                    true
                }
                'l' if in_night => {
                    game.nudge(9.0);
                    true
                }
                'r' if in_night => self.act_in_short_night(SHORT_NIGHT_END),
                ' ' if !in_night => self.act_in_short_night(SHORT_NIGHT_GO),
                'q' if !in_night => self.act_in_short_night(SHORT_NIGHT_LEAVE),
                _ => false,
            };
        }
        if self.state.pending_boons.is_some() {
            return match ch {
                '1' => self.choose_boon_and_notify(0),
                '2' => self.choose_boon_and_notify(1),
                '3' => self.choose_boon_and_notify(2),
                _ => false,
            };
        }
        if self.state.weapon_detail_modal.is_some() {
            // 設定画面の確認ダイアログ (y=はい / n・q=いいえ) と同じ配色に
            // 揃える。'q' をここで消費して `true` を返すことで、main.rs の
            // 「ゲームが消費しなければメニューへ戻る」処理より先にモーダルを
            // 閉じる — ポインタで開いたモーダルをキーボードだけでも
            // 必ず閉じられるようにするため。
            return match ch {
                'y' => self.buy_and_notify(logic::confirm_weapon_detail_purchase),
                'n' | 'q' => {
                    logic::close_weapon_detail_modal(&mut self.state);
                    sound::play(sound::CLICK);
                    true
                }
                _ => false,
            };
        }
        match self.state.phase {
            Phase::Camp => match ch {
                '1' => self.buy_and_notify(logic::purchase_light),
                '2' => self.buy_and_notify(logic::purchase_power),
                '3' => self.buy_and_notify(logic::purchase_extra_slot),
                '4' => self.buy_and_notify(logic::purchase_extra_weapon_slot),
                ' ' => {
                    logic::start_vigil(&mut self.state);
                    sound::play(sound::SELECT);
                    true
                }
                'k' => {
                    adjust_scroll(&self.state.camp_scroll, -3);
                    true
                }
                'j' => {
                    adjust_scroll(&self.state.camp_scroll, 3);
                    true
                }
                'h' => self.select_rank_and_notify(-1),
                'l' => self.select_rank_and_notify(1),
                '[' => self.cycle_starting_weapon_and_notify(-1),
                ']' => self.cycle_starting_weapon_and_notify(1),
                '{' => self.cycle_lantern_type_and_notify(-1),
                '}' => self.cycle_lantern_type_and_notify(1),
                _ => false,
            },
            Phase::Vigil => match ch {
                'h' => {
                    logic::nudge_lantern(&mut self.state, -1);
                    true
                }
                'l' => {
                    logic::nudge_lantern(&mut self.state, 1);
                    true
                }
                'r' => {
                    logic::retreat_to_camp(&mut self.state);
                    sound::play(sound::CLICK);
                    // 撤退は入力ハンドラでphaseを直接Campへ変えるため、
                    // tick()側のVigil→Camp遷移検知 (was_vigil) では捉えられない。
                    self.flush_save();
                    true
                }
                _ => false,
            },
        }
    }

    fn handle_click(&mut self, action_id: u16) -> bool {
        if self.short_night.is_some() {
            return self.act_in_short_night(action_id);
        }
        if self.state.pending_boons.is_some() {
            if (BOON_OPTION_BASE..BOON_OPTION_BASE + 3).contains(&action_id) {
                return self.choose_boon_and_notify((action_id - BOON_OPTION_BASE) as usize);
            }
            return false;
        }
        if self.state.weapon_detail_modal.is_some() {
            return match action_id {
                CAMP_WEAPON_DETAIL_CONFIRM => self.buy_and_notify(logic::confirm_weapon_detail_purchase),
                CAMP_WEAPON_DETAIL_CLOSE => {
                    logic::close_weapon_detail_modal(&mut self.state);
                    sound::play(sound::CLICK);
                    true
                }
                _ => false,
            };
        }
        match self.state.phase {
            Phase::Camp => match action_id {
                CAMP_UPGRADE_LIGHT => self.buy_and_notify(logic::purchase_light),
                CAMP_UPGRADE_POWER => self.buy_and_notify(logic::purchase_power),
                CAMP_UPGRADE_EXTRA_SLOT => self.buy_and_notify(logic::purchase_extra_slot),
                CAMP_UPGRADE_EXTRA_WEAPON_SLOT => self.buy_and_notify(logic::purchase_extra_weapon_slot),
                CAMP_START_VIGIL => {
                    logic::start_vigil(&mut self.state);
                    sound::play(sound::SELECT);
                    true
                }
                SHORT_NIGHT_OPEN => self.open_short_night(),
                CAMP_SCROLL_UP => {
                    adjust_scroll(&self.state.camp_scroll, -3);
                    true
                }
                CAMP_SCROLL_DOWN => {
                    adjust_scroll(&self.state.camp_scroll, 3);
                    true
                }
                CAMP_RANK_DOWN => self.select_rank_and_notify(-1),
                CAMP_RANK_UP => self.select_rank_and_notify(1),
                CAMP_STARTING_WEAPON_PREV => self.cycle_starting_weapon_and_notify(-1),
                CAMP_STARTING_WEAPON_NEXT => self.cycle_starting_weapon_and_notify(1),
                CAMP_LANTERN_TYPE_PREV => self.cycle_lantern_type_and_notify(-1),
                CAMP_LANTERN_TYPE_NEXT => self.cycle_lantern_type_and_notify(1),
                CAMP_TAB_PREPARE => {
                    switch_camp_tab(&mut self.state, state::CampTab::Prepare);
                    sound::play(sound::CLICK);
                    true
                }
                CAMP_TAB_UPGRADES => {
                    switch_camp_tab(&mut self.state, state::CampTab::Upgrades);
                    sound::play(sound::CLICK);
                    true
                }
                CAMP_TAB_WEAPONS => {
                    switch_camp_tab(&mut self.state, state::CampTab::Weapons);
                    sound::play(sound::CLICK);
                    true
                }
                CAMP_TAB_STATS => {
                    switch_camp_tab(&mut self.state, state::CampTab::Stats);
                    sound::play(sound::CLICK);
                    true
                }
                id if (CAMP_UNLOCK_WEAPON_BASE..CAMP_UNLOCK_WEAPON_BASE + state::WeaponKind::all().len() as u16)
                    .contains(&id) =>
                {
                    match state::WeaponKind::from_save_id((id - CAMP_UNLOCK_WEAPON_BASE) as u8) {
                        Some(kind) => {
                            logic::open_weapon_detail_modal(&mut self.state, kind);
                            sound::play(sound::CLICK);
                            true
                        }
                        None => false,
                    }
                }
                _ => false,
            },
            Phase::Vigil => match action_id {
                RETREAT_TO_CAMP => {
                    logic::retreat_to_camp(&mut self.state);
                    sound::play(sound::CLICK);
                    // 撤退は入力ハンドラでphaseを直接Campへ変えるため、
                    // tick()側のVigil→Camp遷移検知 (was_vigil) では捉えられない。
                    self.flush_save();
                    true
                }
                id => match steer_ratio(id) {
                    Some(ratio) => {
                        logic::steer_lantern_to(&mut self.state, ratio * WORLD_W);
                        true
                    }
                    None => false,
                },
            },
        }
    }

    fn buy_and_notify(&mut self, purchase: impl FnOnce(&mut state::EverlightState) -> bool) -> bool {
        if purchase(&mut self.state) {
            sound::play(sound::PURCHASE);
            // 次の定期autosaveを待つと、直後にリロードされた場合に
            // 恒久強化の購入が消えてしまうため即座に保存する。
            self.flush_save();
        } else {
            sound::play(sound::ERROR);
        }
        true
    }

    fn choose_boon_and_notify(&mut self, index: usize) -> bool {
        if self.state.boon_guard_ticks > 0 {
            return true;
        }
        if logic::choose_boon(&mut self.state, index) {
            sound::play(sound::ENHANCE);
        }
        true
    }

    /// 挑戦ランクを `delta` (+1/-1) だけ動かす。範囲外は `logic::select_rank`
    /// が `max_unlocked_rank` へクランプするので、境界での操作もno-opに
    /// なるだけで安全。`buy_and_notify` と同じく、実際に動いたか (CLICK) /
    /// 境界で動けなかったか (ERROR) を音で区別する。
    fn select_rank_and_notify(&mut self, delta: i32) -> bool {
        let before = self.state.camp.selected_rank;
        let cur = before as i32;
        let next = (cur + delta).max(1) as u32;
        logic::select_rank(&mut self.state, next);
        if self.state.camp.selected_rank != before {
            sound::play(sound::CLICK);
            // 次の定期autosaveを待つと、直後にリロードされた場合に選択が
            // 第1夜へ戻ってしまうため、購入と同様に即座に保存する。
            self.flush_save();
        } else {
            sound::play(sound::ERROR);
        }
        true
    }

    fn cycle_starting_weapon_and_notify(&mut self, delta: i32) -> bool {
        let before = self.state.camp.starting_weapon;
        logic::cycle_starting_weapon(&mut self.state, delta);
        if self.state.camp.starting_weapon != before {
            sound::play(sound::CLICK);
            self.flush_save();
        } else {
            sound::play(sound::ERROR);
        }
        true
    }

    fn cycle_lantern_type_and_notify(&mut self, delta: i32) -> bool {
        let before = self.state.camp.lantern_type;
        logic::cycle_lantern_type(&mut self.state, delta);
        if self.state.camp.lantern_type != before {
            sound::play(sound::CLICK);
            self.flush_save();
        }
        true
    }

    fn detect_transitions(&self, area: Rect) {
        let prev = self.prev.get();
        let mut effects = self.effects.borrow_mut();
        let header = Rect::new(area.x, area.y, area.width, 4.min(area.height));

        if self.state.light_hit_count != prev.light_hit_count {
            effects.push_light_hit(header);
        }
        if self.state.dawn_count != prev.dawn_count {
            effects.push_dawn(header);
        }
        // `!=` だと、夜番終了後 `start_vigil` が wave を1へ戻した時にも
        // 「波が変わった」と誤検知して無関係な進行演出が出てしまう
        // (wave は breach_count 等と違って表示上リセットが必要なので、
        // 値を単調にする代わりにここで増加方向のみを見る)。
        if self.state.wave > prev.wave {
            effects.push_wave_advance(header);
        }
        if prev.phase == Phase::Vigil && self.state.phase == Phase::Camp {
            effects.push_vigil_end(area);
        }

        drop(effects);
        self.prev.set(PrevSnapshot::capture(&self.state));
    }

    fn flush_save(&mut self) {
        #[cfg(target_arch = "wasm32")]
        save::save_game(&self.state);
        self.save_countdown = save::AUTOSAVE_INTERVAL;
    }
}

impl Game for EverlightGame {
    fn choice(&self) -> GameChoice {
        GameChoice::Everlight
    }

    fn handle_input(&mut self, event: &InputEvent) -> bool {
        match event {
            InputEvent::Key(c) => self.handle_key(*c),
            InputEvent::Click(_, id) => self.handle_click(*id),
        }
    }

    fn tick(&mut self, delta_ticks: u32) {
        if self.short_night.is_some() {
            self.tick_short_night(delta_ticks);
            return;
        }
        let was_vigil = self.state.phase == Phase::Vigil;
        let before = SoundCounters::capture(&self.state);
        let prev_max_unlocked_rank = self.state.camp.max_unlocked_rank;
        logic::tick_n(&mut self.state, delta_ticks);
        before.play_changes(&SoundCounters::capture(&self.state));

        if was_vigil && self.state.phase == Phase::Camp {
            // 夜番終了でember/自己ベストが確定した直後 — 次の定期autosave
            // (最大30秒後) を待つとリロードで記録が失われうるため即座に保存する。
            self.flush_save();
        } else if self.state.camp.max_unlocked_rank != prev_max_unlocked_rank {
            // Dawn達成で解放ランクが増えた瞬間。夜番はまだ続いているので
            // 上のvigil終了パスは通らない — ここで個別に即時保存する。
            self.flush_save();
        } else if self.save_countdown > delta_ticks {
            self.save_countdown -= delta_ticks;
        } else {
            self.flush_save();
        }
    }

    fn set_frame_alpha(&mut self, alpha: f64) {
        if let Some(game) = &mut self.short_night {
            game.frame_alpha = alpha;
        }
        // 選択モーダルの間はtickが止まる。補間も止めないと、同じ1tickぶんの
        // 動きを繰り返し描いて震えて見える。
        self.state.frame_alpha = if self.state.pending_boons.is_some() { 1.0 } else { alpha };
    }

    fn on_leave(&mut self) {
        if let Some(game) = &mut self.short_night {
            game.settle();
            self.save_short_night();
            self.short_night = None;
        }
        // qキーやグローバル戻るボタンでの離脱はこのインスタンスを破棄する
        // (main.rsがAppStateを丸ごと差し替える) ため、夜番中に離脱すると
        // end_vigilを経ないまま自己ベストが確定せず終わる — 獲得ember
        // は保存されるのに記録だけ静かに消える非対称を防ぐため、離脱時も
        // 撤退と同じ扱いで確定させてから保存する (Camp中なら no-op)。
        logic::retreat_to_camp(&mut self.state);
        render::leave_battlefield();
        self.flush_save();
    }

    fn render(&self, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>) {
        if let Some(game) = &self.short_night {
            short_night::render::render(game, f, area, click_state);
            return;
        }
        self.detect_transitions(area);
        render::render(&self.state, f, area, click_state);
        let elapsed = self.frame_clock.elapsed(time::now_ms().unwrap_or(0.0));
        self.effects.borrow_mut().process(elapsed, f.buffer_mut(), area);
    }
}

/// タブ切替時に拠点画面のスクロールを先頭へ戻す。タブごとに内容の長さが
/// 大きく異なるため、前のタブで深くスクロールしていると切替直後に
/// 「いきなり中間位置」が表示されて違和感が出る。
fn switch_camp_tab(state: &mut state::EverlightState, tab: state::CampTab) {
    if state.camp_tab != tab {
        state.camp_scroll.set(0);
    }
    state.camp_tab = tab;
}

/// `Cell<u16>` スクロール値を負にならないよう飽和加算/減算で更新する。
/// 上限側のクランプは描画側 (`ScrollableTab`) がコンテンツ高さに合わせて行う。
fn adjust_scroll(cell: &Cell<u16>, delta: i32) {
    let cur = cell.get() as i32;
    let next = (cur + delta).clamp(0, u16::MAX as i32) as u16;
    cell.set(next);
}

#[cfg(test)]
mod tests {
    use super::*;
    use state::{BoonKind, BoonOption, WeaponKind};

    fn click(id: u16) -> InputEvent {
        InputEvent::Click(crate::input::ClickScope::Game(GameChoice::Everlight), id)
    }

    #[test]
    fn choice_reports_everlight() {
        let game = EverlightGame::new();
        assert_eq!(game.choice(), GameChoice::Everlight);
    }

    #[test]
    fn start_vigil_via_click_transitions_phase() {
        let mut game = EverlightGame::new();
        assert!(game.handle_input(&click(CAMP_START_VIGIL)));
        assert_eq!(game.state.phase, Phase::Vigil);
    }

    #[test]
    fn tick_advances_vigil_and_autosave_countdown() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        let before = game.save_countdown;
        game.tick(5);
        assert_eq!(game.state.elapsed_ticks, 5);
        assert_eq!(game.save_countdown, before - 5);
    }

    #[test]
    fn purchase_flushes_save_immediately_instead_of_waiting_for_autosave() {
        // 定期autosave (最大30秒後) を待つ間にリロードされると恒久強化の
        // 購入が失われるため、購入成功時は即座に保存されるはず。
        // `flush_save` は必ず `save_countdown` をリセットするので、遠い
        // 値に設定してから購入し、リセットされたことでflushを検証する。
        let mut game = EverlightGame::new();
        game.state.ember = 999_999;
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;
        assert!(game.buy_and_notify(logic::purchase_light));
        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL,
            "購入成功時にflush_saveが呼ばれてsave_countdownがリセットされるはず"
        );
    }

    #[test]
    fn vigil_end_flushes_save_immediately_instead_of_waiting_for_autosave() {
        // 夜番終了でember/自己ベストが確定した直後にリロードされても
        // 記録が失われないよう、定期autosaveを待たず即座に保存されるはず。
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.state.lantern.light = 0;
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;

        game.tick(1);

        assert_eq!(game.state.phase, Phase::Camp, "灯が尽きて夜番が終了しているはず");
        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL,
            "夜番終了時にflush_saveが呼ばれてsave_countdownがリセットされるはず"
        );
    }

    #[test]
    fn steering_moves_the_lantern_to_the_touched_position() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        assert!(game.handle_input(&click(steer_action(0.0))));
        assert_eq!(game.state.lantern.target_lane, 0);
        assert!(game.handle_input(&click(steer_action(0.73))));
        assert!((game.state.lantern.target_x - WORLD_W * 0.73).abs() < 1.0, "触れた位置そのものへ向かう");
    }

    #[test]
    fn retreat_click_returns_to_camp() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        assert!(game.handle_input(&click(RETREAT_TO_CAMP)));
        assert_eq!(game.state.phase, Phase::Camp);
    }

    #[test]
    fn retreat_flushes_save_immediately_instead_of_waiting_for_autosave() {
        // 撤退は入力ハンドラでphaseを直接Campへ変えるため、tick()の
        // Vigil→Camp遷移検知 (was_vigil) を経由しない。ここで即保存
        // しないと、確定したはずの自己ベストが撤退直後のリロードで失われる。
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;
        assert!(game.handle_input(&click(RETREAT_TO_CAMP)));
        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL,
            "撤退クリック時にflush_saveが呼ばれてsave_countdownがリセットされるはず"
        );
    }

    #[test]
    fn leaving_during_an_active_vigil_banks_the_current_run_before_saving() {
        // qキーやグローバル戻るボタンでの離脱はこのインスタンスを破棄する
        // ため、夜番中に離脱すると end_vigil を経ないまま自己ベストが
        // 確定しない — 獲得emberは保存されるのに記録だけ静かに消える
        // 非対称を防ぐ回帰テスト。
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.state.wave = 5;
        game.state.elapsed_ticks = 1234;

        game.on_leave();

        assert_eq!(game.state.phase, Phase::Camp, "離脱時は撤退と同じ扱いで拠点へ戻るはず");
        assert_eq!(game.state.best_wave, 5, "離脱前のwaveが自己ベストとして確定するはず");
        assert_eq!(
            game.state.best_survival_ticks, 1234,
            "離脱前の生存時間が自己ベストとして確定するはず"
        );
    }

    #[test]
    fn retreat_key_flushes_save_immediately_instead_of_waiting_for_autosave() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;
        assert!(game.handle_input(&InputEvent::Key('r')));
        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL,
            "撤退キー入力時にflush_saveが呼ばれてsave_countdownがリセットされるはず"
        );
    }

    #[test]
    fn boon_modal_ignores_input_until_the_guard_expires() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.state.pending_boons = Some([BoonOption { kind: BoonKind::NewWeapon(WeaponKind::Aurora) }; 3]);
        game.state.boon_guard_ticks = state::BOON_GUARD_TICKS;
        game.handle_input(&click(BOON_OPTION_BASE));
        assert!(game.state.pending_boons.is_some(), "戦闘中の連打がそのまま選択になってはいけない");
        game.tick(state::BOON_GUARD_TICKS);
        game.handle_input(&click(BOON_OPTION_BASE));
        assert!(game.state.pending_boons.is_none());
    }

    #[test]
    fn combat_sounds_follow_what_happened_in_the_tick() {
        let mut state = state::EverlightState::new();
        logic::start_vigil(&mut state);
        let before = SoundCounters::capture(&state);
        assert!(before.sounds_since(&SoundCounters::capture(&state)).is_empty());

        state.kill_count += 3;
        state.ember_caught_count += 1;
        assert_eq!(before.sounds_since(&SoundCounters::capture(&state)), vec![sound::KILL, sound::EMBER]);

        // 節目の音は撃破音に埋もれさせない。
        state.boon_open_count += 1;
        assert_eq!(before.sounds_since(&SoundCounters::capture(&state)), vec![sound::LEVEL_UP]);
    }

    #[test]
    fn boon_modal_click_is_consumed_and_ignores_lane_taps() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.state.pending_boons = Some([
            BoonOption { kind: BoonKind::NewWeapon(WeaponKind::Spray) },
            BoonOption { kind: BoonKind::NewWeapon(WeaponKind::Aurora) },
            BoonOption { kind: BoonKind::NewWeapon(WeaponKind::Halo) },
        ]);
        // モーダル表示中はレーンタップを無視する (誤操作防止)。
        assert!(!game.handle_input(&click(steer_action(0.0))));
        assert!(game.handle_input(&click(BOON_OPTION_BASE + 1)));
        assert!(game.state.loadout.weapons.iter().any(|w| w.kind == WeaponKind::Aurora));
    }

    #[test]
    fn tapping_a_weapon_unlock_row_opens_a_detail_modal_instead_of_buying_immediately() {
        let mut game = EverlightGame::new();
        game.state.ember = 1000;
        let action_id = CAMP_UNLOCK_WEAPON_BASE + WeaponKind::Spray.save_id() as u16;
        assert!(game.handle_input(&click(action_id)));
        assert_eq!(game.state.weapon_detail_modal, Some(WeaponKind::Spray));
        assert!(!game.state.camp.is_weapon_unlocked(WeaponKind::Spray), "タップした時点ではまだ購入されないはず");
    }

    #[test]
    fn confirming_the_weapon_detail_modal_purchases_and_closes_it() {
        let mut game = EverlightGame::new();
        game.state.ember = 1000;
        game.state.weapon_detail_modal = Some(WeaponKind::Spray);
        assert!(game.handle_input(&click(CAMP_WEAPON_DETAIL_CONFIRM)));
        assert!(game.state.camp.is_weapon_unlocked(WeaponKind::Spray));
        assert_eq!(game.state.weapon_detail_modal, None, "購入が成立したらモーダルは閉じるはず");
    }

    #[test]
    fn closing_the_weapon_detail_modal_does_not_purchase_anything() {
        let mut game = EverlightGame::new();
        game.state.ember = 1000;
        game.state.weapon_detail_modal = Some(WeaponKind::Spray);
        assert!(game.handle_input(&click(CAMP_WEAPON_DETAIL_CLOSE)));
        assert_eq!(game.state.weapon_detail_modal, None);
        assert!(!game.state.camp.is_weapon_unlocked(WeaponKind::Spray), "閉じるだけでは購入されないはず");
    }

    #[test]
    fn weapon_detail_modal_blocks_background_camp_clicks_and_keys() {
        let mut game = EverlightGame::new();
        game.state.ember = 1000;
        game.state.weapon_detail_modal = Some(WeaponKind::Spray);
        assert!(!game.handle_input(&click(CAMP_UPGRADE_LIGHT)), "モーダル表示中は背後の購入操作を無視するはず");
        assert_eq!(game.state.camp.light_level, 0);
        assert!(!game.handle_input(&InputEvent::Key('1')));
        assert_eq!(game.state.camp.light_level, 0, "モーダル表示中はキー操作も無視するはず");
    }

    #[test]
    fn pressing_y_confirms_the_weapon_detail_modal_via_keyboard() {
        let mut game = EverlightGame::new();
        game.state.ember = 1000;
        game.state.weapon_detail_modal = Some(WeaponKind::Spray);
        assert!(game.handle_input(&InputEvent::Key('y')));
        assert!(game.state.camp.is_weapon_unlocked(WeaponKind::Spray));
        assert_eq!(game.state.weapon_detail_modal, None);
    }

    #[test]
    fn pressing_n_or_q_closes_the_weapon_detail_modal_via_keyboard() {
        for ch in ['n', 'q'] {
            let mut game = EverlightGame::new();
            game.state.ember = 1000;
            game.state.weapon_detail_modal = Some(WeaponKind::Spray);
            assert!(game.handle_input(&InputEvent::Key(ch)), "'{ch}' でモーダルを閉じられるはず");
            assert_eq!(game.state.weapon_detail_modal, None);
            assert!(!game.state.camp.is_weapon_unlocked(WeaponKind::Spray), "閉じるだけでは購入されないはず");
        }
    }

    #[test]
    fn pressing_q_with_the_modal_open_does_not_leave_the_game() {
        // main.rs は 'q' を「ゲームが消費しなければメニューへ戻る」判定に
        // 使う。モーダルの'q'ハンドラが `true` を返さないと、ポインタで
        // 開いたモーダルを閉じたいだけの操作でゲームごと抜けてしまう。
        let mut game = EverlightGame::new();
        game.state.weapon_detail_modal = Some(WeaponKind::Spray);
        let consumed = game.handle_input(&InputEvent::Key('q'));
        assert!(consumed, "'q' はモーダルが消費し、上位のメニュー復帰処理へは渡らないはず");
    }

    #[test]
    fn keyboard_can_cycle_starting_weapon_and_lantern_type() {
        let mut game = EverlightGame::new();
        game.state.ember = 1000;
        logic::purchase_weapon_unlock(&mut game.state, WeaponKind::Spray);

        assert!(game.handle_input(&InputEvent::Key(']')));
        assert_eq!(game.state.camp.starting_weapon, WeaponKind::Spray, "']' で次の初期武器へ進むはず");
        assert!(game.handle_input(&InputEvent::Key('[')));
        assert_eq!(game.state.camp.starting_weapon, WeaponKind::Bolt, "'[' で前の初期武器へ戻るはず");

        assert!(game.handle_input(&InputEvent::Key('}')));
        assert_eq!(game.state.camp.lantern_type, state::LanternType::Swift, "'}}' で次の灯タイプへ進むはず");
        assert!(game.handle_input(&InputEvent::Key('{')));
        assert_eq!(game.state.camp.lantern_type, state::LanternType::Steady, "'{{' で前の灯タイプへ戻るはず");
    }

    #[test]
    fn detect_transitions_triggers_effect_on_light_hit() {
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        let area = Rect::new(0, 0, 40, 30);
        // 初回呼び出しでprevスナップショットを確定させておく。
        game.detect_transitions(area);
        assert!(!game.effects.borrow().is_running(), "変化が無ければ演出は起きないはず");

        game.state.light_hit_count += 1;
        game.detect_transitions(area);
        assert!(
            game.effects.borrow().is_running(),
            "light_hit_count の増加でdetect_transitionsが演出を積むはず"
        );
    }

    #[test]
    fn detect_transitions_does_not_flash_when_wave_decreases() {
        // waveは夜番終了→start_vigilで1に戻る (breach_count等と違って
        // HUD表示のためにリセットが必要)。`!=` で比較すると、この減少も
        // 「波が変わった」と誤検知して無関係な進行演出が誤発火してしまう。
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        game.state.wave = 5;
        // detect_transitions経由だと1→5の増加そのもので演出を積んでしまうため、
        // 演出を発火させずにprevスナップショットだけ5に合わせる。
        game.prev.set(PrevSnapshot::capture(&game.state));
        let area = Rect::new(0, 0, 40, 30);

        game.state.wave = 1; // 夜番の再スタート等でwaveが減った状況を模す
        game.detect_transitions(area);
        assert!(
            !game.effects.borrow().is_running(),
            "waveが減った時に進行演出が誤発火してはいけない"
        );
    }

    #[test]
    fn render_does_not_panic_across_phases() {
        // `Game::render` (トレイトメソッド) は内部で `time::now_ms()` を
        // 呼ぶが、これは web_sys 経由のため non-wasm ネイティブテストでは
        // panic する (他ゲームのmod.rsテストも同じ理由でトレイト経由の
        // render は呼ばず、`render::render` を直接叩く)。ここでは
        // tick→render のロジック的な連なりだけを検証する。
        use ratzilla::ratatui::backend::TestBackend;
        use ratzilla::ratatui::Terminal;

        let mut game = EverlightGame::new();
        let click_state = Rc::new(RefCell::new(ClickState::new()));
        let mut terminal = Terminal::new(TestBackend::new(40, 30)).unwrap();
        terminal.draw(|f| render::render(&game.state, f, f.area(), &click_state)).unwrap();

        game.tick(1);
        logic::start_vigil(&mut game.state);
        game.tick(80);
        terminal.draw(|f| render::render(&game.state, f, f.area(), &click_state)).unwrap();
    }

    #[test]
    fn rank_up_click_is_a_noop_beyond_max_unlocked_rank() {
        let mut game = EverlightGame::new();
        assert_eq!(game.state.camp.max_unlocked_rank, 1);
        assert!(game.handle_input(&click(CAMP_RANK_UP)));
        assert_eq!(game.state.camp.selected_rank, 1, "未解放ランクへは進めないはず");
    }

    #[test]
    fn rank_up_then_down_click_moves_within_unlocked_range() {
        let mut game = EverlightGame::new();
        game.state.camp.max_unlocked_rank = 3;
        assert!(game.handle_input(&click(CAMP_RANK_UP)));
        assert_eq!(game.state.camp.selected_rank, 2);
        assert!(game.handle_input(&click(CAMP_RANK_UP)));
        assert_eq!(game.state.camp.selected_rank, 3);
        assert!(game.handle_input(&click(CAMP_RANK_UP)), "上限を超える操作もno-opとして消費されるはず");
        assert_eq!(game.state.camp.selected_rank, 3);
        assert!(game.handle_input(&click(CAMP_RANK_DOWN)));
        assert_eq!(game.state.camp.selected_rank, 2);
    }

    #[test]
    fn changing_rank_flushes_save_immediately_instead_of_waiting_for_autosave() {
        // ランク選択を変えた直後にリロードされても選択が第1夜へ戻らない
        // よう、購入と同様に即座に保存されるはず。
        let mut game = EverlightGame::new();
        game.state.camp.max_unlocked_rank = 2;
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;

        assert!(game.handle_input(&click(CAMP_RANK_UP)));

        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL,
            "ランク変更時にflush_saveが呼ばれてsave_countdownがリセットされるはず"
        );
    }

    #[test]
    fn no_op_rank_change_does_not_flush_save() {
        // 上限/下限での no-op 操作まで毎回保存するのは無駄なので、実際に
        // 値が変わった時だけ flush_save が走ることを確認する。
        let mut game = EverlightGame::new();
        assert_eq!(game.state.camp.max_unlocked_rank, 1);
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;

        assert!(game.handle_input(&click(CAMP_RANK_UP)));

        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL + 1000,
            "変化が無ければflush_saveは呼ばれないはず"
        );
    }

    #[test]
    fn tab_click_switches_the_active_camp_tab() {
        let mut game = EverlightGame::new();
        assert_eq!(game.state.camp_tab, state::CampTab::Prepare);
        assert!(game.handle_input(&click(CAMP_TAB_WEAPONS)));
        assert_eq!(game.state.camp_tab, state::CampTab::Weapons);
        assert!(game.handle_input(&click(CAMP_TAB_UPGRADES)));
        assert_eq!(game.state.camp_tab, state::CampTab::Upgrades);
        assert!(game.handle_input(&click(CAMP_TAB_STATS)));
        assert_eq!(game.state.camp_tab, state::CampTab::Stats);
        assert!(game.handle_input(&click(CAMP_TAB_PREPARE)));
        assert_eq!(game.state.camp_tab, state::CampTab::Prepare);
    }

    #[test]
    fn switching_to_a_different_camp_tab_resets_scroll_to_top() {
        // タブごとに内容の長さが違うため、前のタブで深くスクロールした
        // ままだと切替直後に中途半端な位置が表示されてしまう。
        let mut game = EverlightGame::new();
        game.state.camp_scroll.set(5);
        assert!(game.handle_input(&click(CAMP_TAB_WEAPONS)));
        assert_eq!(game.state.camp_scroll.get(), 0);
    }

    #[test]
    fn clicking_the_already_active_camp_tab_does_not_reset_scroll() {
        // 既に開いているタブを再タップしただけでスクロールが吹き飛ぶと、
        // 誤タップのたびに読んでいた位置を見失ってしまう。
        let mut game = EverlightGame::new();
        game.state.camp_scroll.set(5);
        assert!(game.handle_input(&click(CAMP_TAB_PREPARE)), "既にPrepareタブがアクティブな状態でのタップ");
        assert_eq!(game.state.camp_scroll.get(), 5, "同じタブの再選択ではスクロール位置を保つはず");
    }

    #[test]
    fn dawn_flushes_save_immediately_without_waiting_for_autosave() {
        // Dawnは夜番の途中で起きる (vigil→camp遷移を伴わない) ため、
        // 既存のvigil終了パスとは別に即時保存が必要。
        let mut game = EverlightGame::new();
        logic::start_vigil(&mut game.state);
        // `tick()` は毎回 `update_wave` で `elapsed_ticks` から wave を
        // 再計算し直すため、wave フィールドを直接上書きしても次の
        // `tick()` で巻き戻ってしまう。マイルストーン波に自然に入る
        // よう elapsed_ticks 側を調整する。
        let milestone = logic::milestone_wave(game.state.rank);
        game.state.elapsed_ticks = (milestone as u64 - 1) * state::WAVE_DURATION_TICKS as u64;

        // マイルストーン波に入ると最終ボスが自然に湧く。Dawn判定はwaveの
        // 一致ではなく湧いた個体のid (`state.milestone_boss_id`) で行うため、
        // 実際に湧かせてからそのidの個体を倒す形でテストする。
        game.tick(1);
        let boss_id = game.state.milestone_boss_id.expect("マイルストーン波に入れば最終ボスが湧くはず");
        for e in game.state.enemies.iter_mut() {
            if e.id == boss_id {
                e.hp = 0;
            }
        }
        game.save_countdown = save::AUTOSAVE_INTERVAL + 1000;

        game.tick(1);

        assert_eq!(game.state.camp.max_unlocked_rank, 2, "Dawnで次のランクが解放されるはず");
        assert_eq!(
            game.save_countdown,
            save::AUTOSAVE_INTERVAL,
            "Dawn達成時にflush_saveが呼ばれてsave_countdownがリセットされるはず"
        );
    }
}
