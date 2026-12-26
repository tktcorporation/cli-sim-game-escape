//! 自販機 — 1日5分の放置経営の試作。閉まらない店の棚を並べ、町に台を増やす。

pub(super) mod art;
pub mod clerk;
mod codec;
pub mod goods;
pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use super::away::{self, Clock};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::{Buy, State, View};

pub const SAVE_KEY: &str = "proto_jihan_live";
/// 読まないセーブの鍵。消す時だけ使う。
#[cfg(target_arch = "wasm32")]
pub const OLD_SAVE_KEY: &str = "proto_jihan";

pub const TO_TOWN: u16 = ACTION_BASE;
pub const BUY_GOOD: u16 = ACTION_BASE + 1;
pub const BUY_SITE: u16 = ACTION_BASE + 2;
pub const BUY_TRUCK: u16 = ACTION_BASE + 3;
/// 場所の画面で、そこに出している物を買う。
pub const BUY_HERE: u16 = ACTION_BASE + 4;
pub const MOVE_ON: u16 = ACTION_BASE + 5;
pub const SKIP: u16 = ACTION_BASE + 20;

/// 「時間を進める」の長さ (秒)。最後の1つだけは、代わりの店番が手を入れながら進む。
const SKIPS: [f64; 2] = [8.0 * away::HOUR, 72.0 * away::HOUR];
/// 町をゆずるボタンを、押し直しとして受け付ける長さ。
const ARMED: u32 = 240;
/// 1度目の押しがそのまま2度目に数えられないよう、受け付けを待つ長さ。
const ARMING: u32 = 40;
/// 押す物が替わった直後、同じ指の2度押しで別の物を買わないための間。
const SETTLE: u32 = 30;
/// 留守を調べる間隔 (ステップ)。
const LOOK: u32 = 30;

pub struct Jihan {
    pub state: State,
    clock: Clock,
    /// 押す物が替わった時刻 (`State::clock`)。
    turned: Option<u32>,
}

impl Jihan {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| codec::decode(&j)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        let mut game = Self { state, clock, turned: None };
        game.catch_up();
        game
    }

    /// 閉じていた間や、裏に回っていた間の店を回す。
    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap() {
            self.state.away(gap);
            self.save();
        }
    }

    fn skip(&mut self, which: usize) -> bool {
        if which == SKIPS.len() {
            // そろうのを待たずに、次の町を見る。
            let mut next = State::settle(self.state.seed, self.state.town + 1);
            next.lucky = self.state.lucky;
            next.size.set(self.state.size.get());
            self.state = next;
            return true;
        }
        let Some(&secs) = SKIPS.get(which) else { return false };
        self.clock.skip(secs);
        if which + 1 == SKIPS.len() {
            clerk::work(&mut self.state, (secs / (24.0 * away::HOUR)) as u32);
        } else {
            self.state.away(secs);
        }
        true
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
}

impl Proto for Jihan {
    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(LOOK) {
            self.catch_up();
        }
        self.state.step(touch);
        if touch.released || self.state.clock.is_multiple_of(300) {
            self.save();
        }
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
            id if id >= SKIP => self.skip((id - SKIP) as usize).then_some(sound::SELECT),
            _ => None,
        };
        if self.state.view != view || (action_id == BUY_HERE && done.is_some()) {
            self.turned = Some(self.state.clock);
        }
        sound::play(done.unwrap_or(sound::ERROR));
        self.save();
    }

    fn key(&mut self, key: char) {
        let town = self.state.view == View::Town;
        match key {
            '1' if town && self.state.complete() && self.state.leaving == 0 => self.act(MOVE_ON),
            '2' if town && self.state.leaving > 0 => self.act(MOVE_ON),
            '1' if town => self.act(BUY_GOOD),
            '2' if town => self.act(BUY_SITE),
            '3' if town => self.act(BUY_TRUCK),
            '0' => self.act(TO_TOWN),
            '1' => self.act(BUY_HERE),
            '7'..='9' => self.act(SKIP + key as u16 - '7' as u16),
            _ => {}
        }
    }

    fn save(&self) {
        if let Some(json) = codec::encode(&self.state, self.clock) {
            store::save(SAVE_KEY, &json);
        }
    }

    fn render(&self, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
        render::render(&self.state, f, area, cs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_time_skip_earns_and_the_long_one_grows_the_town() {
        let mut game = Jihan { state: State::new(4), clock: Clock::default(), turned: None };
        game.step(Touch::default());
        game.state.put(0, 0, 0);
        for which in 0..2 {
            let before = (game.state.time, game.state.owned());
            game.act(SKIP + which);
            assert!(game.state.time - before.0 >= SKIPS[which as usize] - 1.0);
            assert!(game.state.haul.is_some());
        }
        assert!(game.state.owned() >= 2);
        game.act(SKIP + 2);
        assert_eq!((game.state.town, game.state.owned()), (1, 1));
    }

    #[test]
    fn handing_the_town_over_takes_two_presses() {
        let mut game = Jihan { state: State::new(4), clock: Clock::default(), turned: None };
        game.state.money = u64::MAX / 2;
        while let Some(b) = game.state.next_buys().into_iter().flatten().next() {
            game.state.buy(b);
        }
        let wait = |game: &mut Jihan, steps: u32| (0..steps).for_each(|_| game.step(Touch::default()));
        wait(&mut game, 5);
        game.state.bought_now();
        (0..3).for_each(|_| game.act(MOVE_ON));
        assert_eq!(game.state.leaving, 0, "買った勢いの連打では構えもしない");
        wait(&mut game, 70);
        (0..3).for_each(|_| game.act(MOVE_ON));
        assert_eq!(game.state.town, 0, "連打では出発しない");
        wait(&mut game, 60);
        game.act(MOVE_ON);
        assert_eq!((game.state.town, game.state.owned()), (1, 1));
    }
}
