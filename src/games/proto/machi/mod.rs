//! ひろがる街 — 駒を並べて相性を見つけ、稼ぎで土地を開き、街がどこまでも広がる放置の試作。
//!
//! 駒は絵で分かる性質を持ち、響き合う性質が隣り合うと景色が変わって稼ぎが跳ねる。
//! 土地を開くと新しい駒と置き場所が増える。街を開き切ると画面が引いて、街が海と山と
//! 森に囲まれた地図の一部だったと分かり、伸ばした先でしか見つからない相性が待つ。
//! 並べ方の差と広がる間隔は `simulator` が確かめる。

mod art;
mod codec;
mod data;
mod logic;
mod render;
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

pub const SAVE_KEY: &str = "proto_machi2";
/// 眠っている駒があった頃の形。読まずに、消す時だけ一緒に消す。
pub const OLD_SAVE_KEY: &str = "proto_machi";

pub const ZOOM: u16 = ACTION_BASE;
pub const SKIP: u16 = ACTION_BASE + 40;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 留守を調べる間隔と、保存する間隔 (ステップ)。
const LOOK: u32 = 30;
const KEEP: u32 = 300;

pub struct Machi {
    state: State,
    show: Show,
    clock: Clock,
    steps: u32,
}

impl Machi {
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

impl Proto for Machi {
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
        match action_id {
            ZOOM if self.state.wide => {
                self.show.zoom();
                sound::play(sound::SELECT);
            }
            id => {
                if let Some(&secs) = id.checked_sub(SKIP).and_then(|i| SKIPS.get(i as usize)) {
                    self.clock.skip(secs);
                    self.leave(secs);
                    sound::play(sound::SELECT);
                }
            }
        }
    }

    fn key(&mut self, key: char) {
        match key {
            'z' => self.act(ZOOM),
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
