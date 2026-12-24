//! もぐら — ルール。地面に線を引くと、もぐらがその通りに掘る。離れていても進む。
//!
//! 手の空いたもぐらは鉱脈で稼ぎ、線があれば掘りに回る。だから線を引くたびに
//! 「稼ぎを減らして先を急ぐか」を選ぶことになる。引ける線の長さには限りがあり、
//! 掘り終わると止まるので、帰る前にどこまで描いておくかが次に戻る時刻を決める。

use std::cell::Cell;

use super::world::{layer_at, surface_at, Sight, World, DOTS_PER_METER, H, HOME, RICHES, SURFACE, W};
use crate::dot_field::Rgb;
use crate::games::proto::away::HOUR;
use crate::games::proto::Touch;
use crate::sound;

pub const STEP: f64 = 1.0 / 60.0;
/// 道の点どうしの間隔 (点)。
const GAP: f32 = 2.0;
/// 掘った土から出る稼ぎ (1点ごと)。鉱脈を外した線でも手ぶらでは戻らない。
const SPOIL: f64 = 2.0;
/// 手の空いたもぐらが拾い集める稼ぎ (毎秒)。
const GLEAN: f64 = 0.05;
pub const TUNNEL: f32 = 3.4;
/// ここまで近づけば鉱脈・宝石・名所に届いたことになる。
const REACH_VEIN: f32 = 9.0;
const REACH_GEM: f32 = 7.0;
const REACH_SIGHT: f32 = 17.0;
/// 線を引き始められる、道からの近さ。
const GRAB: f32 = 13.0;
/// 留守の稼ぎが貯まる長さ。
pub const HEAP_SECS: f64 = 8.0 * HOUR;
/// 留守の間に掘り続ける長さの上限。
const AWAY_MAX: f64 = 72.0 * HOUR;
/// 名所1つごとの稼ぎの倍率。
const SIGHT_BONUS: f64 = 1.5;
const HELP: f32 = 0.35;
/// 触らなくなってから、掘っている所を映しに行くまで。
const FOLLOW_AFTER: u32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Mole,
    Claw,
    Lamp,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Mole, Tool::Claw, Tool::Lamp];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Mole => "もぐら",
            Tool::Claw => "爪",
            Tool::Lamp => "灯り",
        }
    }

    fn max(self) -> u8 {
        match self {
            Tool::Mole => 6,
            Tool::Claw => 16,
            Tool::Lamp => 8,
        }
    }
}

pub struct Node {
    pub x: f32,
    pub y: f32,
    pub parent: usize,
    /// 留守の間に掘られた道。戻った時に光らせる。
    pub fresh: bool,
}

/// これから掘る線。`from` は掘り進んだ先端。
pub struct Route {
    pub from: usize,
    pub ahead: Vec<(f32, f32)>,
    done: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Rest,
    Dig(usize),
    Mine(usize),
}

pub struct Mole {
    pub job: Job,
    pub at: usize,
    path: Vec<usize>,
    /// 向き (-1 か 1)。
    pub facing: f32,
}

/// 稼ぎを運ぶ光。見た目だけで、勘定は `earn` が済ませている。
pub struct Cart {
    pub node: usize,
    pub layer: usize,
    wait: u8,
}

pub struct Chip {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub life: f32,
    pub color: Rgb,
}

/// 留守の成果。受け取るまで画面に出しておく。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Harvest {
    pub secs: f64,
    pub coins: f64,
    pub meters: f32,
    pub sights: Vec<Sight>,
}

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Idle,
    /// 線を引いている (道の番号)。
    Draw(usize),
    Pan { x: f32, y: f32, cam: (f32, f32), moved: bool },
}

pub struct State {
    pub seed: u32,
    pub world: World,
    pub nodes: Vec<Node>,
    pub routes: Vec<Route>,
    pub moles: Vec<Mole>,
    pub carts: Vec<Cart>,
    pub chips: Vec<Chip>,
    pub coins: f64,
    pub levels: [u8; 3],
    pub found: [bool; 6],
    pub harvest: Option<Harvest>,
    /// 名所を見つけた演出 (名所, 経過ステップ)。
    pub reveal: Option<(Sight, u32)>,
    pub camera: (f32, f32),
    pub view: Cell<(f32, f32)>,
    pub clock: u32,
    /// 留守の計算と読み込みの間は音を鳴らさない。
    quiet: bool,
    hand: Hand,
    hands_off: u32,
}

