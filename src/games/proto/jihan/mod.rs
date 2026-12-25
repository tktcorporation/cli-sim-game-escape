//! 自販機 — 1日5分の放置経営の試作。閉まらない店の棚を並べ、町に台を増やす。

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

use super::away::{self, Clock};
use super::{store, Proto, Touch, ACTION_BASE};
use crate::input::ClickState;
use crate::sound;
use goods::{GOODS, PEOPLE, PLACES};
use logic::{Buy, Machine, Slot, State, Truck, View, BORED_MAX, MAX_DEPTH, MAX_TRUCKS, WISHES, WISH_REST};

pub const SAVE_KEY: &str = "proto_jihan_live";
/// 読まないセーブの鍵。消す時だけ使う。
#[cfg(target_arch = "wasm32")]
pub const OLD_SAVE_KEY: &str = "proto_jihan";

pub const TO_TOWN: u16 = ACTION_BASE;
pub const BUY_GOOD: u16 = ACTION_BASE + 1;
pub const BUY_SITE: u16 = ACTION_BASE + 2;
pub const BUY_TRUCK: u16 = ACTION_BASE + 3;
/// 場所の画面で、そこに出している物を買う。
pub const BUY_HERE: u16 = ACTION_BASE + 4;
pub const MOVE_ON: u16 = ACTION_BASE + 5;
pub const SKIP: u16 = ACTION_BASE + 20;

/// 「時間を進める」の長さ (秒)。最後の1つだけは、代わりの店番が手を入れながら進む。
const SKIPS: [f64; 3] = [600.0, 8.0 * away::HOUR, 72.0 * away::HOUR];
/// 町をゆずるボタンを、押し直しとして受け付ける長さ。
const ARMED: u32 = 240;
/// 1度目の押しがそのまま2度目に数えられないよう、受け付けを待つ長さ。
const ARMING: u32 = 40;
/// 壊れたセーブを読んでも計算が終わる範囲。遊んでいて届く値ではない。
const MAX_TIME: f64 = 1e9;
const MAX_MONEY: u64 = 1_000_000_000_000_000_000;
const MAX_TOWN: u32 = 999;
/// 留守を調べる間隔 (ステップ)。
const LOOK: u32 = 30;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    slots: Vec<(usize, u32)>,
    love: f32,
    wishes: Vec<(usize, usize)>,
    stale: Vec<f32>,
    rest: Option<f32>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SaveData {
    time: f64,
    money: u64,
    town: u32,
    known: Vec<bool>,
    machines: Vec<Option<Kept>>,
    trucks: usize,
    seed: u32,
    clock: Clock,
}

fn encode(s: &State, clock: Clock) -> Option<String> {
    let keep = |m: &Machine| Kept {
        slots: m.slots.iter().map(|x| (x.item.unwrap_or(GOODS), x.left)).collect(),
        love: m.love,
        wishes: m.wishes.clone(),
        stale: m.stale.to_vec(),
        rest: Some(m.rest),
    };
    serde_json::to_string(&SaveData {
        time: s.time,
        money: s.money,
        town: s.town,
        known: s.known.to_vec(),
        machines: s.machines.iter().map(|m| m.as_ref().map(keep)).collect(),
        trucks: s.trucks.len(),
        seed: s.seed,
        clock,
    })
    .ok()
}

fn decode(json: &str) -> Option<(State, Clock)> {
    let data: SaveData = serde_json::from_str(json).ok()?;
    let mut s = State::settle(data.seed, data.town.min(MAX_TOWN));
    (s.time, s.money) = (data.time.clamp(0.0, MAX_TIME), data.money.min(MAX_MONEY));
    for (i, known) in data.known.into_iter().enumerate().take(GOODS) {
        s.known[i] |= known;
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
        for (mine, worn) in m.stale.iter_mut().zip(kept.stale) {
            *mine = worn.clamp(0.0, BORED_MAX);
        }
        m.rest = kept.rest.unwrap_or(WISH_REST).clamp(0.0, WISH_REST);
        s.machines[i] = Some(m);
    }
    let home = s.trucks[0];
    s.trucks = (0..data.trucks.clamp(1, MAX_TRUCKS)).map(|k| Truck { t: home.t + k as f32 * 7.0, ..home }).collect();
    if s.owned() > 1 {
        s.view = View::Town;
    }
    s.warm_up();
    Some((s, data.clock))
}

pub struct Jihan {
    pub state: State,
    clock: Clock,
}

impl Jihan {
    pub fn open(seed: u32) -> Self {
        let (state, clock) = store::load(SAVE_KEY).and_then(|j| decode(&j)).unwrap_or_else(|| (State::new(seed), Clock::default()));
        let mut game = Self { state, clock };
        game.catch_up();
        game
    }

    /// 閉じていた間や、裏に回っていた間の店を回す。
    fn catch_up(&mut self) {
        if let Some(gap) = self.clock.gap() {
            self.state.away(gap);
            self.save();
        }
    }

    fn skip(&mut self, which: usize) -> bool {
        let Some(&secs) = SKIPS.get(which) else { return false };
        self.clock.skip(secs);
        if which + 1 == SKIPS.len() {
            clerk::work(&mut self.state, (secs / (24.0 * away::HOUR)) as u32);
        } else {
            self.state.away(secs);
        }
        true
    }

