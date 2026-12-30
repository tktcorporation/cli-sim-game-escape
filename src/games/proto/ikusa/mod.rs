//! いくさ絵巻 — 倒した敵将が仲間になり、1人の槍が画面を埋める軍勢になる放置の試作。
//!
//! 国ごとに出てくる兵種が違い、雇う兵の相性と、必殺を続けて放つ連携が決めどころ。
//! 押し返されても敵は少しずつ疲れるので、必ず前へ進む。仲間が増える間隔は
//! `simulator` が確かめる。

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

pub const SAVE_KEY: &str = "proto_ikusa";

pub const HIRE: u16 = ACTION_BASE;
pub const CAST: u16 = ACTION_BASE + 20;
pub const SKIP: u16 = ACTION_BASE + 40;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 留守を調べる間隔と、保存する間隔 (ステップ)。
const LOOK: u32 = 30;
const KEEP: u32 = 300;

pub struct Ikusa {
    state: State,
    show: Show,
    clock: Clock,
    steps: u32,
}

impl Ikusa {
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

impl Proto for Ikusa {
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
            id if id >= CAST => s.unleash((id - CAST) as usize),
            id => id.checked_sub(HIRE).is_some_and(|k| s.recruit(k as usize)),
        };
        if !ok {
            sound::play(sound::ERROR);
        }
        self.show.rice = self.state.rice;
    }

    fn key(&mut self, key: char) {
        match key {
            '1'..='6' => self.act(CAST + key as u16 - '1' as u16),
            '7'..='9' => self.act(SKIP + key as u16 - '7' as u16),
            'a'..='j' => self.act(HIRE + key as u16 - 'a' as u16),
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
