//! 星獣 — ソシャゲの試作。星の獣を呼び、並べて、夜の影を越える。

pub mod beast;
pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;
use serde::{Deserialize, Serialize};

use super::away::{Clock, HOUR};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::{State, SLOTS};

pub const SAVE_KEY: &str = "proto_seiju";

pub const TRAIN: u16 = ACTION_BASE;
pub const CALL: u16 = ACTION_BASE + 1;
pub const FIGHT: u16 = ACTION_BASE + 2;
pub const COLLECT: u16 = ACTION_BASE + 10;
pub const SKIP: u16 = ACTION_BASE + 20;
pub const SKIPS: [f64; 2] = [8.0 * HOUR, 24.0 * HOUR];

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    ranks: Vec<u32>,
    level: u32,
    slots: [Option<usize>; SLOTS],
    night: u32,
    stars: f64,
    free_calls: u32,
    day: u32,
    cleared: bool,
    clock: Clock,
}

fn encode(s: &State, clock: Clock) -> Option<String> {
    serde_json::to_string(&SaveData {
        ranks: s.ranks.to_vec(),
        level: s.level,
        slots: s.slots,
        night: s.night,
        stars: s.stars + s.harvest.map_or(0.0, |h| h.1),
        free_calls: s.free_calls,
        day: s.day,
        cleared: s.cleared,
        clock,
    })
    .ok()
}

fn decode(json: &str, seed: u32) -> Option<(State, Clock)> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::new(seed);
    for (mine, &rank) in s.ranks.iter_mut().zip(&data.ranks) {
        *mine = rank.min(5);
    }
    s.level = data.level.max(1);
    for (i, slot) in data.slots.into_iter().enumerate() {
        s.slots[i] = slot.filter(|&b| s.ranks.get(b).is_some_and(|&r| r > 0));
    }
    s.chosen = s.slots.iter().flatten().next().copied();
    s.night = data.night.clamp(1, logic::LAST_NIGHT);
    s.stars = data.stars.max(0.0);
    (s.free_calls, s.day, s.cleared) = (data.free_calls, data.day, data.cleared);
    Some((s, data.clock))
}

pub struct Seiju {
    pub state: State,
    clock: Clock,
}

impl Seiju {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| decode(&j, seed)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        Self { state, clock }
    }
}

impl Proto for Seiju {
    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(60) {
            if let Some(gap) = self.clock.gap() {
                self.state.leave(gap);
            }
            self.state.greet(self.clock.day());
        }
        self.state.step(touch);
        if self.state.clock.is_multiple_of(300) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        let done = match action_id {
            TRAIN => self.state.train().then_some(sound::ENHANCE),
            CALL => self.state.call().then_some(sound::SELECT),
            FIGHT => self.state.challenge().then_some(sound::SELECT),
            COLLECT => self.state.collect().then_some(sound::PURCHASE),
            id => id.checked_sub(SKIP).and_then(|i| SKIPS.get(i as usize)).map(|&secs| {
                let gone = self.clock.skip(secs);
                self.state.leave(gone);
                self.state.greet(self.clock.day());
                sound::SELECT
            }),
        };
        sound::play(done.unwrap_or(sound::ERROR));
        self.save();
    }

    fn key(&mut self, key: char) {
        match key {
            ' ' if self.state.harvest.is_some() => self.act(COLLECT),
            ' ' | '3' => self.act(FIGHT),
            '1' => self.act(TRAIN),
            '2' => self.act(CALL),
            '8' | '9' => self.act(SKIP + key as u16 - '8' as u16),
            _ => {}
        }
    }

    fn save(&self) {
        if let Some(json) = encode(&self.state, self.clock) {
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
    fn beasts_their_places_and_waiting_stars_survive_closing_the_page() {
        let mut s = State::new(5);
        s.greet(1);
        assert!(s.call());
        s.leave(HOUR);
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap(), 1).unwrap();
        assert_eq!(back.ranks, s.ranks);
        assert_eq!(back.slots, s.slots);
        assert_eq!(back.stars, s.stars + s.harvest.unwrap().1);
        assert_eq!((back.day, back.free_calls), (1, 5));
    }
}
