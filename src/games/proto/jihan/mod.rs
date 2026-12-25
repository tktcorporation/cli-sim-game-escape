//! 自販機 — 1日5分の放置経営の試作。昨日の客を見て、棚を並べ、町に台を増やす。

mod art;
pub mod clerk;
pub mod goods;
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
use goods::{GOODS, PEOPLE, PLACES};
use logic::{Machine, Slot, State, View, BORED_MAX, MAX_DEPTH, WISHES};

pub const SAVE_KEY: &str = "proto_jihan";

pub const TO_TOWN: u16 = ACTION_BASE;
pub const REFILL: u16 = ACTION_BASE + 1;
pub const OPEN: u16 = ACTION_BASE + 2;
pub const BUY: u16 = ACTION_BASE + 3;
pub const LEARN: u16 = ACTION_BASE + 4;
pub const HURRY: u16 = ACTION_BASE + 5;
pub const SKIP: u16 = ACTION_BASE + 20;

/// 「2週間後」を代わりの店番が回す日数。最後の1日は早回しで見せる。
const LONG_SKIP: u32 = 14;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    slots: Vec<(usize, u32)>,
    love: f32,
    wishes: Vec<(usize, usize)>,
    stale: Vec<u32>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    day: u32,
    money: u32,
    known: Vec<bool>,
    machines: Vec<Option<Kept>>,
    visited: Vec<bool>,
    ready: u32,
    seed: u32,
    today: u32,
    clock: Clock,
}

fn encode(s: &State, clock: Clock) -> Option<String> {
    let keep = |m: &Machine| Kept {
        slots: m.slots.iter().map(|x| (x.item.unwrap_or(GOODS), x.left)).collect(),
        love: m.love,
        wishes: m.wishes.clone(),
        stale: m.stale.to_vec(),
    };
    serde_json::to_string(&SaveData {
        day: s.day,
        money: s.money,
        known: s.known.to_vec(),
        machines: s.machines.iter().map(|m| m.as_ref().map(keep)).collect(),
        visited: s.visited.to_vec(),
        ready: s.ready,
        seed: s.seed,
        today: s.today,
        clock,
    })
    .ok()
}

fn decode(json: &str) -> Option<(State, Clock)> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::new(data.seed);
    (s.day, s.money, s.ready, s.today) = (data.day, data.money, data.ready, data.today);
    for (i, known) in data.known.into_iter().enumerate().take(GOODS) {
        s.known[i] |= known;
    }
    for (i, visited) in data.visited.into_iter().enumerate().take(PLACES) {
        s.visited[i] = visited;
    }
    for (i, kept) in data.machines.into_iter().enumerate().take(PLACES) {
        let Some(kept) = kept else { continue };
        let mut m = Machine::default();
        m.love = kept.love.max(0.0);
        for (slot, (item, left)) in m.slots.iter_mut().zip(kept.slots) {
            if item < GOODS {
                *slot = Slot { item: Some(item), left: left.min(MAX_DEPTH) };
            }
        }
        m.wishes = kept.wishes.into_iter().filter(|w| w.0 < PEOPLE && w.1 < GOODS).take(WISHES).collect();
        for (mine, days) in m.stale.iter_mut().zip(kept.stale) {
            *mine = days.min(BORED_MAX);
        }
        s.machines[i] = Some(m);
    }
    if s.owned() > 1 {
        s.view = View::Town;
    }
    Some((s, data.clock))
}

pub struct Jihan {
    pub state: State,
    clock: Clock,
}

impl Jihan {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| decode(&j)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        Self { state, clock }
    }

    fn skip(&mut self, long: bool) -> bool {
        if self.state.playing.is_some() {
            return false;
        }
        let days = if long { LONG_SKIP } else { 1 };
        self.clock.skip(days as f64 * 24.0 * HOUR);
        if long {
            clerk::work(&mut self.state, LONG_SKIP - 1);
            clerk::invest(&mut self.state);
            clerk::tend(&mut self.state);
            // 店番が回した日は済んでいるので、留守として数え直さない。
            self.state.today = self.clock.day().saturating_sub(1).max(1);
        }
        self.state.greet(self.clock.day());
        true
    }

    fn place(&self) -> Option<usize> {
        match self.state.view {
            View::At(place) => Some(place),
            View::Town => None,
        }
    }

    fn buy(&mut self) -> bool {
        self.place().is_some_and(|p| self.state.buy_place(p))
    }

    fn refill(&mut self) -> bool {
        self.place().is_some_and(|p| self.state.refill(p))
    }

    fn learn(&mut self) -> bool {
        self.state.chosen.is_some_and(|item| self.state.learn(item))
    }
}

impl Proto for Jihan {
    fn step(&mut self, touch: Touch) {
        // 早回しや並べ替えの途中で日付が変わっても、手を止めてから次の日へ進む。
        if self.state.clock.is_multiple_of(60) && self.state.playing.is_none() && self.state.held.is_none() {
            self.state.greet(self.clock.day());
        }
        self.state.step(touch);
        if touch.released || self.state.clock.is_multiple_of(300) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        let s = &mut self.state;
        let done = match action_id {
            TO_TOWN => {
                (s.view, s.chosen) = (View::Town, None);
                Some(sound::CLICK)
            }
            HURRY => {
                s.hurry = !s.hurry;
                Some(sound::CLICK)
            }
            OPEN => s.open_shop().then_some(sound::SELECT),
            REFILL => self.refill().then_some(sound::PURCHASE),
            BUY => self.buy().then_some(sound::ENHANCE),
            LEARN => self.learn().then_some(sound::ENHANCE),
            id if id >= SKIP => self.skip(id > SKIP).then_some(sound::SELECT),
            _ => None,
        };
        sound::play(done.unwrap_or(sound::ERROR));
        self.save();
    }

    fn key(&mut self, key: char) {
        match key {
            ' ' if self.state.playing.is_some() => self.act(HURRY),
            ' ' => self.act(OPEN),
            '1' => self.act(TO_TOWN),
            '2' => self.act(match (self.state.view, self.state.chosen) {
                (View::At(place), _) if self.state.machines[place].is_none() => BUY,
                (_, Some(item)) if !self.state.known[item] => LEARN,
                _ => REFILL,
            }),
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
    fn the_town_survives_closing_the_page() {
        let mut s = State::new(9);
        clerk::work(&mut s, 25);
        assert!(s.place_can(0, 0, 0) || s.visited[0]);
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.day, back.money, back.known, back.visited), (s.day, s.money, s.known, s.visited));
        for (a, b) in back.machines.iter().zip(&s.machines) {
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                assert_eq!((a.slots, a.love, &a.wishes, a.stale), (b.slots, b.love, &b.wishes, b.stale));
            }
        }
        assert_eq!(back.sky(back.day), s.sky(s.day), "天気の続きも同じ");
    }

    #[test]
    fn both_time_skips_land_on_a_replay_of_the_last_day() {
        let mut game = Jihan { state: State::new(4), clock: Clock::default() };
        game.step(Touch::default());
        game.state.place_can(0, 0, 0);
        game.act(SKIP);
        assert_eq!((game.state.day, game.state.playing), (1, Some(0)));
        while game.state.playing.is_some() {
            game.step(Touch::default());
        }
        game.act(SKIP + 1);
        assert_eq!((game.state.day, game.state.playing), (1 + LONG_SKIP, Some(0)));
        assert!(game.state.owned() >= 2);
    }
}
