//! 西へ、コンビニ — 棚を選んで売り、東京から西へ出店する簡単な経営の試作。
//!
//! することは2つだけ。客の欲しがる物を限られた棚へ並べることと、貯まったお金で
//! 店を増やして次の街へ進むこと。売れるのは勝手に進む。

mod art;
mod codec;
pub mod data;
pub mod logic;
pub mod render;
mod show;
#[cfg(test)]
mod simulator;
mod sprite;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use super::away::{self, Clock};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::State;
use show::Show;

pub const SAVE_KEY: &str = "proto_konbini";

pub const BRANCH: u16 = ACTION_BASE;
pub const ADVANCE: u16 = ACTION_BASE + 1;
pub const SKIP: u16 = ACTION_BASE + 20;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, away::HOUR, 8.0 * away::HOUR];
/// 留守を調べる間隔と、保存する間隔 (ステップ)。
const LOOK: u32 = 30;
const KEEP: u32 = 300;

pub struct Konbini {
    state: State,
    show: Show,
    clock: Clock,
    steps: u32,
}

impl Konbini {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| codec::decode(&j, seed)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        let show = Show::new(&state);
        let mut game = Self { state, show, clock, steps: 0 };
        game.catch_up();
        game
    }

    fn leave(&mut self, secs: f64) {
        self.state.away(secs);
        self.show.haul_age = 0.0;
        self.save();
    }

    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap() {
            self.leave(gap);
        }
    }
}

impl Proto for Konbini {
    fn step(&mut self, touch: Touch) {
        self.steps = self.steps.wrapping_add(1);
        if self.steps.is_multiple_of(LOOK) {
            self.catch_up();
        }
        self.state.step(1.0 / 60.0);
        self.show.step(&mut self.state, touch);
        if touch.released || self.steps.is_multiple_of(KEEP) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        if self.show.trip.is_some() {
            return;
        }
        match action_id {
            BRANCH => {
                self.show.branch(&mut self.state);
            }
            ADVANCE => {
                self.show.advance(&mut self.state);
            }
            id => {
                if let Some(&secs) = id.checked_sub(SKIP).and_then(|i| SKIPS.get(i as usize)) {
                    self.clock.skip(secs);
                    self.leave(secs);
                    sound::play(sound::SELECT);
                }
            }
        }
        self.save();
    }

    fn key(&mut self, key: char) {
        match key {
            '1' => self.act(BRANCH),
            '2' => self.act(ADVANCE),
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
        render::render(&self.state, &self.show, f, area, cs)
    }
}
