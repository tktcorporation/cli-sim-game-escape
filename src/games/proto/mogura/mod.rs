//! もぐら — 放置の試作。線を引いて出かけると、もぐらがその通りに掘っている。

pub mod logic;
pub mod relics;
pub mod render;
#[cfg(test)]
mod simulator;
pub mod world;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::Frame;
use serde::{Deserialize, Serialize};

use super::away::{Clock, HOUR};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use logic::{Node, State, Tool};

pub const SAVE_KEY: &str = "proto_mogura";

pub const BUY: u16 = ACTION_BASE;
pub const COLLECT: u16 = ACTION_BASE + 10;
pub const CLIMB: u16 = ACTION_BASE + 11;
pub const SKIP: u16 = ACTION_BASE + 20;
/// 試作用に進められる時間。
pub const SKIPS: [f64; 2] = [HOUR, 8.0 * HOUR];

/// 稼ぎの倍率が f64 と f32 に収まる範囲。
const MOUNTAIN_MAX: u32 = 60;

/// 道は (x, y, 親までさかのぼる数)。位置は 1/10 点の整数で持つ。
type Trail = Vec<(i32, i32, u32)>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    seed: u32,
    trail: Trail,
    /// 引いてある線 (先端の番号, これから掘る点)。
    routes: Vec<(usize, Vec<(i32, i32)>)>,
    taken: Vec<usize>,
    coins: f64,
    levels: [u8; 3],
    found: [bool; 6],
    mountain: u32,
    /// 持ち帰った塊と、棚に並んだ物 (掘り出し物の番号)。
    bag: Vec<usize>,
    relics: Vec<usize>,
    /// 掘り当てた塊 (埋まっていた順番)。
    lumps: Vec<usize>,
    lamps: Vec<(i32, i32)>,
    clock: Clock,
}

fn picked(flags: impl Iterator<Item = bool>) -> Vec<usize> {
    flags.enumerate().filter(|(_, on)| *on).map(|(i, _)| i).collect()
}

fn tenth(v: f32) -> i32 {
    (v * 10.0).round() as i32
}

fn encode(s: &State, clock: Clock) -> Option<String> {
    serde_json::to_string(&SaveData {
        seed: s.seed,
        trail: s.nodes.iter().enumerate().map(|(i, n)| (tenth(n.x), tenth(n.y), (i - n.parent) as u32)).collect(),
        routes: s.routes.iter().map(|r| (r.from, r.ahead.iter().map(|&(x, y)| (tenth(x), tenth(y))).collect())).collect(),
        taken: picked(s.world.gems.iter().map(|g| g.taken)),
        coins: s.coins + s.harvest.as_ref().map_or(0.0, |h| h.coins),
        levels: s.levels,
        found: s.found,
        mountain: s.mountain,
        bag: s.bag.clone(),
        relics: picked(s.relics.iter().copied()),
        lumps: picked(s.world.lumps.iter().map(|l| l.taken)),
        lamps: s.lamps.iter().map(|&(x, y)| (tenth(x), tenth(y))).collect(),
        clock,
    })
    .ok()
}

fn decode(json: &str) -> Option<(State, Clock)> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::on_mountain(data.seed, data.mountain.min(MOUNTAIN_MAX));
    let nodes: Option<Vec<Node>> = data
        .trail
        .iter()
        .enumerate()
        .map(|(i, &(x, y, back))| Some(Node { x: x as f32 / 10.0, y: y as f32 / 10.0, parent: i.checked_sub(back as usize)?, fresh: false }))
        .collect();
    s.nodes = nodes.filter(|n| !n.is_empty())?;
    for i in data.taken {
        s.world.gems.get_mut(i)?.taken = true;
    }
    for i in data.lumps {
        s.world.lumps.get_mut(i)?.taken = true;
    }
    for i in data.relics {
        *s.relics.get_mut(i)? = true;
    }
    s.bag = data.bag.into_iter().filter(|&k| k < relics::COUNT).collect();
    s.lamps = data.lamps.iter().map(|&(x, y)| (x as f32 / 10.0, y as f32 / 10.0)).collect();
    s.coins = data.coins.max(0.0);
    s.levels = data.levels.map(|l| l.min(16));
    s.found = data.found;
    s.refresh();
    for (from, points) in data.routes {
        if from < s.nodes.len() {
            s.restore_line(from, points.iter().map(|&(x, y)| (x as f32 / 10.0, y as f32 / 10.0)).collect());
        }
    }
    s.resume();
    Some((s, data.clock))
}

pub struct Mogura {
    pub state: State,
    clock: Clock,
}

impl Mogura {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| decode(&j)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        Self { state, clock }
    }
}

impl Proto for Mogura {
    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(60) {
            if let Some(gap) = self.clock.gap() {
                self.state.leave(gap);
                self.save();
            }
        }
        self.state.step(touch);
        if self.state.clock.is_multiple_of(600) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        if let Some(&secs) = action_id.checked_sub(SKIP).and_then(|i| SKIPS.get(i as usize)) {
            let gone = self.clock.skip(secs);
            self.state.leave(gone);
            sound::play(sound::SELECT);
        } else if action_id == COLLECT {
            self.state.collect();
        } else if action_id == CLIMB {
            self.state.climb();
        } else if let Some(&tool) = action_id.checked_sub(BUY).and_then(|i| Tool::ALL.get(i as usize)) {
            let bought = self.state.buy(tool);
            sound::play(if bought { sound::PURCHASE } else { sound::ERROR });
        }
        self.save();
    }

    fn key(&mut self, key: char) {
        match key {
            ' ' if self.state.harvest.is_some() => self.act(COLLECT),
            ' ' => self.act(CLIMB),
            '1'..='3' => self.act(BUY + key as u16 - '1' as u16),
            '8' | '9' => self.act(SKIP + key as u16 - '8' as u16),
            'j' => self.state.scroll(24.0),
            'k' => self.state.scroll(-24.0),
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
    fn tunnels_lines_and_uncollected_coins_survive_closing_the_page() {
        let mut s = State::new(9);
        let from = s.nodes.len() - 1;
        s.plan(from, &[(54.0, 90.0), (70.0, 150.0)]);
        s.leave(8.0);
        let (coins, tip) = (s.harvest.as_ref().unwrap().coins, s.nodes.len());
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        s.collect();
        assert_eq!(back.nodes.len(), tip);
        let lost = back.world.dug.iter().zip(&s.world.dug).filter(|(a, b)| a != b).count();
        assert_eq!(lost, 0);
        assert!((back.coins - coins).abs() < 1e-6);
        assert_eq!(back.routes.len(), s.routes.len());
        assert_eq!(back.routes[0].ahead.len(), s.routes[0].ahead.len());
        assert_eq!(back.income(), s.income(), "鉱脈とのつながりも戻る");
    }

    #[test]
    fn lamps_relics_and_the_mountain_survive_closing_the_page() {
        let mut s = State::on_mountain(5, 1);
        s.lamps.push((30.0, 200.0));
        s.bag = vec![3, 7];
        s.relics[11] = true;
        s.world.lumps[2].taken = true;
        s.refresh();
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.mountain, &back.bag, back.relics, &back.lamps), (1, &s.bag, s.relics, &s.lamps));
        assert!(back.world.lumps[2].taken);
        assert_eq!(back.world.lit, s.world.lit, "蛍で照らした所も戻る");
    }
}
