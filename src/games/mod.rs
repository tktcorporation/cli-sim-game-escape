//! Game trait and game selection logic.

pub mod abyss;
pub mod cookie;
pub mod everlight;
pub mod jihan;
mod kit;
pub mod metropolis;
pub mod mogura;
pub mod pachinko;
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
    /// (0.0..1.0), right before `render`. Games that follow the finger or draw
    /// smooth motion split each tick with it; logic elsewhere stays at
    /// 10 ticks/sec. No-op by default.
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
/// セーブの localStorage キーは各ゲームの `save.rs` が持つ。`loopmarch_save`・
/// `expedition_save_v1`・`starringe_save` は、もう読まないデータがブラウザに
/// 残っているキーなので、使い回さない。
#[derive(Clone, Debug, PartialEq)]
pub enum GameChoice {
    Cookie,
    Abyss,
    Metropolis,
    Everlight,
    /// 星環 — 環の砲台で、真ん中の星を芯まで削って割っていく放置ゲーム
    StarRing,
    /// 玉響 — 釘を読んで台を選び、玉の行方に祈るパチンコ
    Pachinko,
    /// もぐら — 線を引いて出かけると、その通りに掘り進んでいる放置採掘
    Mogura,
    /// 自販機 — 閉まらない店の棚を並べ、町に台を増やしていく放置経営
    Jihan,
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
        GameChoice::Mogura => Box::new(mogura::MoguraGame::new()),
        GameChoice::Jihan => Box::new(jihan::JihanGame::new()),
    }
}
