//! 花火 — 試作。1つの玉に火をつけ、連鎖で空を埋める。

pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::{Phase, State};

pub const SAVE_KEY: &str = "proto_hanabi";
pub const CHOOSE: u16 = ACTION_BASE;
pub const RESTART: u16 = ACTION_BASE + 10;

pub struct Hanabi {
    pub state: State,
}

impl Hanabi {
    pub fn open(seed: u32) -> Self {
        let best = store::load(SAVE_KEY).and_then(|s| s.parse().ok()).unwrap_or(0);
        Self { state: State::new(seed, best) }
    }
}

impl Proto for Hanabi {
    fn step(&mut self, touch: Touch) {
        let best = self.state.best;
        self.state.step(touch);
        if best != self.state.best {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        if action_id == RESTART {
            if matches!(self.state.phase, Phase::Over(_)) {
                self.state.restart();
            }
        } else if let Some(i) = action_id.checked_sub(CHOOSE) {
            if self.state.choose(i as usize) {
                sound::play(sound::PURCHASE);
            }
        }
    }

    fn key(&mut self, key: char) {
        match key {
            '1'..='3' => self.act(CHOOSE + key as u16 - '1' as u16),
            ' ' => self.act(RESTART),
            _ => {}
        }
    }

    fn save(&self) {
        store::save(SAVE_KEY, &self.state.best.to_string());
    }

    fn render(&self, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect> {
        render::render(&self.state, f, area, cs)
    }
}
