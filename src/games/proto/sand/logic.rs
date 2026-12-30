//! 砂 — ルール。色の砂玉を落とし、同じ色が左の壁から右の壁までつながると消える。
//!
//! 粒は1つずつ崩れるので、消えた後に上の砂がどう流れるかが次の一手になる。
//! 時間に追われず、判断は「どこに落とすか」だけに絞る。

use std::cell::Cell;

use crate::games::proto::{Rng, Touch};
use crate::sound;

pub const W: i32 = 96;
/// あふれの線 (上からの点)。ここより上に砂が残ると終わる。
pub const LINE: i32 = 30;
/// 持っている砂玉の高さ。
pub const HAND_Y: f32 = 14.0;
/// どの色ともつながる虹の砂。連鎖のご褒美。
pub const RAINBOW: u8 = 7;
pub const COLORS: usize = 5;
pub const FLASH_STEPS: u32 = 26;
/// 次に消えるまでがこの間なら連鎖が続く。
const CHAIN_STEPS: u32 = 110;
const OVERFLOW_STEPS: u32 = 100;
const RESTART_GUARD: u32 = 45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub color: u8,
    pub r: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Falling {
    pub ball: Ball,
    pub x: f32,
    pub y: f32,
    speed: f32,
}

#[derive(Clone, Debug)]
pub struct Flash {
    pub cells: Vec<u32>,
    pub age: u32,
    pub gained: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub life: f32,
    pub color: u8,
}

#[derive(Clone)]
pub struct State {
    pub h: i32,
    /// 0 は空。1〜5 が色、`RAINBOW` が虹。
    pub grain: Vec<u8>,
    /// 粒ごとの明るさのむら。粒と一緒に動くので、砂が流れて見える。
    pub shade: Vec<u8>,
    pub queue: [Ball; 3],
    pub hand: Ball,
    pub aim: f32,
    aim_goal: f32,
    pub falling: Option<Falling>,
    pub flash: Option<Flash>,
    pub sparks: Vec<Spark>,
    pub chain: u32,
    since_clear: u32,
    pub best_chain: u32,
    pub score: u32,
    pub best: u32,
    /// この回を始めた時の自己ベスト。
    beaten: u32,
    /// それを超えたか。
    pub record: bool,
    pub clears: u32,
    pub drops: u32,
    /// 直前に消した点数と、それを見せておく残り。
    pub gained: (u32, u32),
    overflow: u32,
    pub over: Option<u32>,
    pub clock: u32,
    /// 着地の揺れの残り。
    pub thud: u32,
    /// 描ける高さ (点)。描画側が決め、次の1回を始める時に盤の高さになる。
    pub room: Cell<i32>,
    /// 指を受け付ける面の幅 (点)。盤はその中央にある。
    pub field_w: Cell<f32>,
    last_x: f32,
    rng: Rng,
}

impl State {
    pub fn new(seed: u32, best: u32) -> Self {
        let blank = Ball { color: 1, r: 9.0 };
        let mut s = Self {
            h: 0,
            grain: Vec::new(),
            shade: Vec::new(),
            queue: [blank; 3],
            hand: blank,
            aim: W as f32 / 2.0,
            aim_goal: W as f32 / 2.0,
            falling: None,
            flash: None,
            sparks: Vec::new(),
            chain: 0,
            since_clear: CHAIN_STEPS,
            best_chain: 0,
            score: 0,
            best,
            beaten: best,
            record: false,
            clears: 0,
            drops: 0,
            gained: (0, 0),
            overflow: 0,
            over: None,
            clock: 0,
            thud: 0,
            room: Cell::new(150),
            field_w: Cell::new(W as f32),
            last_x: 0.5,
            rng: Rng::new(seed),
        };
        s.restart();
        s
    }

    pub fn restart(&mut self) {
        self.h = self.room.get().clamp(110, 192);
        let size = (W * self.h) as usize;
        self.grain = vec![0; size];
        self.shade = vec![0; size];
        self.falling = None;
        self.flash = None;
        self.sparks.clear();
        (self.chain, self.best_chain, self.score, self.clears, self.drops) = (0, 0, 0, 0, 0);
        self.since_clear = CHAIN_STEPS;
        self.beaten = self.best;
        (self.gained, self.overflow, self.over, self.record) = ((0, 0), 0, None, false);
        self.queue = [self.roll(), self.roll(), self.roll()];
        self.hand = self.roll();
    }

    /// まだ1つも落としていないあいだだけ、画面の広さに盤を合わせ直す。
    fn fit(&mut self) {
        if self.drops == 0 && self.falling.is_none() && self.h != self.room.get().clamp(110, 192) {
            let keep = (self.queue, self.hand);
            self.restart();
            (self.queue, self.hand) = keep;
        }
    }

    pub fn color_count(&self) -> usize {
        3 + usize::from(self.clears >= 6) + usize::from(self.clears >= 18)
    }

