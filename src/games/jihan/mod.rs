//! 自販機 — 閉まらない店の棚を並べ、町に台を増やしていく放置経営。

mod art;
#[cfg(test)]
mod clerk;
mod codec;
pub mod goods;
pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;

use std::cell::RefCell;
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use crate::games::kit::away::Clock;
use crate::games::kit::{self, store, Stepper, Touch, SECOND};
use crate::games::{Game, GameChoice};
use crate::input::{ClickScope, ClickState, InputEvent};
use crate::{dot_field, pointer, sound, BACK_TO_MENU};
use logic::{Buy, State, View};

pub const TO_TOWN: u16 = 1;
pub const BUY_GOOD: u16 = 2;
pub const BUY_SITE: u16 = 3;
pub const BUY_TRUCK: u16 = 4;
/// 場所の画面で、そこに出している物を買う。
pub const BUY_HERE: u16 = 5;
pub const MOVE_ON: u16 = 6;

const SAVE_KEY: &str = "jihan_save_v1";
/// これより短い途切れは留守とみなさない (秒)。店は閉まらないので、タブを
/// 少し離れただけのぶんも売る。
const MIN_GAP: f64 = 3.0;
/// 町をゆずるボタンを、押し直しとして受け付ける長さ (ステップ)。
const ARMED: u32 = 4 * SECOND;
/// 1度目の押しがそのまま2度目に数えられないよう、受け付けを待つ長さ。
const ARMING: u32 = 40;
/// 押す物が替わった直後、同じ指の2度押しで別の物を買わないための間。
const SETTLE: u32 = 30;

#[cfg(target_arch = "wasm32")]
pub fn delete_save() {
    store::remove(SAVE_KEY);
}

pub struct JihanGame {
    state: State,
    clock: Clock,
    stepper: Stepper,
    /// 押す物が替わった時刻 (`State::clock`)。
    turned: Option<u32>,
}

impl Default for JihanGame {
    fn default() -> Self {
        Self::new()
    }
}

impl JihanGame {
    pub fn new() -> Self {
        let (state, clock) = store::load(SAVE_KEY, codec::decode).unwrap_or_else(|| (State::new(kit::seed()), Clock::default()));
        let mut game = Self { state, clock, stepper: Stepper::default(), turned: None };
        game.catch_up();
        game
    }

    /// 閉じていた間や、裏に回っていた間の店を回す。
    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap(MIN_GAP) {
            let view = self.state.view;
            self.state.away(gap);
            if self.state.view != view {
                self.turned = Some(self.state.clock);
            }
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

    fn buy(&mut self, what: Option<Buy>) -> bool {
        let Some(what) = what else { return false };
        let done = self.state.buy(what);
        if let (true, Buy::Site(p)) = (done, what) {
            self.state.go(View::At(p));
        }
        done
    }

    fn move_on(&mut self) -> bool {
        if !self.state.complete() || self.state.just_bought() || self.state.leaving > ARMED - ARMING {
            return false;
        }
        if self.state.leaving == 0 {
            self.state.leaving = ARMED;
            return true;
        }
        self.state.move_on()
    }

    fn act(&mut self, action_id: u16) {
        let settling = self.turned.is_some_and(|t| self.state.clock.wrapping_sub(t) < SETTLE);
        if settling && matches!(action_id, BUY_GOOD | BUY_SITE | BUY_TRUCK | BUY_HERE | MOVE_ON) {
            return;
        }
        let view = self.state.view;
        let [good, site, truck] = self.state.next_buys();
        let done = match action_id {
            TO_TOWN => {
                self.state.go(View::Town);
                Some(sound::CLICK)
            }
            BUY_GOOD => self.buy(good).then_some(sound::ENHANCE),
            BUY_SITE => self.buy(site).then_some(sound::ENHANCE),
            BUY_TRUCK => self.buy(truck).then_some(sound::ENHANCE),
            BUY_HERE => {
                let offer = if let View::At(p) = self.state.view { self.state.offer(p) } else { None };
                self.buy(offer).then_some(sound::ENHANCE)
            }
            MOVE_ON => self.move_on().then_some(sound::SELECT),
            _ => return,
        };
        if self.state.view != view || (action_id == BUY_HERE && done.is_some()) {
            self.turned = Some(self.state.clock);
        }
        sound::play(done.unwrap_or(sound::ERROR));
        self.save();
    }

    fn key(&mut self, key: char) -> bool {
        let town = self.state.view == View::Town;
        self.act(match key {
            // 町をゆずる2度目は別のキーにする。押しっぱなしでは進まない。
            '1' if town && self.state.complete() && self.state.leaving == 0 => MOVE_ON,
            '2' if town && self.state.leaving > 0 => MOVE_ON,
            '1' if town => BUY_GOOD,
            '2' if town => BUY_SITE,
            '3' if town => BUY_TRUCK,
            '0' => TO_TOWN,
            '1' => BUY_HERE,
            _ => return false,
        });
        true
    }

    fn save(&self) {
        if let Some(json) = codec::encode(&self.state, self.clock) {
            store::save(SAVE_KEY, &json);
        }
    }
}

impl Game for JihanGame {
    fn choice(&self) -> GameChoice {
        GameChoice::Jihan
    }

