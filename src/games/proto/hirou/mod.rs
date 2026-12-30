//! 拾う剣 — 拾った武器と印で、戦い方が変わっていく放置の試作。
//!
//! 武器6種は敵の体つきとの相性が違い、印は「倒すと爆ぜる」のような技を1つ足す。
//! 主を倒すごとに土地が変わり、武器か印か枠が必ず増える。何分おきに何が開くか、
//! 選び方で差が付くかは `simulator` が確かめる。

pub(super) mod art;
mod codec;
mod data;
mod logic;
mod render;
pub(super) mod show;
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

pub const SAVE_KEY: &str = "proto_hirou";

pub const HOLD: u16 = ACTION_BASE;
pub const WEAR: u16 = ACTION_BASE + 10;
pub const TRAIN: u16 = ACTION_BASE + 30;
pub const BOSS: u16 = ACTION_BASE + 35;
pub const SKIP: u16 = ACTION_BASE + 40;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 留守を調べる間隔と、保存する間隔 (ステップ)。
const LOOK: u32 = 30;
const KEEP: u32 = 300;

pub struct Hirou {
    state: State,
    show: Show,
    clock: Clock,
    steps: u32,
}

impl Hirou {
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

impl Proto for Hirou {
    fn step(&mut self, touch: Touch) {
        self.steps = self.steps.wrapping_add(1);
        if self.steps.is_multiple_of(LOOK) {
            self.catch_up();
        }
        self.state.step(1.0 / 60.0, true);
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
                    true
                }
                None => false,
            },
            BOSS => s.challenge(),
            id if id >= TRAIN => s.train((id - TRAIN) as usize % 3),
            id if id >= WEAR => data::Mark::ALL.get((id - WEAR) as usize).is_some_and(|&m| s.wear(m)),
            id => id.checked_sub(HOLD).and_then(|k| data::Kind::ALL.get(k as usize)).is_some_and(|&k| s.hold(k)),
        };
        sound::play(if ok { sound::SELECT } else { sound::ERROR });
        self.show.dust = self.state.dust;
    }

    fn key(&mut self, key: char) {
        match key {
            '1'..='6' => self.act(HOLD + key as u16 - '1' as u16),
            'z' | 'x' | 'c' => self.act(TRAIN + "zxc".find(key).unwrap() as u16),
            'b' => self.act(BOSS),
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
