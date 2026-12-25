//! もぐら — 線を引いて出かけると、もぐらがその通りに掘り進んでいる放置採掘。

mod codec;
pub mod logic;
pub mod relics;
pub mod render;
#[cfg(test)]
mod simulator;
pub mod world;

use std::cell::RefCell;
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::text::Line;
use ratzilla::ratatui::Frame;

use crate::games::{Game, GameChoice};
use crate::input::{ClickScope, ClickState, InputEvent};
use crate::games::kit::away::Clock;
use crate::games::kit::{self, store, ui, Stepper, Touch, SECOND};
use crate::{dot_field, pointer, sound, BACK_TO_MENU};
use logic::{State, Tool};

pub const BUY: u16 = 1;
pub const COLLECT: u16 = 10;
pub const CLIMB: u16 = 11;

const SAVE_KEY: &str = "mogura_save_v1";
/// これより短い途切れは留守とみなさない (秒)。
const MIN_GAP: f64 = 20.0;

#[cfg(target_arch = "wasm32")]
pub fn delete_save() {
    store::remove(SAVE_KEY);
}

pub struct MoguraGame {
    state: State,
    clock: Clock,
    stepper: Stepper,
}

impl Default for MoguraGame {
    fn default() -> Self {
        Self::new()
    }
}

impl MoguraGame {
    pub fn new() -> Self {
        let (state, clock) = store::load(SAVE_KEY, codec::decode).unwrap_or_else(|| (State::new(kit::seed()), Clock::default()));
        Self { state, clock, stepper: Stepper::default() }
    }

    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(SECOND) {
            if let Some(gap) = self.clock.gap(MIN_GAP) {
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
        if let Some(json) = codec::encode(&self.state, self.clock) {
            store::save(SAVE_KEY, &json);
        }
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
        self.stepper.tick(delta_ticks);
    }

    fn set_frame_alpha(&mut self, alpha: f64) {
        for touch in self.stepper.steps(alpha) {
            self.step(touch);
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
