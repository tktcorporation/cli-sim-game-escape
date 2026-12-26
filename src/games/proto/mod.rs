//! 試作 — 触って比べるための小さなゲーム。
//!
//! - 回す経営: 棚を選んで売り、東京から西へ出店する「西へ、コンビニ」
//! - 並べる放置: 相性を見つけて広がっていく「ひろがる街」
//! - 戦う放置: 武器と印を拾って技が変わる「拾う剣」、倒した将が仲間になる「いくさ絵巻」、短い一生を重ねる「千回目の勇者」
//! - 回す放置: 階を積む「自販機の塔」、引き返す深さを決める「深淵潜行」、星を割る「星環」、止まらない店の「自販機」、「もぐら」
//! - ほか: 集めて並べる「星獣」、1回で終わる「掘る」「砂」「花火」
//!
//! どれを育てるか決めるための最小の形で、選ばれたものだけを独立したゲームに
//! 切り出す。セーブは `store` の専用キーだけを使い、収録中のゲームには触れない。
//!
//! どれも指を滑らせて遊ぶので、位置は `crate::pointer` から毎フレーム読む。
//! 10 ticks/sec のままでは指への追従が遅れるため、同じ時計を `STEPS_PER_TICK`
//! に刻んだ固定ステップで進める。刻みは一定なので、シミュレーターも同じ結果になる。

pub mod away;
pub mod dig;
pub mod hanabi;
pub mod hirou;
pub mod ikusa;
pub mod jihan;
pub mod kit;
pub mod konbini;
pub mod machi;
pub mod mogura;
pub mod sand;
pub mod seiju;
pub mod seikan;
pub mod senkai;
pub mod shinen;
mod store;
pub mod tower;
pub mod ui;

use std::cell::RefCell;
use std::rc::Rc;

use ratzilla::ratatui::layout::Rect;
use ratzilla::ratatui::style::Color;
use ratzilla::ratatui::Frame;

use crate::games::{Game, GameChoice};
use crate::input::{ClickScope, ClickState, InputEvent};
use crate::pointer::{self, Pointer};
use crate::{dot_field, sound, BACK_TO_MENU};

/// 1 tick (100ms) をいくつに刻むか。60ステップ/秒になる。
pub const STEPS_PER_TICK: u32 = 6;
/// 1フレームで追いつく上限。止まっていたタブに戻った時、一気に進めない。
const MAX_STEPS_PER_FRAME: u64 = 30;

const PICK_DIG: u16 = 1;
const PICK_SAND: u16 = 2;
const PICK_HANABI: u16 = 3;
const PICK_MOGURA: u16 = 4;
const PICK_SEIJU: u16 = 5;
const PICK_JIHAN: u16 = 6;
const PICK_SEIKAN: u16 = 7;
const PICK_SHINEN: u16 = 8;
const PICK_TOWER: u16 = 9;
const PICK_HIROU: u16 = 10;
const PICK_IKUSA: u16 = 11;
const PICK_SENKAI: u16 = 12;
const PICK_MACHI: u16 = 13;
const PICK_KONBINI: u16 = 14;

const FRESH: [ui::Entry; 1] = [("西へ、コンビニ", "並べて、売って、次の街へ", Color::Rgb(255, 196, 92), PICK_KONBINI)];
const OTHERS: [ui::Entry; 13] = [
    ("街", "", Color::Rgb(150, 226, 150), PICK_MACHI),
    ("拾う剣", "", Color::Rgb(150, 190, 255), PICK_HIROU),
    ("いくさ", "", Color::Rgb(255, 128, 110), PICK_IKUSA),
    ("千回目", "", Color::Rgb(255, 214, 120), PICK_SENKAI),
    ("塔", "", Color::Rgb(255, 190, 96), PICK_TOWER),
    ("深淵潜行", "", Color::Rgb(120, 230, 190), PICK_SHINEN),
    ("星環", "", Color::Rgb(144, 240, 255), PICK_SEIKAN),
    ("もぐら", "", Color::Rgb(238, 176, 96), PICK_MOGURA),
    ("自販機", "", Color::Rgb(236, 96, 92), PICK_JIHAN),
    ("星獣", "", Color::Rgb(150, 178, 255), PICK_SEIJU),
    ("掘る", "", Color::Rgb(238, 150, 84), PICK_DIG),
    ("砂", "", Color::Rgb(84, 196, 178), PICK_SAND),
    ("花火", "", Color::Rgb(255, 120, 150), PICK_HANABI),
];
/// これ以降の操作IDは各試作のもの。
pub const ACTION_BASE: u16 = 100;