    fn handle_input(&mut self, event: &InputEvent) -> bool {
        match event {
            InputEvent::Click(ClickScope::Game(GameChoice::Jihan), id) if *id != BACK_TO_MENU => self.act(*id),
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

    fn draw(game: &JihanGame, w: u16, h: u16) -> String {
        let cs = Rc::new(RefCell::new(ClickState::new()));
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| game.render(f, f.area(), &cs)).unwrap();
        crate::tui_inspect::buffer_text(t.backend().buffer())
    }

    fn run(game: &mut JihanGame, steps: u32) {
        (0..steps).for_each(|_| game.step(Touch::default()));
    }

    /// 台も缶も軽トラも、全部そろった町。
    fn finished() -> JihanGame {
        let mut game = JihanGame::new();
        game.state.money = u64::MAX / 2;
        while let Some(b) = game.state.next_buys().into_iter().flatten().next() {
            game.state.buy(b);
        }
        game
    }

    #[test]
    fn every_screen_draws_at_any_size() {
        let mut fresh = JihanGame::new();
        run(&mut fresh, 120);
        let mut back = JihanGame::new();
        back.state.put(0, 0, 0);
        back.state.away(8.0 * 3_600.0);
        let mut unowned = JihanGame::new();
        unowned.state.go(View::At(1));
        let mut town = finished();
        clerk::work(&mut town.state, 1);
        run(&mut town, 600);
        for (w, h) in [(33, 30), (33, 38), (30, 24), (65, 47), (122, 41), (163, 49), (24, 13), (20, 10), (8, 7), (4, 2), (0, 0)] {
            for game in [&fresh, &back, &unowned, &town] {
                draw(game, w, h);
            }
        }
        assert!(draw(&fresh, 33, 30).contains("缶を棚へ"));
        assert!(draw(&back, 33, 30).contains("8時間で"));
        assert!(draw(&unowned, 33, 30).contains("学校"));
        assert!(draw(&town, 33, 30).contains("次の町へ"));
    }

    #[test]
    fn handing_the_town_over_takes_two_presses() {
        let mut game = finished();
        run(&mut game, 5);
        game.state.bought_now();
        (0..3).for_each(|_| game.act(MOVE_ON));
        assert_eq!(game.state.leaving, 0, "買った勢いの連打では構えもしない");
        run(&mut game, 70);
        (0..3).for_each(|_| game.act(MOVE_ON));
        assert_eq!(game.state.town, 0, "連打では出発しない");
        run(&mut game, 60);
        game.act(MOVE_ON);
        assert_eq!((game.state.town, game.state.owned()), (1, 1));
    }

    #[test]
    fn holding_a_key_never_gives_the_town_away() {
        let mut game = finished();
        game.state.go(View::Town);
        for _ in 0..600 {
            game.key('1');
            game.step(Touch::default());
        }
        assert_eq!(game.state.town, 0);
        run(&mut game, 300);
        assert_eq!(game.state.leaving, 0, "ほうっておくと構えは解ける");
        game.key('1');
        run(&mut game, 60);
        game.key('2');
        assert_eq!(game.state.town, 1);
    }

    #[test]
    fn a_double_tap_across_screens_buys_nothing() {
        let mut game = JihanGame::new();
        game.state.money = u64::MAX / 2;
        let known = game.state.known;
        game.act(TO_TOWN);
        game.act(BUY_GOOD);
        assert_eq!(game.state.known, known);
        run(&mut game, 40);
        game.act(BUY_SITE);
        game.act(BUY_HERE);
        assert_eq!((game.state.known, game.state.owned()), (known, 2));
        run(&mut game, 40);
        game.state.go(View::At(2));
        game.act(BUY_HERE);
        game.act(BUY_HERE);
        assert_eq!((game.state.known, game.state.owned()), (known, 3), "台を買ったボタンが次の缶に替わっても買わない");
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_jihan() {
        let mut game = JihanGame::new();
        eprintln!("{}\n", draw(&game, 33, 34));
        game.state.go(View::Town);
        eprintln!("{}\n", draw(&game, 33, 34));
    }
}
