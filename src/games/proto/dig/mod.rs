//! 掘る — 試作。息が続くあいだ地面を掘り、鉱石を抱えて帰る。

pub mod logic;
pub mod render;
#[cfg(test)]
mod simulator;
pub mod world;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;
use serde::{Deserialize, Serialize};

use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::{Core, State, Tool};

pub const SAVE_KEY: &str = "proto_dig";

pub const BUY: u16 = ACTION_BASE;
pub const GO_HOME: u16 = ACTION_BASE + 10;

/// 地面は種から作り直せるので、残すのは変わった所だけ。
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    seed: u32,
    /// 掘った/掘っていないが切り替わるまでの長さを交互に並べたもの。
    dug: Vec<u32>,
    taken: Vec<usize>,
    coins: u32,
    levels: [u8; 3],
    dives: u32,
    best_depth: u32,
    core_home: bool,
    cleared_at: Option<u32>,
}

fn run_lengths(bits: &[bool]) -> Vec<u32> {
    let (mut out, mut current, mut len) = (Vec::new(), false, 0);
    for &b in bits {
        if b != current {
            out.push(len);
            (current, len) = (b, 0);
        }
        len += 1;
    }
    out
}

fn expand(runs: &[u32], bits: &mut [bool]) {
    let mut at = 0usize;
    for (i, &len) in runs.iter().enumerate() {
        let end = (at + len as usize).min(bits.len());
        bits[at..end].fill(i % 2 == 1);
        at = end;
    }
}

fn encode(s: &State) -> Option<String> {
    serde_json::to_string(&SaveData {
        seed: s.seed,
        dug: run_lengths(&s.world.dug),
        taken: s.world.nuggets.iter().enumerate().filter(|(_, n)| n.taken).map(|(i, _)| i).collect(),
        coins: s.settled_coins(),
        levels: s.levels,
        dives: s.dives,
        best_depth: s.best_depth,
        core_home: s.core == Core::Home,
        cleared_at: s.cleared_at,
    })
    .ok()
}

fn decode(json: &str) -> Option<State> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::new(data.seed);
    expand(&data.dug, &mut s.world.dug);
    for i in data.taken {
        s.world.nuggets.get_mut(i)?.taken = true;
    }
    s.coins = data.coins;
    s.levels = data.levels.map(|l| l.min(5));
    s.dives = data.dives;
    s.best_depth = data.best_depth;
    s.cleared_at = data.cleared_at;
    if data.core_home {
        s.core = Core::Home;
    }
    s.wake();
    Some(s)
}

pub struct Dig {
    pub state: State,
}

impl Dig {
    pub fn open(seed: u32) -> Self {
        Self { state: store::load(SAVE_KEY).and_then(|j| decode(&j)).unwrap_or_else(|| State::new(seed)) }
    }
}

impl Proto for Dig {
    fn step(&mut self, touch: Touch) {
        let before = (self.state.dives, self.state.coins);
        self.state.step(touch);
        if before.0 != self.state.dives || self.state.clock.is_multiple_of(600) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        match action_id {
            GO_HOME => {
                self.state.go_home();
                sound::play(sound::SELECT);
            }
            id => {
                let Some(&tool) = id.checked_sub(BUY).and_then(|i| Tool::ALL.get(i as usize)) else { return };
                let bought = self.state.buy(tool);
                sound::play(if bought { sound::PURCHASE } else { sound::ERROR });
                self.save();
            }
        }
    }

    fn key(&mut self, key: char) {
        match key {
            'h' => self.state.push_key(-1.0, 0.0),
            'l' => self.state.push_key(1.0, 0.0),
            'k' => self.state.push_key(0.0, -1.0),
            'j' => self.state.push_key(0.0, 1.0),
            ' ' => self.act(GO_HOME),
            '1'..='3' => self.act(BUY + key as u16 - '1' as u16),
            _ => {}
        }
    }

    fn save(&self) {
        if let Some(json) = encode(&self.state) {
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
    fn tunnels_and_coins_survive_closing_the_page_mid_dive() {
        let mut s = State::new(9);
        for _ in 0..600 {
            s.advance(Some((s.x, s.y + 40.0)));
        }
        s.cargo.push(world::Ore::Jade);
        let back = decode(&encode(&s).unwrap()).unwrap();
        assert!(s.depth_m() > 10);
        assert_eq!(back.world.dug, s.world.dug);
        assert_eq!(back.coins, s.coins + s.cargo.iter().map(|o| o.value()).sum::<u32>());
        assert_eq!(back.depth_m(), 0, "開き直したら家から始まる");
    }
}