    fn roll(&mut self) -> Ball {
        let color = 1 + self.rng.below(self.color_count()) as u8;
        Ball { color, r: self.rng.range(8.0, 13.0) }
    }

    pub fn cell(&self, x: i32, y: i32) -> Option<usize> {
        ((0..W).contains(&x) && (0..self.h).contains(&y)).then(|| (y * W + x) as usize)
    }

    // ── 操作 ──────────────────────────────────────────────

    pub fn nudge(&mut self, dx: f32) {
        self.aim_goal = (self.aim_goal + dx).clamp(0.0, W as f32);
    }

    pub fn drop_ball(&mut self) -> bool {
        if self.falling.is_some() || self.over.is_some() {
            return false;
        }
        let r = self.hand.r;
        self.aim = self.aim_goal.clamp(r, W as f32 - r);
        self.falling = Some(Falling { ball: self.hand, x: self.aim, y: HAND_Y, speed: 0.6 });
        self.hand = self.queue[0];
        self.queue = [self.queue[1], self.queue[2], self.roll()];
        self.drops += 1;
        true
    }

    pub fn step(&mut self, touch: Touch) {
        if let Some(age) = self.over {
            if touch.pressed && age > RESTART_GUARD {
                self.restart();
            }
        } else {
            // 指が動いた時だけ合わせる。キーで動かした位置を、止まった指が戻さない。
            if touch.down || touch.x != self.last_x {
                let fw = self.field_w.get();
                self.aim_goal = (touch.x * fw - (fw - W as f32) / 2.0).clamp(0.0, W as f32);
                self.last_x = touch.x;
            }
            if touch.released {
                self.drop_ball();
            }
        }
        self.advance();
    }

    /// 1/60 秒進める。
    pub fn advance(&mut self) {
        self.clock += 1;
        self.fit();
        self.thud = self.thud.saturating_sub(1);
        self.gained.1 = self.gained.1.saturating_sub(1);
        let r = self.hand.r;
        self.aim += (self.aim_goal.clamp(r, W as f32 - r) - self.aim) * 0.45;
        self.sparks.retain_mut(|p| {
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.05;
            p.life -= 1.0 / 34.0;
            p.life > 0.0
        });
        if let Some(age) = &mut self.over {
            *age += 1;
            return;
        }
        // 消える瞬間は盤を止め、何が起きたかを見せる。
        if self.flash.is_some() {
            self.advance_flash();
            return;
        }
        self.since_clear = self.since_clear.saturating_add(1);
        if self.since_clear > CHAIN_STEPS {
            self.chain = 0;
        }
        self.fall();
        let moved = self.settle(self.clock) | self.settle(self.clock + 1);
        if self.clock.is_multiple_of(4) {
            self.look_for_bridge();
        }
        self.watch_overflow(moved);
    }

    fn fall(&mut self) {
        let Some(mut b) = self.falling else { return };
        b.speed = (b.speed + 0.16).min(4.2);
        let mut left = b.speed;
        while left > 0.0 {
            let go = left.min(1.0);
            if self.touches(b.x, b.y + go, b.ball.r) {
                self.crumble(b);
                self.falling = None;
                return;
            }
            b.y += go;
            left -= go;
        }
        self.falling = Some(b);
    }

    fn disc(r: f32) -> impl Iterator<Item = (i32, i32)> {
        let reach = r.ceil() as i32;
        (-reach..=reach)
            .flat_map(move |dy| (-reach..=reach).map(move |dx| (dx, dy)))
            .filter(move |(dx, dy)| ((dx * dx + dy * dy) as f32) <= r * r)
    }

    fn touches(&self, x: f32, y: f32, r: f32) -> bool {
        Self::disc(r).any(|(dx, dy)| {
            let (cx, cy) = (x as i32 + dx, y as i32 + dy);
            cy >= self.h || self.cell(cx, cy).is_some_and(|i| self.grain[i] != 0)
        })
    }

    /// 砂玉が着いて、粒に戻る。
    fn crumble(&mut self, b: Falling) {
        for (dx, dy) in Self::disc(b.ball.r) {
            let Some(i) = self.cell(b.x as i32 + dx, b.y as i32 + dy) else { continue };
            if self.grain[i] == 0 {
                self.grain[i] = b.ball.color;
                self.shade[i] = (self.rng.roll() >> 24) as u8;
            }
        }
        for _ in 0..10 {
            let vx = self.rng.range(-1.0, 1.0);
            let vy = self.rng.range(-1.0, -0.2);
            self.sparks.push(Spark { x: b.x, y: b.y + b.ball.r, vx, vy, life: 0.7, color: b.ball.color });
        }
        self.thud = 8;
        sound::play(sound::SAND);
    }

