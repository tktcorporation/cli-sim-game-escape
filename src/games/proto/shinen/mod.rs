//! 深淵潜行 — 引き返す深さと持ち物を決めて、何度でも海へ潜らせる放置の試作。

mod codec;
pub mod deep;
pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;
mod sprite;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use super::away::{self, Clock};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use deep::Gear;
use logic::{Buy, State, SLOTS};

pub const SAVE_KEY: &str = "proto_shinen";

pub const BUY: u16 = ACTION_BASE;
pub const PACK: u16 = ACTION_BASE + 10;
pub const SKIP: u16 = ACTION_BASE + 20;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 留守を調べる間隔 (ステップ)。
const LOOK: u32 = 30;

/// 買える物。左の3つは支度の枠。
pub const SHOP: [Buy; SLOTS + 1] = [Buy::Slot(0), Buy::Slot(1), Buy::Slot(2), Buy::Body];

pub struct Shinen {
    pub state: State,
    clock: Clock,
}

impl Shinen {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| codec::decode(&j)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        let mut game = Self { state, clock };
        game.catch_up();
        game
    }

    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap() {
            self.state.away(gap);
            self.save();
        }
    }
}

impl Proto for Shinen {
    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(LOOK) {
            self.catch_up();
        }
        self.state.step(touch);
        if self.state.clock.is_multiple_of(300) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        let done = match action_id {
            id if id >= SKIP => SKIPS.get((id - SKIP) as usize).map(|&secs| {
                self.clock.skip(secs);
                self.state.away(secs);
                sound::SELECT
            }),
            id if id >= PACK => Gear::ALL.get((id - PACK) as usize).filter(|&&g| self.state.pack(g)).map(|_| sound::SELECT),
            id => SHOP.get(id.wrapping_sub(BUY) as usize).filter(|&&b| self.state.buy(b)).map(|_| sound::ENHANCE),
        };
        sound::play(done.unwrap_or(sound::ERROR));
        self.save();
    }

    fn key(&mut self, key: char) {
        match key {
            '1'..='4' => self.act(BUY + key as u16 - '1' as u16),
            'a'..='f' => self.act(PACK + key as u16 - 'a' as u16),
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
