//! 指で触って遊ぶ点描のゲーム (もぐら・自販機・星環) が共有する土台。
//!
//! 指を滑らせて遊ぶので、位置は `crate::pointer` から毎フレーム読む。
//! 10 ticks/sec のままでは指への追従が遅れるため、同じ時計を `STEPS_PER_TICK`
//! に刻んだ固定ステップで進める。刻みは一定なので、シミュレーターも同じ結果になる。

pub mod away;
pub mod store;
pub mod ui;

use crate::pointer::{self, Pointer};

/// 1 tick (100ms) をいくつに刻むか。60ステップ/秒になる。
const STEPS_PER_TICK: u32 = 6;
/// 1フレームで追いつく上限。止まっていたタブに戻った時、一気に進めない。
/// 止まっていた間のぶんは、各ゲームが留守としてまとめて進める。
const MAX_STEPS_PER_FRAME: u64 = 30;
pub const SECOND: u32 = 60;

/// 1ステップぶんの入力。位置は操作を受け付ける面の中の割合 (0..1)。
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
}

/// 10 ticks/sec の時計を、60ステップ/秒の足取りに変える。
pub struct Stepper {
    ticks: u64,
    done: u64,
    seen: Pointer,
}

impl Default for Stepper {
    fn default() -> Self {
        Self { ticks: 0, done: 0, seen: pointer::poll() }
    }
}

impl Stepper {
    pub fn tick(&mut self, delta_ticks: u32) {
        self.ticks += delta_ticks as u64;
    }

    /// 時計が進んだぶんのステップの入力。押した/離したは最初の1歩だけに渡す。
    pub fn steps(&mut self, alpha: f64) -> impl Iterator<Item = Touch> {
        let target = self.ticks * STEPS_PER_TICK as u64 + (alpha * STEPS_PER_TICK as f64) as u64;
        let steps = target.saturating_sub(self.done).min(MAX_STEPS_PER_FRAME);
        self.done = target.max(self.done);
        let mut touch = Touch::default();
        if steps > 0 {
            let now = pointer::poll();
            touch = Touch {
                x: now.x,
                y: now.y,
                down: now.down,
                pressed: now.presses != self.seen.presses,
                released: now.releases != self.seen.releases,
            };
            self.seen = now;
        }
        (0..steps).map(move |i| Touch { pressed: touch.pressed && i == 0, released: touch.released && i == 0, ..touch })
    }
}

/// 新しく始める時の種。
#[cfg(target_arch = "wasm32")]
pub fn seed() -> u32 {
    (js_sys::Math::random() * u32::MAX as f64) as u32
}

#[cfg(not(target_arch = "wasm32"))]
pub fn seed() -> u32 {
    7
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