impl State {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            seed,
            world: World::generate(seed),
            nodes: vec![Node { x: HOME.0, y: HOME.1, parent: 0, fresh: false }],
            routes: Vec::new(),
            moles: Vec::new(),
            carts: Vec::new(),
            chips: Vec::new(),
            coins: 0.0,
            levels: [0; 3],
            found: [false; 6],
            harvest: None,
            reveal: None,
            camera: (0.0, 0.0),
            view: Cell::new((99.0, 130.0)),
            clock: 0,
            quiet: false,
            hand: Hand::Idle,
            hands_off: 0,
        };
        // 家の下の立て坑。線を引き始める場所が最初から見えるようにする。
        let mut at = 0;
        for i in 1..=5 {
            at = s.extend(at, HOME.0, HOME.1 + i as f32 * GAP);
        }
        s.refresh();
        s
    }

    /// 読み込んだ道や強化の段数から、明かりとつながりを作り直す。
    pub fn refresh(&mut self) {
        self.world.lit.fill(0.0);
        let reach = self.sight_radius();
        for i in 0..self.nodes.len() {
            let (x, y) = (self.nodes[i].x, self.nodes[i].y);
            self.world.carve(x, y, TUNNEL);
            self.world.light(x, y, reach);
            self.touch_down(i);
        }
        for i in 0..6 {
            if self.found[i] {
                self.open_sight(i);
            }
        }
        while self.moles.len() < self.mole_count() {
            self.moles.push(Mole { job: Job::Rest, at: 0, path: Vec::new(), facing: 1.0 });
        }
        self.assign();
        for m in 0..self.moles.len() {
            self.moles[m].at = self.workplace(m);
        }
    }

    pub fn mole_count(&self) -> usize {
        // 1匹が掘っていても、もう1匹は稼げる。
        2 + self.levels[Tool::Mole as usize] as usize
    }

    pub fn sight_radius(&self) -> f32 {
        19.0 + 3.5 * self.levels[Tool::Lamp as usize] as f32
    }

    /// 引いておける線の長さの合計 (点)。
    pub fn line_max(&self) -> f32 {
        (34 + 13 * self.levels[Tool::Lamp as usize] as i32) as f32 * DOTS_PER_METER as f32
    }

    pub fn line_used(&self) -> f32 {
        self.routes.iter().map(|r| r.ahead.len() as f32 * GAP).sum()
    }

    fn claw(&self) -> f32 {
        5.2 * 1.3_f32.powi(self.levels[Tool::Claw as usize] as i32)
    }

    pub fn cost(&self, tool: Tool) -> Option<f64> {
        let n = self.levels[tool as usize];
        (n < tool.max()).then(|| {
            let n = n as i32;
            match tool {
                Tool::Mole => 60.0 * 11.0_f64.powi(n),
                Tool::Claw => 20.0 * 3.0_f64.powi(n),
                Tool::Lamp => 90.0 * 8.0_f64.powi(n),
            }
            .floor()
        })
    }

    pub fn buy(&mut self, tool: Tool) -> bool {
        let Some(cost) = self.cost(tool).filter(|&c| c <= self.coins) else { return false };
        self.coins -= cost;
        self.levels[tool as usize] += 1;
        match tool {
            Tool::Mole => self.moles.push(Mole { job: Job::Rest, at: 0, path: Vec::new(), facing: 1.0 }),
            Tool::Lamp => {
                let reach = self.sight_radius();
                for i in 0..self.nodes.len() {
                    self.world.light(self.nodes[i].x, self.nodes[i].y, reach);
                }
            }
            Tool::Claw => {}
        }
        self.assign();
        true
    }

    pub fn depth_m(&self, y: f32) -> i32 {
        ((y - SURFACE as f32) / DOTS_PER_METER as f32).max(0.0) as i32
    }

    pub fn deepest(&self) -> i32 {
        self.nodes.iter().map(|n| self.depth_m(n.y)).max().unwrap_or(0)
    }

    pub fn next_sight(&self) -> Option<Sight> {
        Sight::ALL.into_iter().find(|&s| !self.found[s as usize])
    }

    fn bonus(&self) -> f64 {
        SIGHT_BONUS.powi(self.found.iter().filter(|&&f| f).count() as i32)
    }

    fn vein_income(&self, v: usize) -> f64 {
        RICHES[self.world.veins[v].layer] * self.bonus()
    }

    /// 今の稼ぎ (毎秒)。
    pub fn income(&self) -> f64 {
        self.moles.iter().map(|m| match m.job {
            Job::Mine(v) => self.vein_income(v),
            Job::Rest => GLEAN * self.bonus(),
            Job::Dig(_) => 0.0,
        }).sum()
    }

    // ── 仕事の割り振り ────────────────────────────────────

    /// 線1本に1匹ずつ、残りは値打ちの高い鉱脈へ。それでも余れば掘りを手伝う。
    fn assign(&mut self) {
        let mut jobs: Vec<Job> = (0..self.routes.len()).map(Job::Dig).collect();
        let mut veins: Vec<usize> = (0..self.world.veins.len()).filter(|&v| self.world.veins[v].node.is_some()).collect();
        veins.sort_by_key(|&v| std::cmp::Reverse(self.world.veins[v].layer));
        jobs.extend(veins.into_iter().map(Job::Mine));
        let spare = self.moles.len().saturating_sub(jobs.len());
        for i in 0..spare {
            jobs.push(if self.routes.is_empty() { Job::Rest } else { Job::Dig(i % self.routes.len()) });
        }
        jobs.truncate(self.moles.len());
        // 今と同じ仕事が残っていれば、そのもぐらに続けさせる。
        let mut idle = Vec::new();
        for (m, mole) in self.moles.iter_mut().enumerate() {
            match jobs.iter().position(|&j| j == mole.job) {
                Some(p) => {
                    jobs.swap_remove(p);
                }
                None => idle.push(m),
            }
        }
        for (m, job) in idle.into_iter().zip(jobs) {
            self.moles[m].job = job;
        }
    }

    /// そのもぐらが居るべき道の点。
    fn workplace(&self, m: usize) -> usize {
        match self.moles[m].job {
            Job::Rest => 0,
            Job::Mine(v) => self.world.veins[v].node.unwrap_or(0),
            Job::Dig(r) => {
                let mut at = self.routes[r].from;
                // 手伝いは先頭の後ろに並ぶ。
                let rank = self.moles[..m].iter().filter(|o| o.job == Job::Dig(r)).count();
                for _ in 0..rank * 4 {
                    at = self.nodes[at].parent;
                }
                at
            }
        }
    }

    // ── 時間 ──────────────────────────────────────────────

    /// `dt` 秒ぶん掘り、稼ぐ。画面の前でも留守でも同じ計算をする。稼いだ額を返す。
    fn work(&mut self, dt: f64) -> f64 {
        let earned = self.income() * dt;
        let mut r = 0;
        while r < self.routes.len() {
            let crew = self.moles.iter().filter(|m| m.job == Job::Dig(r)).count();
            if crew > 0 {
                self.dig(r, dt as f32 * self.power(crew));
            }
            if self.routes[r].ahead.is_empty() && self.hand != Hand::Draw(r) {
                self.drop_route(r);
            } else {
                r += 1;
            }
        }
        earned
    }

    fn dig(&mut self, r: usize, mut push: f32) {
        while let Some(&(x, y)) = self.routes[r].ahead.first() {
            // 体のすぐ先の土で硬さを測る。体の下はもう掘れている。
            let from = &self.nodes[self.routes[r].from];
            let (dx, dy) = (x - from.x, y - from.y);
            let ahead = (TUNNEL + 0.8) / dx.hypot(dy).max(0.1);
            let need = GAP * self.world.hardness_at(from.x + dx * ahead, from.y + dy * ahead) - self.routes[r].done;
            if push < need {
                self.routes[r].done += push;
                return;
            }
            push -= need;
            self.routes[r].done = 0.0;
            self.routes[r].ahead.remove(0);
            let from = self.routes[r].from;
            self.routes[r].from = self.extend(from, x, y);
            self.coins += SPOIL * RICHES[layer_at(y)] * self.bonus();
        }
    }

    /// 引いてある線を掘り終えるまでの秒数。
    pub fn eta(&self) -> Option<f64> {
        (0..self.routes.len())
            .filter_map(|r| {
                let route = &self.routes[r];
                let load: f32 = route.ahead.iter().map(|&(x, y)| GAP * self.world.hardness_at(x, y + TUNNEL)).sum();
                let crew = self.moles.iter().filter(|m| m.job == Job::Dig(r)).count();
                (crew > 0).then(|| (load / self.power(crew)) as f64)
            })
            .max_by(f64::total_cmp)
    }

    fn power(&self, crew: usize) -> f32 {
        self.claw() * (1.0 + HELP * (crew - 1) as f32)
    }

    fn drop_route(&mut self, r: usize) {
        self.routes.remove(r);
        self.hand = match self.hand {
            Hand::Draw(d) if d == r => Hand::Idle,
            Hand::Draw(d) if d > r => Hand::Draw(d - 1),
            h => h,
        };
        for m in &mut self.moles {
            m.job = match m.job {
                Job::Dig(d) if d == r => Job::Rest,
                Job::Dig(d) if d > r => Job::Dig(d - 1),
                j => j,
            };
        }
        self.assign();
    }

    /// 道を1点のばす。
    fn extend(&mut self, parent: usize, x: f32, y: f32) -> usize {
        self.nodes.push(Node { x, y, parent, fresh: false });
        let at = self.nodes.len() - 1;
        self.world.carve(x, y, TUNNEL);
        let reach = self.sight_radius();
        self.world.light(x, y, reach);
        if self.touch_down(at) {
            self.assign();
        }
        at
    }

    /// その点から届く物を取る。鉱脈がつながったら true。
    fn touch_down(&mut self, at: usize) -> bool {
        let (x, y) = (self.nodes[at].x, self.nodes[at].y);
        let mut linked = false;
        for v in self.world.veins.iter_mut().filter(|v| v.node.is_none()) {
            if (v.x - x).hypot(v.y - y) < REACH_VEIN {
                v.node = Some(at);
                linked = true;
            }
        }
        let mut bursts = Vec::new();
        for g in self.world.gems.iter_mut().filter(|g| !g.taken) {
            if (g.x - x).hypot(g.y - y) < REACH_GEM {
                g.taken = true;
                bursts.push((g.x, g.y, g.layer));
            }
        }
        for (gx, gy, layer) in bursts {
            self.coins += RICHES[layer] * 25.0;
            self.burst(gx, gy, super::world::riches_color(layer), 14);
            self.say(sound::EMBER);
        }
        for i in 0..6 {
            let (sx, sy) = self.world.sights[i];
            if !self.found[i] && (sx - x).hypot(sy - y) < REACH_SIGHT {
                self.found[i] = true;
                self.open_sight(i);
                self.reveal = Some((Sight::ALL[i], 0));
                self.burst(sx, sy, Sight::ALL[i].color(), 60);
                self.say(sound::VICTORY);
            }
        }
        linked
    }

    fn say(&self, cue: &str) {
        if !self.quiet {
            sound::play(cue);
        }
    }

    fn open_sight(&mut self, i: usize) {
        let (x, y) = self.world.sights[i];
        for k in -5..=5 {
            self.world.carve(x + k as f32 * 3.0, y, 13.0 - (k as f32).abs() * 0.9);
        }
        self.world.light(x, y, 40.0);
    }

    fn burst(&mut self, x: f32, y: f32, color: Rgb, n: u32) {
        for i in 0..n {
            let a = i as f32 * 2.399;
            let v = 0.35 + 0.9 * ((i * 7 % 11) as f32 / 11.0);
            self.chips.push(Chip { x, y, vx: a.cos() * v, vy: a.sin() * v - 0.35, life: 1.0, color });
        }
        let extra = self.chips.len().saturating_sub(240);
        self.chips.drain(..extra);
    }

    /// 留守を過ごす。稼ぎは `HEAP_SECS` ぶんで頭打ち、掘るほうは線が尽きるまで続く。
    pub fn leave(&mut self, secs: f64) {
        if self.next_sight() == Some(Sight::Lake) && self.nodes.len() < 8 && self.routes.is_empty() {
            return;
        }
        self.hand = Hand::Idle;
        self.quiet = true;
        let (before, purse, had) = (self.nodes.len(), self.coins, self.found);
        let mut heap = 0.0;
        let total = secs.min(AWAY_MAX);
        let mut t = 0.0;
        while t < total && !(self.routes.is_empty() && t >= HEAP_SECS) {
            // 線が尽きたら、あとは同じ稼ぎが続くだけなのでまとめて進める。
            let dt = if self.routes.is_empty() { total.min(HEAP_SECS) - t } else { 2.0 };
            let earned = self.work(dt);
            if t < HEAP_SECS {
                heap += earned;
            }
            t += dt;
        }
        heap += self.coins - purse;
        self.coins = purse;
        for n in &mut self.nodes[before..] {
            n.fresh = true;
        }
        self.chips.clear();
        self.quiet = false;
        self.reveal = None;
        let mut h = self.harvest.take().unwrap_or_default();
        h.secs += secs;
        h.coins += heap;
        h.meters += (self.nodes.len() - before) as f32 * GAP / DOTS_PER_METER as f32;
        h.sights.extend(Sight::ALL.into_iter().filter(|&s| self.found[s as usize] && !had[s as usize]));
        self.harvest = Some(h);
        self.resume();
    }

    /// 戻ってきた時の構え。もぐらは持ち場に着き、画面は掘っている所を映す。
    pub fn resume(&mut self) {
        for m in 0..self.moles.len() {
            self.moles[m].at = self.workplace(m);
            self.moles[m].path.clear();
        }
        self.hands_off = FOLLOW_AFTER;
        let deepest = self.nodes.iter().max_by(|a, b| a.y.total_cmp(&b.y)).map(|n| (n.x, n.y));
        if let Some((x, y)) = self.spotlight().or(deepest) {
            self.camera = self.centered(x, y);
        }
    }

    pub fn collect(&mut self) -> bool {
        let Some(h) = self.harvest.take() else { return false };
        self.coins += h.coins;
        for n in &mut self.nodes {
            n.fresh = false;
        }
        if let Some(&s) = h.sights.last() {
            self.reveal = Some((s, 0));
        }
        self.assign();
        sound::play(if h.sights.is_empty() { sound::LEVEL_UP } else { sound::VICTORY });
        true
    }

    /// 1/60 秒進める。
    pub fn step(&mut self, touch: Touch) {
        self.clock = self.clock.wrapping_add(1);
        self.handle(touch);
        if self.harvest.is_none() {
            self.coins += self.work(STEP);
        }
        self.animate();
        self.aim_camera();
    }

    // ── 指 ────────────────────────────────────────────────

    fn handle(&mut self, touch: Touch) {
        let (vw, vh) = self.view.get();
        let (sx, sy) = (touch.x * vw, touch.y * vh);
        let (x, y) = (sx + self.camera.0, sy + self.camera.1);
        self.hands_off = if touch.down { 0 } else { self.hands_off.saturating_add(1) };
        if touch.pressed {
            self.hand = match self.grab(x, y) {
                Some(r) => Hand::Draw(r),
                None => Hand::Pan { x: sx, y: sy, cam: self.camera, moved: false },
            };
        }
        match self.hand {
            Hand::Draw(r) if touch.down => {
                self.draw_to(r, x, y);
                // 端まで引いたら画面のほうが動き、続きを引ける。
                let edge = 14.0;
                let push = |at: f32, max: f32| if at > max - edge { 1.1 } else if at < edge { -1.1 } else { 0.0 };
                self.camera.0 += push(sx, vw);
                self.camera.1 += push(sy, vh);
                self.clamp_camera();
            }
            Hand::Pan { x: px, y: py, cam, moved } if touch.down => {
                let (dx, dy) = (sx - px, sy - py);
                let moved = moved || dx.hypot(dy) > 4.0;
                self.hand = Hand::Pan { x: px, y: py, cam, moved };
                if moved {
                    self.camera = (cam.0 - dx, cam.1 - dy);
                    self.clamp_camera();
                }
            }
            _ => {}
        }
        if touch.released {
            if let Hand::Draw(r) = self.hand {
                self.hand = Hand::Idle;
                if self.routes.get(r).is_some_and(|r| r.ahead.is_empty()) {
                    self.drop_route(r);
                }
            }
            self.hand = Hand::Idle;
        }
    }

    /// 触れた所から線を引けるなら、その線の番号。線の先に触れたら続きを引く。
    fn grab(&mut self, x: f32, y: f32) -> Option<usize> {
        let tip = |r: &Route| r.ahead.last().copied().unwrap_or((self.nodes[r.from].x, self.nodes[r.from].y));
        let near_tip = self
            .routes
            .iter()
            .enumerate()
            .map(|(i, r)| (i, (tip(r).0 - x).hypot(tip(r).1 - y)))
            .filter(|&(_, d)| d < GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((r, _)) = near_tip {
            return Some(r);
        }
        let (from, d) = self.nodes.iter().enumerate().map(|(i, n)| (i, (n.x - x).hypot(n.y - y))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (d < GRAB && self.routes.len() < self.moles.len()).then(|| {
            self.routes.push(Route { from, ahead: Vec::new(), done: 0.0 });
            self.routes.len() - 1
        })
    }

    /// 線の先を指まで伸ばす。指が線の上を戻ったら、そこまで消す。
    pub fn draw_to(&mut self, r: usize, x: f32, y: f32) {
        let x = x.clamp(6.0, W as f32 - 7.0);
        let y = y.clamp(surface_at(x) + 5.0, H as f32 - 12.0);
        let route = &self.routes[r];
        let n = route.ahead.len();
        if n > 8 {
            if let Some(back) = route.ahead[..n - 6].iter().position(|p| (p.0 - x).hypot(p.1 - y) < 3.0) {
                self.routes[r].ahead.truncate(back + 1);
                return;
            }
        }
        let mut left = self.line_max() - self.line_used();
        loop {
            let route = &mut self.routes[r];
            let (px, py) = route.ahead.last().copied().unwrap_or((self.nodes[route.from].x, self.nodes[route.from].y));
            let d = (x - px).hypot(y - py);
            if d < GAP || left < GAP {
                break;
            }
            // セーブと同じ細かさに丸め、開き直しても同じ道になるようにする。
            let snap = |v: f32| (v * 10.0).round() / 10.0;
            route.ahead.push((snap(px + (x - px) / d * GAP), snap(py + (y - py) / d * GAP)));
            left -= GAP;
        }
        self.assign();
    }

    /// 保存してあった線を引き直す。
    pub fn restore_line(&mut self, from: usize, ahead: Vec<(f32, f32)>) {
        self.routes.push(Route { from, ahead, done: 0.0 });
        self.assign();
    }

    /// 指を使わずに線を引く (自動プレイ用)。
    #[cfg(test)]
    pub fn plan(&mut self, from: usize, points: &[(f32, f32)]) {
        self.restore_line(from, Vec::new());
        for &(x, y) in points {
            self.draw_to(self.routes.len() - 1, x, y);
        }
    }

    pub fn drawing(&self) -> bool {
        matches!(self.hand, Hand::Draw(_))
    }

    pub fn scroll(&mut self, dy: f32) {
        self.hands_off = 0;
        self.camera.1 += dy;
        self.clamp_camera();
    }

    // ── 見た目の動き ──────────────────────────────────────

    /// 今いちばん見せたい所。
    fn spotlight(&self) -> Option<(f32, f32)> {
        if let Some((s, _)) = self.reveal {
            return Some(self.world.sights[s as usize]);
        }
        if let Some(&s) = self.harvest.as_ref().and_then(|h| h.sights.last()) {
            return Some(self.world.sights[s as usize]);
        }
        let node = self.routes.last().map(|r| r.from).or_else(|| (self.harvest.is_some()).then(|| self.nodes.len() - 1))?;
        Some((self.nodes[node].x, self.nodes[node].y))
    }

    fn centered(&self, x: f32, y: f32) -> (f32, f32) {
        let (vw, vh) = self.view.get();
        (x - vw / 2.0, y - vh * 0.45)
    }

    fn aim_camera(&mut self) {
        let wanted = self.reveal.is_some() || self.hands_off > FOLLOW_AFTER;
        if let Some((x, y)) = self.spotlight().filter(|_| wanted && self.hand == Hand::Idle) {
            let (tx, ty) = self.centered(x, y);
            self.camera.0 += (tx - self.camera.0) * 0.06;
            self.camera.1 += (ty - self.camera.1) * 0.06;
        }
        self.clamp_camera();
    }

    fn clamp_camera(&mut self) {
        let (vw, vh) = self.view.get();
        let spare = W as f32 - vw;
        self.camera.0 = if spare <= 0.0 { spare / 2.0 } else { self.camera.0.clamp(0.0, spare) };
        self.camera.1 = self.camera.1.clamp(0.0, (H as f32 - vh).max(0.0));
    }

    fn animate(&mut self) {
        for m in 0..self.moles.len() {
            if !self.clock.is_multiple_of(2) {
                break;
            }
            let goal = self.workplace(m);
            let mole = &mut self.moles[m];
            if mole.path.first() != Some(&goal) && mole.at != goal {
                mole.path = way(&self.nodes, mole.at, goal);
            }
            if let Some(next) = mole.path.pop() {
                let dx = self.nodes[next].x - self.nodes[mole.at].x;
                if dx.abs() > 0.4 {
                    mole.facing = dx.signum();
                }
                mole.at = next;
            }
        }
        if self.clock.is_multiple_of(80) {
            for m in 0..self.moles.len() {
                if let Job::Mine(v) = self.moles[m].job {
                    if self.carts.len() < 60 && self.moles[m].path.is_empty() {
                        self.carts.push(Cart { node: self.moles[m].at, layer: self.world.veins[v].layer, wait: (m * 9 % 60) as u8 });
                    }
                }
            }
        }
        for c in &mut self.carts {
            if c.wait > 0 {
                c.wait -= 1;
            } else {
                c.node = self.nodes[c.node].parent;
            }
        }
        self.carts.retain(|c| c.node != 0);
        if self.clock.is_multiple_of(5) {
            for r in 0..self.routes.len() {
                if let Some(&(x, y)) = self.routes[r].ahead.first().filter(|_| self.harvest.is_none()) {
                    let shade = super::world::index(x as i32, y as i32).map_or([0.4; 3], |i| self.world.shade[i]);
                    let k = (self.clock / 5) as f32;
                    self.chips.push(Chip { x, y, vx: (k * 2.4).sin() * 0.5, vy: -0.25 - 0.3 * (k * 1.7).cos().abs(), life: 0.7, color: shade.map(|c| c * 1.7) });
                }
            }
        }
        for c in &mut self.chips {
            c.x += c.vx;
            c.y += c.vy;
            c.vy += 0.03;
            c.life -= 0.022;
        }
        self.chips.retain(|c| c.life > 0.0);
        if let Some((_, age)) = &mut self.reveal {
            *age += 1;
            if *age > 260 {
                self.reveal = None;
            }
        }
    }

    pub fn layer_of(&self, node: usize) -> usize {
        layer_at(self.nodes[node].y)
    }
}

/// 道の上を `from` から `to` へ行く順路。後ろから取り出して歩く。
fn way(nodes: &[Node], from: usize, to: usize) -> Vec<usize> {
    let climb = |mut n: usize| {
        let mut out = vec![n];
        while n != 0 {
            n = nodes[n].parent;
            out.push(n);
        }
        out
    };
    let (up, mut down) = (climb(from), climb(to));
    let mut shared = 0;
    while shared < up.len().min(down.len()) && up[up.len() - 1 - shared] == down[down.len() - 1 - shared] {
        shared += 1;
    }
    down.truncate(down.len() - shared);
    // 分かれ道までは上り、そこから下る。
    down.extend(up[..=up.len() - shared].iter().rev());
    down.pop();
    down
}