/// 1ステップぶんの入力。位置は操作を受け付ける面の中の割合 (0..1)。
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
}

/// 試作1本。`step` は 1/60 秒ぶん進める。
trait Proto {
    fn step(&mut self, touch: Touch);
    fn act(&mut self, action_id: u16);
    fn key(&mut self, key: char);
    fn save(&self);
    /// 描いて、ポインタを受け付ける範囲を返す。
    fn render(&self, f: &mut Frame, area: Rect, cs: &mut ClickState) -> Option<Rect>;
}

#[derive(Default)]
pub struct ProtoGame {
    active: Option<Box<dyn Proto>>,
    ticks: u64,
    steps_done: u64,
    seen: Pointer,
}

#[cfg(target_arch = "wasm32")]
fn seed() -> u32 {
    (js_sys::Math::random() * u32::MAX as f64) as u32
}

#[cfg(not(target_arch = "wasm32"))]
fn seed() -> u32 {
    7
}

impl ProtoGame {
    pub fn new() -> Self {
        Self { seen: pointer::poll(), ..Self::default() }
    }

    fn open(&mut self, pick: u16) -> bool {
        let seed = seed();
        self.active = Some(match pick {
            PICK_DIG => Box::new(dig::Dig::open(seed)),
            PICK_SAND => Box::new(sand::Sand::open(seed)),
            PICK_HANABI => Box::new(hanabi::Hanabi::open(seed)),
            PICK_MOGURA => Box::new(mogura::Mogura::open(seed)),
            PICK_JIHAN => Box::new(jihan::Jihan::open(seed)),
            PICK_SEIKAN => Box::new(seikan::Seikan::open(seed)),
            PICK_SHINEN => Box::new(shinen::Shinen::open(seed)),
            PICK_TOWER => Box::new(tower::Tower::open(seed)),
            PICK_SENKAI => Box::new(senkai::Senkai::open(seed)),
            PICK_KONBINI => Box::new(konbini::Konbini::open(seed)),
            PICK_MACHI => Box::new(machi::Machi::open(seed)),
            PICK_IKUSA => Box::new(ikusa::Ikusa::open(seed)),
            PICK_HIROU => Box::new(hirou::Hirou::open(seed)),
            PICK_SEIJU => Box::new(seiju::Seiju::open(seed)),
            _ => return false,
        });
        sound::play(sound::SELECT);
        true
    }

    fn close(&mut self) {
        if let Some(game) = self.active.take() {
            game.save();
        }
        pointer::capture(None);
        dot_field::hide();
    }

    /// 時計が進んだぶんだけ固定ステップを回す。押した/離したは最初の1歩だけに渡す。
    fn catch_up(&mut self, alpha: f64) {
        let target = self.ticks * STEPS_PER_TICK as u64 + (alpha * STEPS_PER_TICK as f64) as u64;
        let now = pointer::poll();
        let Some(game) = &mut self.active else {
            (self.steps_done, self.seen) = (target, now);
            return;
        };
        let steps = target.saturating_sub(self.steps_done).min(MAX_STEPS_PER_FRAME);
        self.steps_done = target.max(self.steps_done);
        if steps == 0 {
            return;
        }
        let mut touch = Touch {
            x: now.x,
            y: now.y,
            down: now.down,
            pressed: now.presses != self.seen.presses,
            released: now.releases != self.seen.releases,
        };
        self.seen = now;
        for _ in 0..steps {
            game.step(touch);
            (touch.pressed, touch.released) = (false, false);
        }
    }
}

impl Game for ProtoGame {
    fn choice(&self) -> GameChoice {
        GameChoice::Proto
    }

