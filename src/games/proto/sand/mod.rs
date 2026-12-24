//! 砂 — 試作。同じ色の砂を、左の壁から右の壁までつなぐ。

pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use logic::State;

pub const SAVE_KEY: &str = "proto_sand";
pub const RESTART: u16 = ACTION_BASE;

pub struct Sand {
    pub state: State,
}

impl Sand {
    pub fn open(seed: u32) -> Self {
        let best = store::load(SAVE_KEY).and_then(|s| s.parse().ok()).unwrap_or(0);
        Self { state: State::new(seed, best) }
    }
}

impl Proto for Sand {
    fn step(&mut self, touch: Touch) {
        let best = self.state.best;
        self.state.step(touch);
        if best != self.state.best {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        if action_id == RESTART && self.state.over.is_some() {
            self.state.restart();
        }
    }

    fn key(&mut self, key: char) {
        match key {
            'h' => self.state.nudge(-5.0),
            'l' => self.state.nudge(5.0),
            ' ' if self.state.over.is_some() => self.state.restart(),
            ' ' => {
                self.state.drop_ball();
            }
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