    fn buy(&mut self, what: Option<Buy>) -> bool {
        let Some(what) = what else { return false };
        let done = self.state.buy(what);
        if let (true, Buy::Site(p)) = (done, what) {
            self.state.go(View::At(p));
        }
        done
    }

    fn move_on(&mut self) -> bool {
        if !self.state.complete() || self.state.just_bought() || self.state.leaving > ARMED - ARMING {
            return false;
        }
        if self.state.leaving == 0 {
            self.state.leaving = ARMED;
            return true;
        }
        self.state.move_on()
    }
}

impl Proto for Jihan {
    fn step(&mut self, touch: Touch) {
        if self.state.clock.is_multiple_of(LOOK) {
            self.catch_up();
        }
        self.state.step(touch);
        if touch.released || self.state.clock.is_multiple_of(300) {
            self.save();
        }
    }

    fn act(&mut self, action_id: u16) {
        let [good, site, truck] = self.state.next_buys();
        let done = match action_id {
            TO_TOWN => {
                self.state.go(View::Town);
                Some(sound::CLICK)
            }
            BUY_GOOD => self.buy(good).then_some(sound::ENHANCE),
            BUY_SITE => self.buy(site).then_some(sound::ENHANCE),
            BUY_TRUCK => self.buy(truck).then_some(sound::ENHANCE),
            BUY_HERE => {
                let offer = if let View::At(p) = self.state.view { self.state.offer(p) } else { None };
                self.buy(offer).then_some(sound::ENHANCE)
            }
            MOVE_ON => self.move_on().then_some(sound::SELECT),
            id if id >= SKIP => self.skip((id - SKIP) as usize).then_some(sound::SELECT),
            _ => None,
        };
        sound::play(done.unwrap_or(sound::ERROR));
        self.save();
    }

    fn key(&mut self, key: char) {
        let town = self.state.view == View::Town;
        match key {
            '1' if town && self.state.complete() => self.act(MOVE_ON),
            '1' if town => self.act(BUY_GOOD),
            '2' if town => self.act(BUY_SITE),
            '3' if town => self.act(BUY_TRUCK),
            '1' => self.act(TO_TOWN),
            '2' => self.act(BUY_HERE),
            '7'..='9' => self.act(SKIP + key as u16 - '7' as u16),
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
        let mut s = State::settle(9, 1);
        clerk::work(&mut s, 2);
        let (back, _) = decode(&encode(&s, Clock::default()).unwrap()).unwrap();
        assert_eq!((back.time, back.money, back.town, back.known, back.trucks.len()), (s.time, s.money, s.town, s.known, s.trucks.len()));
        for (a, b) in back.machines.iter().zip(&s.machines) {
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                assert_eq!((a.slots, a.love, &a.wishes, a.stale, a.rest), (b.slots, b.love, &b.wishes, b.stale, b.rest));
            }
        }
        assert_eq!(back.air(), s.air(), "天気の続きも同じ");
    }

    #[test]
    fn a_broken_save_neither_hangs_nor_panics() {
        for json in [
            r#"{"time":1e300,"money":18446744073709551615,"town":4294967295,"trucks":99}"#,
            r#"{"time":-5,"machines":[{"slots":[[99,99]],"love":-1,"wishes":[[9,99]],"stale":[1e30],"rest":-3}],"known":[true]}"#,
            "{}",
        ] {
            let (mut s, _) = decode(json).unwrap();
            s.away(3_600.0);
            s.step(Touch::default());
        }
        assert!(decode("ぼろぼろ").is_none());
    }

    #[test]
    fn every_time_skip_earns_and_the_long_one_grows_the_town() {
        let mut game = Jihan { state: State::new(4), clock: Clock::default() };
        game.step(Touch::default());
        game.state.put(0, 0, 0);
        for which in 0..3 {
            let before = (game.state.time, game.state.owned());
            game.act(SKIP + which);
            assert!(game.state.time - before.0 >= SKIPS[which as usize] - 1.0);
            assert!(game.state.haul.is_some());
        }
        assert!(game.state.owned() >= 2);
    }

    #[test]
    fn handing_the_town_over_takes_two_presses() {
        let mut game = Jihan { state: State::new(4), clock: Clock::default() };
        game.state.money = u64::MAX / 2;
        while let Some(b) = game.state.next_buys().into_iter().flatten().next() {
            game.state.buy(b);
        }
        let wait = |game: &mut Jihan, steps: u32| (0..steps).for_each(|_| game.step(Touch::default()));
        wait(&mut game, 5);
        game.state.bought_now();
        (0..3).for_each(|_| game.act(MOVE_ON));
        assert_eq!(game.state.leaving, 0, "買った勢いの連打では構えもしない");
        wait(&mut game, 70);
        (0..3).for_each(|_| game.act(MOVE_ON));
        assert_eq!(game.state.town, 0, "連打では出発しない");
        wait(&mut game, 60);
        game.act(MOVE_ON);
        assert_eq!((game.state.town, game.state.owned()), (1, 1));
    }
}