    fn handle_input(&mut self, event: &InputEvent) -> bool {
        if self.active.is_none() {
            return match event {
                InputEvent::Click(ClickScope::Game(GameChoice::Proto), id) => self.open(*id),
                InputEvent::Key(c @ '1'..='9') => self.open(*c as u16 - '0' as u16),
                InputEvent::Key(c @ 'a'..='e') => self.open(PICK_HIROU + *c as u16 - 'a' as u16),
                _ => false,
            };
        }
        match event {
            // 「戻る」は試作の一覧へ。続けて別の試作を触れるようにする。
            InputEvent::Key('q') | InputEvent::Click(_, BACK_TO_MENU) => self.close(),
            InputEvent::Key(c) => self.active.as_mut().unwrap().key(*c),
            InputEvent::Click(ClickScope::Game(GameChoice::Proto), id) => self.active.as_mut().unwrap().act(*id),
            _ => return false,
        }
        true
    }

    fn tick(&mut self, delta_ticks: u32) {
        self.ticks += delta_ticks as u64;
    }

    fn set_frame_alpha(&mut self, alpha: f64) {
        self.catch_up(alpha);
    }

    fn on_leave(&mut self) {
        self.close();
    }

    fn render(&self, f: &mut Frame, area: Rect, click_state: &Rc<RefCell<ClickState>>) {
        let cs = &mut click_state.borrow_mut();
        match &self.active {
            Some(game) if area.width >= 24 && area.height >= 16 => {
                let field = game.render(f, area, cs);
                pointer::capture(field);
            }
            Some(_) => {
                pointer::capture(None);
                dot_field::hide();
            }
            None => ui::render_picker(f, area, cs, &FRESH, &OTHERS),
        }
    }
}

/// 試作のセーブだけを消す。
#[cfg(target_arch = "wasm32")]
pub fn delete_saves() {
    for key in [dig::SAVE_KEY, sand::SAVE_KEY, hanabi::SAVE_KEY, mogura::SAVE_KEY, seiju::SAVE_KEY, jihan::SAVE_KEY, seikan::SAVE_KEY, shinen::SAVE_KEY, tower::SAVE_KEY, hirou::SAVE_KEY, ikusa::SAVE_KEY, senkai::SAVE_KEY, machi::SAVE_KEY, konbini::SAVE_KEY, jihan::OLD_SAVE_KEY, machi::OLD_SAVE_KEY] {
        store::remove(key);
    }
}

/// xorshift32。シミュレーターで同じ展開を再現できるよう、種はゲームが持つ。
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    pub fn roll(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0.0 以上 1.0 未満。
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f32) as usize % n.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::{backend::TestBackend, Terminal};

    fn draw(game: &ProtoGame, w: u16, h: u16) -> (String, Rc<RefCell<ClickState>>) {
        let cs = Rc::new(RefCell::new(ClickState::new()));
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| game.render(f, f.area(), &cs)).unwrap();
        (crate::tui_inspect::buffer_text(t.backend().buffer()), cs)
    }

    #[test]
    fn every_prototype_opens_draws_at_any_size_and_returns_to_the_list() {
        for pick in FRESH.iter().chain(&OTHERS).map(|e| e.3) {
            let mut game = ProtoGame::new();
            game.handle_input(&InputEvent::Click(ClickScope::Game(GameChoice::Proto), pick));
            for (w, h) in [(33, 30), (33, 38), (65, 47), (122, 41), (163, 49), (24, 16), (20, 10)] {
                game.tick(1);
                game.set_frame_alpha(0.0);
                draw(&game, w, h);
            }
            game.handle_input(&InputEvent::Key('q'));
            assert!(game.active.is_none());
            assert!(draw(&game, 33, 30).0.contains("花火"));
        }
    }

    #[test]
    #[ignore = "人が形を見るための画面の書き出し"]
    fn dump_prototypes() {
        for pick in FRESH.iter().chain(&OTHERS).map(|e| e.3) {
            let mut game = ProtoGame::new();
            game.open(pick);
            for _ in 0..20 {
                game.tick(1);
                game.set_frame_alpha(0.0);
            }
            eprintln!("{}\n", draw(&game, 33, 34).0);
        }
    }
}
