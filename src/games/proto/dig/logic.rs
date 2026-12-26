//! 掘る — ルール。息が続くあいだ掘り、鉱石を抱えて家へ帰る。
//!
//! 判断は1つ、「もう少し行くか、戻るか」。それを毎秒迫るために、鞄が重いほど
//! 帰りは遅くなり、帰るのに要る時間を常に見せる。掘った道は次の潜りにも残る
//! ので、1回ごとに深い所が近くなる。

use std::cell::Cell;
use std::collections::VecDeque;

use crate::dot_field::Rgb;
use crate::games::proto::{Rng, Touch};
use crate::sound;

use super::world::{index, surface_at, Ground, Ore, World, CORE_DEPTH, DOTS_PER_METER, H, HOME_X, SURFACE, W};

pub const STEPS_PER_SEC: f32 = 60.0;
/// 掘り手の半径。掘った道の幅はこの2倍になる。
pub const BODY: f32 = 4.6;
/// 帰り道を探す升目の大きさ (点)。
const PATH_CELL: i32 = 4;
const PATH_W: i32 = W / PATH_CELL;
const PATH_H: i32 = H / PATH_CELL;
const FAR: u16 = u16::MAX;
/// 気を失ってから家で目を覚ますまで。
pub const FAINT_STEPS: u32 = 80;
const KEY_STEPS: u32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Drill,
    Tank,
    Bag,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Drill, Tool::Tank, Tool::Bag];
    const COSTS: [[u32; 5]; 3] = [[14, 56, 170, 440, 900], [10, 44, 140, 360, 760], [10, 40, 120, 300, 640]];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Drill => "ドリル",
            Tool::Tank => "空気",
            Tool::Bag => "鞄",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Home,
    Dive,
    Faint(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Core {
    Buried,
    Carried,
    Home,
}

/// 飛び散る土や火花。
pub struct Chip {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub life: f32,
    pub color: Rgb,
}

pub struct State {
    pub seed: u32,
    pub world: World,
    pub x: f32,
    pub y: f32,
    /// 向いている方向 (単位ベクトル)。
    pub dir: (f32, f32),
    pub air: f32,
    pub cargo: Vec<Ore>,
    pub coins: u32,
    pub levels: [u8; 3],
    pub phase: Phase,
    pub core: Core,
    pub dives: u32,
    pub best_depth: u32,
    /// 核を持ち帰った時の、潜った回数。
    pub cleared_at: Option<u32>,
    pub homing: bool,
    pub chips: Vec<Chip>,
    pub clock: u32,
    /// 今、土を削っているか。描画の振動とドリルの回転に使う。
    pub grinding: bool,
    /// 硬い岩に阻まれてからの残り。画面で「岩だ」と伝える。
    pub blocked: u32,
    /// 鞄がいっぱいで拾えなかったことを伝える残り。
    pub full_notice: u32,
    /// 気を失って落とした鉱石の数。
    pub lost: usize,
    pub camera: (f32, f32),
    /// 画面に映る広さ (点)。描画側が決めて、カメラと指の位置の計算に使う。
    pub view: Cell<(f32, f32)>,
    paths: Vec<u16>,
    paths_stale: bool,
    key_push: (f32, f32, u32),
    sell_wait: u32,
    slide_side: f32,
    rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            seed,
            world: World::generate(seed),
            x: HOME_X,
            y: SURFACE as f32 - BODY,
            dir: (0.0, 1.0),
            air: 0.0,
            cargo: Vec::new(),
            coins: 0,
            levels: [0; 3],
            phase: Phase::Home,
            core: Core::Buried,
            dives: 0,
            best_depth: 0,
            cleared_at: None,
            homing: false,
            chips: Vec::new(),
            clock: 0,
            grinding: false,
            blocked: 0,
            full_notice: 0,
            lost: 0,
            camera: (0.0, 0.0),
            view: Cell::new((99.0, 156.0)),
            paths: Vec::new(),
            paths_stale: true,
            key_push: (0.0, 0.0, 0),
            sell_wait: 0,
            slide_side: 1.0,
            rng: Rng::new(seed ^ 0xD16),
        };
        s.air = s.air_max();
        s.refresh_paths();
        s.camera = s.camera_goal();
        s
    }

    fn level(&self, tool: Tool) -> u8 {
        self.levels[tool as usize]
    }

    pub fn cost(&self, tool: Tool) -> Option<u32> {
        Tool::COSTS[tool as usize].get(self.level(tool) as usize).copied()
    }

    pub fn air_max(&self) -> f32 {
        17.0 + 7.0 * self.level(Tool::Tank) as f32
    }

    pub fn bag_max(&self) -> usize {
        5 + 3 * self.level(Tool::Bag) as usize
    }

    pub fn depth_m(&self) -> u32 {
        ((self.y - surface_at(self.x)).max(0.0) / DOTS_PER_METER as f32) as u32
    }

    pub const fn core_depth_m() -> u32 {
        (CORE_DEPTH / DOTS_PER_METER) as u32
    }

    /// 荷の重さで落ちる速さの割合。
    fn burden(&self) -> f32 {
        let load = self.cargo.len() as f32 + if self.core == Core::Carried { 5.0 } else { 0.0 };
        (1.0 - 0.05 * load).max(0.40)
    }

    /// 掘った道を進む速さ (点/ステップ)。
    fn walk_speed(&self) -> f32 {
        0.85 * self.burden()
    }

    fn drill_speed(&self, ground: Ground) -> f32 {
        0.30 * (1.0 + 0.42 * self.level(Tool::Drill) as f32) * self.burden().max(0.7) / ground.hardness()
    }

    pub fn cuts_rock(&self) -> bool {
        self.level(Tool::Drill) >= 2
    }

    /// 掘った道を通って家まで帰るのに要る秒数。
    pub fn way_home(&self) -> f32 {
        let (cx, cy) = ((self.x as i32) / PATH_CELL, (self.y as i32) / PATH_CELL);
        let near = (-2..=2)
            .flat_map(|dy| (-2..=2).map(move |dx| (cx + dx, cy + dy)))
            .filter_map(|(x, y)| self.path_at(x, y))
            .min()
            .unwrap_or(0);
        near as f32 * PATH_CELL as f32 / (self.walk_speed() * STEPS_PER_SEC)
    }

    fn path_at(&self, cx: i32, cy: i32) -> Option<u16> {
        ((0..PATH_W).contains(&cx) && (0..PATH_H).contains(&cy))
            .then(|| self.paths[(cy * PATH_W + cx) as usize])
            .filter(|&d| d != FAR)
    }

    /// 家からの道のりを、掘った道に沿って測り直す。
    fn refresh_paths(&mut self) {
        self.paths_stale = false;
        self.paths = vec![FAR; (PATH_W * PATH_H) as usize];
        let center = |c: i32| c * PATH_CELL + PATH_CELL / 2;
        let passable = |cx: i32, cy: i32| {
            let (x, y) = (center(cx), center(cy));
            y > SURFACE - 14 && [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)].iter().all(|(dx, dy)| self.world.open(x + dx, y + dy))
        };
        let start = (HOME_X as i32 / PATH_CELL, (SURFACE - BODY as i32) / PATH_CELL);
        let mut queue = VecDeque::from([start]);
        self.paths[(start.1 * PATH_W + start.0) as usize] = 0;
        while let Some((cx, cy)) = queue.pop_front() {
            let next = self.paths[(cy * PATH_W + cx) as usize] + 1;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (cx + dx, cy + dy);
                if !(0..PATH_W).contains(&nx) || !(0..PATH_H).contains(&ny) {
                    continue;
                }
                let i = (ny * PATH_W + nx) as usize;
                if self.paths[i] == FAR && passable(nx, ny) {
                    self.paths[i] = next;
                    queue.push_back((nx, ny));
                }
            }
        }
    }

    // ── 操作 ──────────────────────────────────────────────

    pub fn push_key(&mut self, dx: f32, dy: f32) {
        self.key_push = (dx, dy, KEY_STEPS);
        self.homing = false;
    }

    pub fn go_home(&mut self) {
        if self.phase == Phase::Dive {
            self.homing = true;
        }
    }

    pub fn buy(&mut self, tool: Tool) -> bool {
        let Some(cost) = self.cost(tool).filter(|&c| self.phase == Phase::Home && c <= self.coins) else {
            return false;
        };
        self.coins -= cost;
        self.levels[tool as usize] += 1;
        self.air = self.air_max();
        true
    }

    pub fn step(&mut self, touch: Touch) {
        let (vw, vh) = self.view.get();
        let mut goal = None;
        if touch.down {
            self.homing = false;
            goal = Some((self.camera.0 + touch.x * vw, self.camera.1 + touch.y * vh));
        } else if self.key_push.2 > 0 {
            goal = Some((self.x + self.key_push.0 * 30.0, self.y + self.key_push.1 * 30.0));
        }
        self.key_push.2 = self.key_push.2.saturating_sub(1);
        self.advance(goal);
    }

    /// 1/60 秒進める。`goal` は向かう場所 (地面の座標)。
    pub fn advance(&mut self, goal: Option<(f32, f32)>) {
        self.clock += 1;
        self.grinding = false;
        self.blocked = self.blocked.saturating_sub(1);
        self.full_notice = self.full_notice.saturating_sub(1);
        self.chips.retain_mut(|c| {
            c.x += c.vx;
            c.y += c.vy;
            c.vy += 0.045;
            c.life -= 1.0 / 26.0;
            c.life > 0.0
        });

        if let Phase::Faint(left) = self.phase {
            self.phase = if left == 0 { self.wake_at_home() } else { Phase::Faint(left - 1) };
        } else {
            if self.homing {
                self.follow_path_home();
            } else if let Some(goal) = goal {
                self.move_toward(goal);
            }
            self.collect();
            self.breathe();
        }
        if self.paths_stale && self.clock.is_multiple_of(8) {
            self.refresh_paths();
        }
        let want = self.camera_goal();
        self.camera.0 += (want.0 - self.camera.0) * 0.12;
        self.camera.1 += (want.1 - self.camera.1) * 0.12;
    }

    fn camera_goal(&self) -> (f32, f32) {
        let (vw, vh) = self.view.get();
        let clamp = |v: f32, view: f32, world: f32| if view >= world { (world - view) / 2.0 } else { v.clamp(0.0, world - view) };
        (clamp(self.x - vw / 2.0, vw, W as f32), clamp(self.y - vh * 0.42, vh, H as f32))
    }

    fn at_home(&self) -> bool {
        (self.x - HOME_X).abs() < 10.0 && self.y < SURFACE as f32
    }

    /// 体が触れる固い土のうち、一番硬いもの。
    fn obstacle(&self, x: f32, y: f32) -> Option<Ground> {
        let reach = BODY.ceil() as i32;
        let mut worst: Option<Ground> = None;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if (dx * dx + dy * dy) as f32 > BODY * BODY {
                    continue;
                }
                let (cx, cy) = (x as i32 + dx, y as i32 + dy);
                if self.world.solid(cx, cy) {
                    let g = self.world.ground[index(cx, cy).unwrap()];
                    if worst.is_none_or(|w| g.hardness() > w.hardness()) {
                        worst = Some(g);
                    }
                }
            }
        }
        worst
    }

    fn move_toward(&mut self, goal: (f32, f32)) {
        let (dx, dy) = (goal.0 - self.x, goal.1 - self.y);
        let dist = dx.hypot(dy);
        if dist < 1.5 {
            return;
        }
        self.dir = (dx / dist, dy / dist);
        // 掘れない岩に当たったら、向きを変えて脇へ滑る。一度選んだ側を保たないと、
        // 左右に震えるだけで岩を回り込めない。
        let side = self.slide_side;
        for turn in [0.0, 0.5, 1.0, 1.5, 2.0, -0.5, -1.0, -1.5, -2.0].map(|t: f32| t * side) {
            let (sin, cos) = turn.sin_cos();
            let dir = (self.dir.0 * cos - self.dir.1 * sin, self.dir.0 * sin + self.dir.1 * cos);
            let walk = self.walk_speed().min(dist);
            let ahead = self.obstacle(self.x + dir.0 * walk.max(1.0), self.y + dir.1 * walk.max(1.0));
            let speed = match ahead {
                None => walk,
                Some(Ground::Rock) if !self.cuts_rock() => {
                    if turn == 0.0 {
                        self.hit_rock();
                    }
                    continue;
                }
                Some(g) => {
                    self.grinding = true;
                    self.drill_speed(g).min(dist)
                }
            };
            if turn * side < 0.0 {
                self.slide_side = -side;
            }
            self.place(self.x + dir.0 * speed, self.y + dir.1 * speed);
            return;
        }
    }

    fn hit_rock(&mut self) {
        if self.blocked == 0 {
            sound::play(sound::ERROR);
            self.blocked = 40;
        }
        let (x, y) = (self.x + self.dir.0 * 6.0, self.y + self.dir.1 * 6.0);
        self.spray(x, y, [1.0, 0.86, 0.5], 1.4);
    }

    fn spray(&mut self, x: f32, y: f32, color: Rgb, power: f32) {
        if self.chips.len() < 220 {
            let (vx, vy) = (self.rng.range(-0.5, 0.5) * power, self.rng.range(-0.8, 0.1) * power);
            self.chips.push(Chip { x, y, vx, vy, life: 1.0, color });
        }
    }

    /// 体を動かし、触れた土を削る。
    fn place(&mut self, x: f32, y: f32) {
        let edge = BODY + 1.0;
        self.x = x.clamp(edge, W as f32 - edge);
        self.y = y.clamp(surface_at(self.x) - BODY, H as f32 - edge);
        let reach = BODY.ceil() as i32;
        let mut removed = 0;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if (dx * dx + dy * dy) as f32 > BODY * BODY {
                    continue;
                }
                let (cx, cy) = (self.x as i32 + dx, self.y as i32 + dy);
                if self.world.solid(cx, cy) {
                    let i = index(cx, cy).unwrap();
                    self.world.dug[i] = true;
                    removed += 1;
                    if removed % 4 == 1 {
                        self.spray(cx as f32, cy as f32, self.world.shade[i].map(|c| c * 1.7), 1.0);
                    }
                }
            }
        }
        if removed > 0 {
            self.paths_stale = true;
            if self.clock.is_multiple_of(7) {
                sound::play(sound::DRILL);
            }
        }
    }

    /// 掘った道をたどって帰る。
    fn follow_path_home(&mut self) {
        let mut left = self.walk_speed();
        while left > 0.0 {
            let (cx, cy) = (self.x as i32 / PATH_CELL, self.y as i32 / PATH_CELL);
            let best = (-2..=2_i32)
                .flat_map(|dy| (-2..=2_i32).map(move |dx| (cx + dx, cy + dy)))
                .filter_map(|(x, y)| self.path_at(x, y).map(|d| (d, x, y)))
                .min();
            let Some((d, tx, ty)) = best else { break };
            if d <= 1 {
                self.place(HOME_X, SURFACE as f32 - BODY);
                break;
            }
            let (gx, gy) = ((tx * PATH_CELL + 2) as f32, (ty * PATH_CELL + 2) as f32);
            let (dx, dy) = (gx - self.x, gy - self.y);
            let dist = dx.hypot(dy).max(0.01);
            let go = left.min(dist);
            self.dir = (dx / dist, dy / dist);
            self.place(self.x + dx / dist * go, self.y + dy / dist * go);
            left -= go.max(0.2);
        }
    }

    fn collect(&mut self) {
        let room = self.cargo.len() < self.bag_max();
        let (px, py) = (self.x, self.y);
        let touching = move |x: f32, y: f32, r: f32| (x - px).hypot(y - py) < BODY + r;
        if let Some(i) = self.world.nuggets.iter().position(|n| !n.taken && touching(n.x, n.y, 3.4)) {
            if room {
                let n = &mut self.world.nuggets[i];
                n.taken = true;
                let (ore, x, y) = (n.ore, n.x, n.y);
                self.cargo.push(ore);
                for _ in 0..14 {
                    self.spray(x, y, ore.color(), 1.6);
                }
                sound::play(sound::EMBER);
            } else if self.full_notice == 0 {
                self.full_notice = 70;
                sound::play(sound::ERROR);
            }
        }
        if self.core == Core::Buried && touching(self.world.core.0, self.world.core.1, 7.0) {
            self.core = Core::Carried;
            sound::play(sound::VICTORY);
        }
    }

    fn breathe(&mut self) {
        self.best_depth = self.best_depth.max(self.depth_m());
        if self.at_home() {
            if self.phase == Phase::Dive {
                self.phase = Phase::Home;
                self.homing = false;
                self.dives += 1;
            }
            self.air = self.air_max();
            self.sell();
            return;
        }
        if self.phase == Phase::Home {
            // 荷を下ろし終える前に出ても、残りは家に置いていく。
            while self.sell_one() {}
            self.phase = Phase::Dive;
            self.lost = 0;
        }
        if self.y < surface_at(self.x) {
            self.air = (self.air + 0.4).min(self.air_max());
            return;
        }
        let before = self.air;
        self.air -= 1.0 / STEPS_PER_SEC;
        if self.air < 5.0 && before.ceil() != self.air.ceil() {
            sound::play(sound::CLICK);
        }
        if self.air <= 0.0 {
            self.lost = self.cargo.len();
            self.cargo.clear();
            if self.core == Core::Carried {
                self.core = Core::Buried;
            }
            self.homing = false;
            self.phase = Phase::Faint(FAINT_STEPS);
            sound::play(sound::DEFEAT);
        }
    }

    fn sell(&mut self) {
        self.sell_wait = self.sell_wait.saturating_sub(1);
        if self.sell_wait == 0 && self.sell_one() {
            self.sell_wait = 7;
            sound::play(sound::EMBER);
        }
        if self.core == Core::Carried {
            self.core = Core::Home;
            self.cleared_at = Some(self.dives);
            sound::play(sound::VICTORY);
        }
    }

    fn sell_one(&mut self) -> bool {
        let Some(ore) = self.cargo.pop() else { return false };
        self.coins += ore.value();
        for _ in 0..8 {
            self.spray(self.x, self.y - 6.0, ore.color(), 1.6);
        }
        true
    }

    fn wake_at_home(&mut self) -> Phase {
        (self.x, self.y) = (HOME_X, SURFACE as f32 - BODY);
        self.air = self.air_max();
        self.dives += 1;
        Phase::Home
    }

    /// 読み込んだ直後の整え。家の前で、息を満たして始める。
    pub fn wake(&mut self) {
        self.air = self.air_max();
        self.refresh_paths();
    }

    /// 途中で閉じた時の締め。抱えていた鉱石は持ち帰ったものとして数える。
    pub fn settled_coins(&self) -> u32 {
        self.coins + self.cargo.iter().map(|o| o.value()).sum::<u32>()
    }
}
