//! Game trait and game selection logic.

pub mod abyss;
pub mod cookie;
pub mod everlight;
pub mod metropolis;
pub mod pachinko;
pub mod proto;
pub mod starringe;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use crate::input::{ClickState, InputEvent};

/// Trait that all games implement.
pub trait Game {
    /// Identify which game this is.  Used by the dispatcher to validate
    /// `ClickScope::Game(_)` events match the currently active game.
    fn choice(&self) -> GameChoice;

    /// Handle an input event. Returns true if the event was consumed.
    fn handle_input(&mut self, event: &InputEvent) -> bool;

    /// Advance game logic by `delta_ticks` discrete ticks.
    fn tick(&mut self, delta_ticks: u32);

    /// Tell the game how far the clock is between the last tick and the next
    /// (0.0..1.0), right before `render`. Real-time games use it to draw
    /// positions between two ticks so motion looks smooth at 60fps while
    /// logic stays at 10 ticks/sec. No-op by default.
    fn set_frame_alpha(&mut self, _alpha: f64) {}

    /// Called once, right before the player leaves this game back to the
    /// main menu. Games that only autosave on a timer/event would otherwise
    /// lose progress made since the last save if the player quits early;
    /// override this to flush a save. No-op by default.
    fn on_leave(&mut self) {}

    /// Render the game into the given area.
    fn render(&self, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>);
}

/// Which game the player has selected (or is choosing).
///
/// セーブの localStorage キーは各ゲームの `save.rs` が持つ。`loopmarch_save` と
/// `expedition_save_v1` は収録を外したゲームのデータがブラウザに残っている
/// キーなので、別のゲームに使い回さない。
#[derive(Clone, Debug, PartialEq)]
pub enum GameChoice {
    Cookie,
    Abyss,
    Metropolis,
    Everlight,
    /// 星環 — 迫る鉱石を公転砲台で砕く放置ゲーム
    StarRing,
    /// 玉響 — 釘を読んで台を選び、玉の行方に祈るパチンコ
    Pachinko,
    /// 試作 — 触って比べるための3本 (掘る / 砂 / 花火)
    Proto,
}

/// Top-level application state.
pub enum AppState {
    /// Showing game selection menu.
    Menu {
        /// Vertical scroll offset (in visual rows) for the game list,
        /// so it stays usable when more games exist than fit on screen.
        scroll: u16,
        /// 0-based index of the currently highlighted game card.
        /// Arrow keys move it; Enter/Space (= A button) launches.
        selected: u8,
    },
    /// Showing settings screen (data reset).
    /// `confirm_reset` is `Some(game)` when a confirmation dialog is shown.
    Settings {
        confirm_reset: Option<GameChoice>,
        /// リセット項目一覧のスクロール位置。`Cell` で持つのは、描画側
        /// (`&self` 相当の借用) がクランプ済みの値を書き戻せるようにするため。
        scroll: Cell<u16>,
    },
    /// Playing a game.
    Playing {
        game: Box<dyn Game>,
    },
}

/// Create a game instance from a choice.
pub fn create_game(choice: &GameChoice) -> Box<dyn Game> {
    match choice {
        GameChoice::Cookie => Box::new(cookie::CookieGame::new()),
        GameChoice::Abyss => Box::new(abyss::AbyssGame::new()),
        GameChoice::Metropolis => Box::new(metropolis::MetropolisGame::new()),
        GameChoice::Everlight => Box::new(everlight::EverlightGame::new()),
        GameChoice::StarRing => Box::new(starringe::StarRingGame::new()),
        GameChoice::Pachinko => Box::new(pachinko::PachinkoGame::new()),
        GameChoice::Proto => Box::new(proto::ProtoGame::new()),
    }
}