    /// 粒を1段落とす。下が空なら真下へ、塞がっていれば空いている斜め下へ。
    fn settle(&mut self, phase: u32) -> bool {
        let w = W as usize;
        let mut moved = false;
        for y in (0..self.h as usize - 1).rev() {
            let leftward = !(y as u32 + phase).is_multiple_of(2);
            for k in 0..w {
                let x = if leftward { w - 1 - k } else { k };
                let i = y * w + x;
                if self.grain[i] == 0 {
                    continue;
                }
                let below = i + w;
                let first = if leftward { -1 } else { 1 };
                let to = if self.grain[below] == 0 {
                    Some(below)
                } else {
                    [first, -first].into_iter().find_map(|d| {
                        let nx = x as i32 + d;
                        (0..W).contains(&nx).then(|| (below as i32 + d) as usize).filter(|&j| {
                            self.grain[j] == 0 && self.grain[j - w] == 0
                        })
                    })
                };
                if let Some(j) = to {
                    self.grain.swap(i, j);
                    self.shade.swap(i, j);
                    moved = true;
                }
            }
        }
        moved
    }

    /// 左右の壁をつないでいる `color` のひと続き。壁に触れていても、つながって
    /// いない砂は含めない。
    fn bridge(&self, color: u8) -> Option<Vec<u32>> {
        let w = W as usize;
        let mut seen = vec![false; self.grain.len()];
        (0..self.h as usize).find_map(|y| self.bridge_from(y * w, color, &mut seen))
    }

    fn bridge_from(&self, start: usize, color: u8, seen: &mut [bool]) -> Option<Vec<u32>> {
        let w = W as usize;
        let same = |i: usize| self.grain[i] == color || self.grain[i] == RAINBOW;
        if seen[start] || !same(start) {
            return None;
        }
        seen[start] = true;
        let (mut out, mut stack) = (Vec::new(), vec![start]);
        let (mut reached, mut pure) = (false, false);
        while let Some(i) = stack.pop() {
            out.push(i as u32);
            pure |= self.grain[i] == color;
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            reached |= x == W - 1;
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                if let Some(j) = self.cell(x + dx, y + dy).filter(|&j| !seen[j] && same(j)) {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        (reached && pure).then_some(out)
    }

    fn look_for_bridge(&mut self) {
        let mut cells: Vec<u32> = (1..=self.color_count() as u8).filter_map(|c| self.bridge(c)).flatten().collect();
        if cells.is_empty() {
            return;
        }
        cells.sort_unstable();
        cells.dedup();
        self.chain += 1;
        self.best_chain = self.best_chain.max(self.chain);
        self.clears += 1;
        let gained = cells.len() as u32 * self.chain;
        self.flash = Some(Flash { cells, age: 0, gained });
        self.gained = (gained, 100);
        sound::play(if self.chain > 1 { sound::CRITICAL } else { sound::LEVEL_UP });
    }

    fn advance_flash(&mut self) {
        let Some(flash) = &mut self.flash else { return };
        flash.age += 1;
        if flash.age < FLASH_STEPS {
            return;
        }
        let flash = self.flash.take().unwrap();
        for (n, &i) in flash.cells.iter().enumerate() {
            let i = i as usize;
            if n % 9 == 0 && self.sparks.len() < 260 {
                let (x, y) = ((i % W as usize) as f32, (i / W as usize) as f32);
                let (vx, vy) = (self.rng.range(-0.7, 0.7), self.rng.range(-1.4, 0.0));
                self.sparks.push(Spark { x, y, vx, vy, life: 1.0, color: self.grain[i] });
            }
            self.grain[i] = 0;
        }
        self.score += flash.gained;
        self.since_clear = 0;
        if self.score > self.best {
            self.record = self.beaten > 0;
            self.best = self.score;
        }
        // 2連鎖からは、どの色にもつながる虹の砂玉が手に来る。
        if self.chain >= 2 {
            self.hand = Ball { color: RAINBOW, r: 11.0 };
        }
        sound::play(sound::EMBER);
    }

    fn watch_overflow(&mut self, moved: bool) {
        let above = self.grain[..(LINE * W) as usize].iter().any(|&g| g != 0);
        self.overflow = if above && !moved { self.overflow + 3 } else if above { self.overflow + 1 } else { 0 };
        if self.overflow >= OVERFLOW_STEPS * 3 {
            self.over = Some(0);
            sound::play(sound::DEFEAT);
        }
    }

    /// あふれるまでの近さ (0..1)。線を光らせるのに使う。
    pub fn danger(&self) -> f32 {
        (self.overflow as f32 / (OVERFLOW_STEPS * 3) as f32).min(1.0)
    }

    /// 一番高い砂の、上からの点。
    pub fn peak(&self) -> i32 {
        self.grain.iter().position(|&g| g != 0).map_or(self.h, |i| i as i32 / W)
    }

    /// 動いているものが無く、次の一手を待っているか。
    #[cfg(test)]
    pub fn at_rest(&self) -> bool {
        self.falling.is_none() && self.flash.is_none() && self.since_clear > 30 && !self.clone().settle(0)
    }
}
