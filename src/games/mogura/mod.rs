//! もぐら — 線を引いて出かけると、もぐらがその通りに掘り進んでいる放置採掘。
//!
//! 指を滑らせて線を引くので、位置は `crate::pointer` から毎フレーム読む。
//! 10 ticks/sec のままでは指への追従が遅れるため、同じ時計を `STEPS_PER_TICK`
//! に刻んだ固定ステップで進める。刻みは一定なので、シミュレーターも同じ結果になる。

mod away;
#[cfg(any(target_arch = "wasm32", test))]
mod codec;
pub mod logic;
pub mod relics;
pub mod render;
pub mod save;
#[cfg(test)]
mod simulator;
mod ui;
pub mod world;

use std::cell::RefCell;
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::games::{Game, GameChoice};
use crate::input::{ClickScope, ClickState, InputEvent};
use crate::pointer::{self, Pointer};
use crate::{dot_field, sound, BACK_TO_MENU};
use away::Clock;
use logic::{State, Tool};

pub const BUY: u16 = 1;
pub const COLLECT: u16 = 10;
pub const CLIMB: u16 = 11;

/// 1 tick (100ms) をいくつに刻むか。60ステップ/秒になる。
const STEPS_PER_TICK: u32 = 6;
/// 1フレームで追いつく上限。止まっていたタブに戻った時、一気に進めない。
/// 止まっていた間のぶんは、留守として `State::leave` がまとめて進める。
const MAX_STEPS_PER_FRAME: u64 = 30;
const SECOND: u32 = 60;

/// 1ステップぶんの入力。位置は操作を受け付ける面の中の割合 (0..1)。
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
}

pub struct MoguraGame {
    state: State,
    clock: Clock,
    ticks: u64,
    steps_done: u64,
    seen: Pointer,
}

impl Default for MoguraGame {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "wasm32")]
fn seed() -> u32 {
    (js_sys::Math::random() * u32::MAX as f64) as u32
}

#[cfg(not(target_arch = "wasm32"))]
fn seed() -> u32 {
    7
}

impl MoguraGame {
    pub fn new() -> Self {
        let (state, clock) = save::load().unwrap_or_else(|| (State::new(seed()), Clock::default()));
        Self { state, clock, ticks: 0, steps_done: 0, seen: pointer::poll() }
    }

    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(SECOND) {
            if let Some(gap) = self.clock.gap() {
                self.state.leave(gap);
                self.save();
            }
        }
        self.state.step(touch);
        if std::mem::take(&mut self.state.dirty) || self.state.clock.is_multiple_of(10 * SECOND) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        match action_id {
            COLLECT => {
                self.state.collect();
            }
            CLIMB => {
                self.state.climb();
            }
            id => {
                let Some(&tool) = id.checked_sub(BUY).and_then(|i| Tool::ALL.get(i as usize)) else { return };
                let bought = self.state.buy(tool);
                sound::play(if bought { sound::PURCHASE } else { sound::ERROR });
            }
        }
        self.save();
    }

    fn save(&self) {
        save::save(&self.state, self.clock);
    }
}

impl Game for MoguraGame {
    fn choice(&self) -> GameChoice {
        GameChoice::Mogura
    }

    fn handle_input(&mut self, event: &InputEvent) -> bool {
        match event {
            InputEvent::Click(ClickScope::Game(GameChoice::Mogura), id) if *id != BACK_TO_MENU => self.act(*id),
            InputEvent::Key(' ') => self.act(COLLECT),
            InputEvent::Key(c @ '1'..='3') => self.act(BUY + *c as u16 - '1' as u16),
            InputEvent::Key('j') => self.state.scroll(24.0),
            InputEvent::Key('k') => self.state.scroll(-24.0),
            // こすり面と棚からの「戻る」は、地面へ戻るだけ。
            InputEvent::Key('q') | InputEvent::Click(_, BACK_TO_MENU) if self.state.desk.is_some() => self.state.desk = None,
            _ => return false,
        }
        true
    }

    fn tick(&mut self, delta_ticks: u32) {
        self.ticks += delta_ticks as u64;
    }

    /// 時計が進んだぶんだけ固定ステップを回す。押した/離したは最初の1歩だけに渡す。
    fn set_frame_alpha(&mut self, alpha: f64) {
        let target = self.ticks * STEPS_PER_TICK as u64 + (alpha * STEPS_PER_TICK as f64) as u64;
        let steps = target.saturating_sub(self.steps_done).min(MAX_STEPS_PER_FRAME);
        self.steps_done = target.max(self.steps_done);
        if steps == 0 {
            return;
        }
        let now = pointer::poll();
        let mut touch = Touch {
            x: now.x,
            y: now.y,
            down: now.down,
            pressed: now.presses != self.seen.presses,
            released: now.releases != self.seen.releases,
        };
        self.seen = now;
        for _ in 0..steps {
            self.step(touch);
            (touch.pressed, touch.released) = (false, false);
        }
    }

    fn on_leave(&mut self) {
        self.save();
        pointer::capture(None);
        dot_field::hide();
    }

    fn render(&self, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>) {
        if area.width < 24 || area.height < 13 {
            pointer::capture(None);
            dot_field::hide();
            ui::label(f, area, area.height / 2, Line::from(ui::bold("画面を縦にする", ui::TEXT)));
            return;
        }
        pointer::capture(Some(render::render(&self.state, f, area, &mut click_state.borrow_mut())));
    }
}

/// xorshift32。シミュレーターで同じ展開を再現できるよう、種はゲームが持つ。
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    pub fn roll(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0.0 以上 1.0 未満。
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f32) as usize % n.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::{backend::TestBackend, Terminal};

    fn draw(game: &MoguraGame, w: u16, h: u16) -> String {
        let cs = Rc::new(RefCell::new(ClickState::new()));
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| game.render(f, f.area(), &cs)).unwrap();
        crate::tui_inspect::buffer_text(t.backend().buffer())
    }

    #[test]
    fn every_screen_draws_at_any_size() {
        let mut ground = MoguraGame::new();
        for _ in 0..20 {
            ground.tick(1);
            ground.set_frame_alpha(0.0);
        }
        let from = ground.state.nodes.len() - 1;
        ground.state.plan(from, &[(54.0, 150.0)]);
        let mut back = MoguraGame::new();
        back.state.plan(from, &[(54.0, 150.0)]);
        back.state.leave(3600.0);
        let mut rubbing = MoguraGame::new();
        rubbing.state.bag.push(0);
        rubbing.state.open_desk();
        let mut shelf = MoguraGame::new();
        shelf.state.open_desk();
        let mut done = MoguraGame::new();
        done.state.found = [true; 6];
        for (w, h) in [(33, 30), (33, 38), (65, 47), (122, 41), (163, 49), (24, 13), (20, 10), (4, 2)] {
            for game in [&ground, &back, &rubbing, &shelf, &done] {
                draw(game, w, h);
            }
        }
        assert!(draw(&back, 33, 30).contains("受け取る"));
        assert!(draw(&shelf, 33, 30).contains("0 / 24"));
        assert!(draw(&done, 33, 30).contains("次の山へ"));
    }

    #[test]
    fn back_closes_the_shelf_before_leaving_the_game() {
        let mut game = MoguraGame::new();
        game.state.open_desk();
        assert!(game.handle_input(&InputEvent::Key('q')));
        assert!(!game.handle_input(&InputEvent::Key('q')));
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_mogura() {
        let mut game = MoguraGame::new();
        eprintln!("{}\n", draw(&game, 33, 34));
        game.state.open_desk();
        eprintln!("{}\n", draw(&game, 33, 34));
    }
}
