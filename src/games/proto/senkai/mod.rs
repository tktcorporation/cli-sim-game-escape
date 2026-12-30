//! 千回目の勇者 — 群れの中で1分ほどの一生を送り、倒れるたびに強く生まれ直す放置の試作。
//!
//! 一生の中では、技の札を重ねて画面を埋める。同じ札を重ねると覚醒し、決まった
//! 2枚がそろうと別のことが起きる。倒れると魂が残り、見届けた一生の数だけ新しい
//! 札が増える。一生の長さと札が増える間隔は `simulator` が確かめる。

mod art;
mod codec;
mod data;
mod logic;
mod render;
mod show;
#[cfg(test)]
mod simulator;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;

use super::away::{self, Clock};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::State;
use show::Show;

pub const SAVE_KEY: &str = "proto_senkai";

pub const PICK: u16 = ACTION_BASE;
pub const PERM: u16 = ACTION_BASE + 10;
pub const SKIP: u16 = ACTION_BASE + 40;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 留守を調べる間隔と、保存する間隔 (ステップ)。
const LOOK: u32 = 30;
const KEEP: u32 = 300;

pub struct Senkai {
    state: State,
    show: Show,
    clock: Clock,
    steps: u32,
}

impl Senkai {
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

impl Proto for Senkai {
    fn step(&mut self, touch: Touch) {
        self.steps = self.steps.wrapping_add(1);
        if self.steps.is_multiple_of(LOOK) {
            self.catch_up();
        }
        self.state.step(1.0 / 60.0);
        self.show.step(&mut self.state, touch);
        if self.steps.is_multiple_of(KEEP) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        let s = &mut self.state;
        let ok = match action_id {
            id if id >= SKIP => match SKIPS.get((id - SKIP) as usize) {
                Some(&secs) => {
                    self.clock.skip(secs);
                    self.leave(secs);
                    sound::play(sound::SELECT);
                    true
                }
                None => false,
            },
            id if id >= PERM => id < PERM + 3 && s.buy((id - PERM) as usize),
            id => id.checked_sub(PICK).is_some_and(|i| s.choose(i as usize)),
        };
        if !ok {
            sound::play(sound::ERROR);
        }
        self.show.souls = self.state.souls;
    }

    fn key(&mut self, key: char) {
        match key {
            '1'..='3' => self.act(PICK + key as u16 - '1' as u16),
            '4'..='6' => self.act(PERM + key as u16 - '4' as u16),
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
