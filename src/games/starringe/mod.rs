//! 星環 — 環の砲台で、真ん中の星を芯まで削って割っていく放置ゲーム。

mod codec;
pub mod logic;
pub mod planet;
pub mod render;
#[cfg(test)]
mod simulator;
pub mod sky;

use std::cell::RefCell;
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use crate::games::kit::away::Clock;
use crate::games::kit::{self, store, Stepper, Touch, SECOND};
use crate::games::{Game, GameChoice};
use crate::input::{ClickScope, ClickState, InputEvent};
use crate::{dot_field, pointer, sound, BACK_TO_MENU};
use logic::{Buy, State};

/// 1〜3 が `BUYS` の並びに対応する。
pub const BUY: u16 = 1;
const BUYS: [Buy; 3] = [Buy::Beam, Buy::Bomb, Buy::Power];

const SAVE_KEY: &str = "starringe_dig_v1";
/// これより短い途切れは留守とみなさない (秒)。砲は止まらないので、タブを
/// 少し離れただけのぶんも削る。
const MIN_GAP: f64 = 3.0;

#[cfg(target_arch = "wasm32")]
pub fn delete_save() {
    store::remove(SAVE_KEY);
}

pub struct StarRingGame {
    state: State,
    clock: Clock,
    stepper: Stepper,
}

impl Default for StarRingGame {
    fn default() -> Self {
        Self::new()
    }
}

impl StarRingGame {
    pub fn new() -> Self {
        let (state, clock) = store::load(SAVE_KEY, codec::decode).unwrap_or_else(|| (State::new(kit::seed()), Clock::default()));
        let mut game = Self { state, clock, stepper: Stepper::default() };
        game.catch_up();
        game
    }

    /// 閉じていた間や、裏に回っていた間のぶんを削る。
    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap(MIN_GAP) {
            self.state.away(gap);
            self.save();
        }
    }

    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(SECOND / 2) {
            self.catch_up();
        }
        self.state.step(touch);
        if touch.released || self.state.clock.is_multiple_of(5 * SECOND) {
            self.save();
        }
    }

    fn buy(&mut self, k: usize) {
        let Some(&what) = BUYS.get(k) else { return };
        sound::play(if self.state.buy(what) { sound::ENHANCE } else { sound::ERROR });
        self.save();
    }

    fn key(&mut self, key: char) -> bool {
        match key {
            '1'..='3' => self.buy(key as usize - '1' as usize),
            '4'..='6' => self.state.pick(key as usize - '4' as usize),
            _ => return false,
        }
        true
    }

    fn save(&self) {
        if let Some(json) = codec::encode(&self.state, self.clock) {
            store::save(SAVE_KEY, &json);
        }
    }
}

impl Game for StarRingGame {
    fn choice(&self) -> GameChoice {
        GameChoice::StarRing
    }

    fn handle_input(&mut self, event: &InputEvent) -> bool {
        match event {
            InputEvent::Click(ClickScope::Game(GameChoice::StarRing), id) if *id != BACK_TO_MENU => self.buy(id.wrapping_sub(BUY) as usize),
            InputEvent::Key(c) => return self.key(*c),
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
        pointer::capture(render::render(&self.state, f, area, &mut click_state.borrow_mut()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::{backend::TestBackend, Terminal};

    fn draw(game: &StarRingGame, w: u16, h: u16) -> (String, Rc<RefCell<ClickState>>) {
        let cs = Rc::new(RefCell::new(ClickState::new()));
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| game.render(f, f.area(), &cs)).unwrap();
        (crate::tui_inspect::buffer_text(t.backend().buffer()), cs)
    }

    fn run(game: &mut StarRingGame, steps: u32) {
        (0..steps).for_each(|_| game.step(Touch::default()));
    }

    #[test]
    fn every_moment_draws_at_any_size() {
        let mut fresh = StarRingGame::new();
        run(&mut fresh, 300);
        let mut back = StarRingGame::new();
        back.state.away(8.0 * 3_600.0);
        let mut late = StarRingGame::new();
        late.state.coins = 1e30;
        (0..60).for_each(|k| late.buy(k % 3));
        late.state.away(72.0 * 3_600.0);
        run(&mut late, 90);
        for (w, h) in [(33, 30), (33, 38), (30, 24), (65, 47), (122, 41), (163, 49), (24, 13), (20, 10), (8, 7), (4, 2), (0, 0)] {
            for game in [&fresh, &back, &late] {
                draw(game, w, h);
            }
        }
        assert!(draw(&fresh, 33, 30).0.contains("押して狙う"));
        assert!(draw(&back, 33, 30).0.contains("8時間ぶり"));
        assert!(draw(&fresh, 80, 12).0.contains("縦に長い画面で"));
    }

    #[test]
    fn the_shop_can_be_used_by_tap_and_by_key() {
        let mut game = StarRingGame::new();
        game.state.coins = 1e6;
        let (_, cs) = draw(&game, 33, 38);
        let bought = |g: &StarRingGame| (g.state.count(logic::Gun::Beam), g.state.count(logic::Gun::Bomb), g.state.power);
        // 3つ並ぶボタンの真ん中の段を、左から順に押す。
        for x in [5, 16, 27] {
            let id = cs.borrow().hit_test(x, 35).expect("ボタンがある");
            game.handle_input(&InputEvent::Click(ClickScope::Game(GameChoice::StarRing), id));
        }
        assert_eq!(bought(&game), (2, 1, 1));
        "123".chars().for_each(|c| assert!(game.handle_input(&InputEvent::Key(c))));
        assert_eq!(bought(&game), (3, 2, 2));
        game.handle_input(&InputEvent::Key('6'));
        assert_eq!(game.state.picked, 2);
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_starringe() {
        let mut game = StarRingGame::new();
        run(&mut game, 600);
        eprintln!("{}\n", draw(&game, 33, 34).0);
        game.state.away(8.0 * 3_600.0);
        eprintln!("{}\n", draw(&game, 33, 34).0);
    }
}
