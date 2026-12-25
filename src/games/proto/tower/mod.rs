//! 自販機の塔 — 階を積むほど、街が明るく、品が変になっていく放置の試作。
//!
//! 値段は階ごとに約15倍、稼ぎは約6倍で伸び、同じ階に台数を重ねるほど飾りが増える。
//! 次の2つの階はいつも影と値段だけが見えていて、近づくと正体が分かる。何分おきに
//! 新しいことが起きるかは `simulator` が確かめる。

mod album;
mod art;
mod codec;
mod data;
mod logic;
mod news;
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
use show::{Page, Show};

pub const SAVE_KEY: &str = "proto_tower";

pub const BUY: u16 = ACTION_BASE;
pub const UPGRADE: u16 = ACTION_BASE + 20;
pub const TAKE: u16 = ACTION_BASE + 40;
pub const FEST: u16 = ACTION_BASE + 44;
pub const BULK: u16 = ACTION_BASE + 45;
pub const ALBUM: u16 = ACTION_BASE + 46;
pub const NOREN: u16 = ACTION_BASE + 47;
pub const MOVE: u16 = ACTION_BASE + 48;
pub const LEARN: u16 = ACTION_BASE + 50;
pub const SKIP: u16 = ACTION_BASE + 60;
/// 「時間を進める」の長さ (秒)。
pub const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 留守を調べる間隔と、保存する間隔 (ステップ)。
const LOOK: u32 = 30;
const KEEP: u32 = 300;

pub struct Tower {
    state: State,
    show: Show,
    clock: Clock,
    steps: u32,
}

impl Tower {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| codec::decode(&j)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        let show = Show::new(&state);
        let mut game = Self { state, show, clock, steps: 0 };
        game.catch_up();
        game
    }

    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap() {
            self.state.away(gap);
            self.save();
        }
    }

    /// 買えたかどうかを返す。音は出来事の側で鳴る。
    fn press(&mut self, id: u16) -> bool {
        let (s, v) = (&mut self.state, &mut self.show);
        match id {
            id if id >= SKIP => {
                let Some(&secs) = SKIPS.get((id - SKIP) as usize) else { return false };
                self.clock.skip(secs);
                s.away(secs);
                sound::play(sound::SELECT);
                true
            }
            id if id >= LEARN => {
                let ok = s.learn((id - LEARN) as usize);
                if ok {
                    sound::play(sound::LEVEL_UP);
                }
                ok
            }
            MOVE if s.noren_ready() == 0 => false,
            MOVE if !v.sure => {
                v.sure = true;
                sound::play(sound::SELECT);
                true
            }
            MOVE => s.move_on(),
            NOREN | ALBUM => {
                v.go(if id == ALBUM { Page::Album } else { Page::Noren });
                sound::play(sound::SELECT);
                true
            }
            BULK => {
                v.turn_bulk();
                sound::play(sound::SELECT);
                true
            }
            FEST => s.start_fest(),
            id if id >= TAKE => s.take((id - TAKE) as usize),
            id if id >= UPGRADE => {
                let offer = s.offers().get((id - UPGRADE) as usize).copied();
                offer.is_some_and(|o| s.upgrade(o.0))
            }
            id => {
                let k = id.wrapping_sub(BUY) as usize;
                k < data::FLOORS && s.buy(k, v.amount(s, k))
            }
        }
    }
}

impl Proto for Tower {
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
        if self.press(action_id) {
            (self.show.money, self.show.rate) = (self.state.money, self.state.rate());
        } else {
            sound::play(sound::ERROR);
        }
        self.save();
    }

    fn key(&mut self, key: char) {
        match key {
            '1'..='6' => self.act(UPGRADE + key as u16 - '1' as u16),
            '7'..='9' => self.act(SKIP + key as u16 - '7' as u16),
            'a'..='o' => self.act(BUY + key as u16 - 'a' as u16),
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
