//! いくさ絵巻 — 遊びの規則。2つの軍がぶつかり、勝つと前へ進む。
//!
//! 横は 0..100 (左が自軍)、`lane` は奥行き (0 が奥、1 が手前)。

use super::data::*;
use crate::games::proto::Rng;

const DEARER: f64 = 1.15;
/// 戦が1つ進むごとの伸び。敵の強さと、米。
const TOUGHER: f64 = 1.36;
/// 全員が仲間になった後の、敵の伸び。
const BEYOND: f64 = 1.28;
const RICHER: f64 = 1.42;
/// 国が変わる時の、敵の伸びの上乗せ (新しい仲間のぶん)。
const LEAP: f64 = 1.6;
const CHARGE: f32 = 13.0;
/// 続けて放つと「連携」になる間。
pub const CHAIN: f32 = 3.0;
/// 放たずにいる技を、将が自分で放つまで。
const PATIENCE: f32 = 9.0;
const MARCH: f32 = 1.2;
const RETREAT: f32 = 2.6;
const JOIN: f32 = 3.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// 次の戦場へ進む。
    March(f32),
    Clash,
    /// 押し返されて立て直す。
    Retreat(f32),
    /// 敵将が仲間になる。
    Join(f32),
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: u32,
    pub ours: bool,
    pub kind: usize,
    pub chief: bool,
    pub rank: usize,
    pub x: f32,
    pub lane: f32,
    pub hp: f64,
    pub max: f64,
    pub atk: f64,
    cool: f32,
    pub hurt: f32,
    pub lunge: f32,
    pub stun: f32,
    pub moving: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// 0..1 で着弾。
    pub t: f32,
    pub speed: f32,
    pub kind: usize,
    pub ours: bool,
    might: f64,
    target: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Hit { at: (f32, f32), might: f64, ours: bool, good: bool, big: bool },
    Fell { at: (f32, f32), kind: usize, ours: bool, chief: bool },
    Shoot(usize),
    Boom((f32, f32), f32),
    Skill { kind: usize, ours: bool, chain: u32 },
    Recruit(usize, u32),
    Rank(usize, usize),
    Won,
    Lost,
    Joined(usize),
    Realm(u32),
    Rice,
}

#[derive(Clone, Copy, Debug)]
pub struct Haul {
    pub secs: f64,
    pub rice: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub time: f64,
    pub rice: f64,
    pub count: [u32; KINDS],
    pub realm: u32,
    pub battle: u32,
    pub phase: Phase,
    pub units: Vec<Unit>,
    pub arrows: Vec<Arrow>,
    pub charge: [f32; KINDS],
    pub ready_for: [f32; KINDS],
    pub chain: u32,
    pub chain_left: f32,
    foe_charge: f32,
    /// 米俵を積んだ荷車 (横の位置)。
    pub cart: Option<f32>,
    next_cart: f32,
    pub kills: u32,
    /// 今の相手に押し返された回数。
    pub lost: u32,
    pub haul: Option<Haul>,
    serial: u32,
    pub cues: Vec<Cue>,
    pub rng: Rng,
}

impl State {
    pub fn new(seed: u32) -> Self {
        Self {
            time: 0.0,
            rice: 6.0,
            count: [3, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            realm: 0,
            battle: 0,
            phase: Phase::March(0.6),
            units: vec![],
            arrows: vec![],
            charge: [0.3; KINDS],
            ready_for: [0.0; KINDS],
            chain: 0,
            chain_left: 0.0,
            foe_charge: 0.0,
            cart: None,
            next_cart: 9.0,
            kills: 0,
            lost: 0,
            haul: None,
            serial: 0,
            cues: vec![],
            rng: Rng::new(seed),
        }
    }

    /// 仲間になっている兵種の数。
    pub fn allies(&self) -> usize {
        (self.realm as usize + 1).min(KINDS)
    }

    fn depth(&self) -> i32 {
        (self.realm * BATTLES + self.battle) as i32
    }

    /// 2周目から仲間の将が強くなる。
    fn renown(&self) -> f64 {
        2.0f64.powi(self.realm.saturating_sub(KINDS as u32 - 1) as i32)
    }

    /// 兵種まるごとの強さの倍率。
    pub fn worth(&self, k: usize) -> f64 {
        self.count[k] as f64 * 2.0f64.powi(rank(self.count[k]) as i32) * self.renown()
    }

    /// 押し返されるたびに、敵も少しずつ疲れる。負けが無駄にならない。
    pub fn weary(&self) -> f64 {
        0.96f64.powi(self.lost.min(40) as i32)
    }

    fn foe_scale(&self) -> f64 {
        // 仲間がそろった後は、兵を増やすだけで追いつける伸びに緩める。
        let full = (KINDS as u32 - 1) * BATTLES;
        let (climb, beyond) = (self.depth().min(full as i32), (self.depth() - full as i32).max(0));
        0.8 * TOUGHER.powi(climb) * BEYOND.powi(beyond) * LEAP.powi(self.realm.min(KINDS as u32 - 1) as i32) * self.weary()
    }

    fn bounty(&self) -> f64 {
        RICHER.powi(self.depth()) * LEAP.powi(self.realm as i32)
    }

    pub fn price(&self, k: usize) -> f64 {
        ARMY[k].price * DEARER.powi(self.count[k] as i32)
    }

    /// 次の節目までにまとめて雇う人数と値段。持ち金の半分までに収める。
    pub fn offer(&self, k: usize) -> (u32, f64) {
        let next = RANKS.into_iter().find(|&r| r > self.count[k]).unwrap_or(self.count[k] + 25) - self.count[k];
        let (mut n, mut sum, mut p) = (1, self.price(k), self.price(k));
        while n < next && sum + p * DEARER <= self.rice * 0.5 {
            p *= DEARER;
            sum += p;
            n += 1;
        }
        (n, sum.ceil())
    }

    pub fn recruit(&mut self, k: usize) -> bool {
        let (n, price) = self.offer(k);
        if k >= self.allies() || self.rice < price {
            return false;
        }
        let before = rank(self.count[k]);
        self.rice -= price;
        self.count[k] += n;
        self.cues.push(Cue::Recruit(k, n));
        let after = rank(self.count[k]);
        if after > before {
            self.cues.push(Cue::Rank(k, after));
        }
        if self.phase == Phase::Clash {
            self.reinforce(k, n);
        }
        true
    }

    /// 戦いの途中で雇った兵は、後ろから駆けつける。
    fn reinforce(&mut self, k: usize, n: u32) {
        let (body, atk, shown) = self.per_man(k);
        for u in self.units.iter_mut().filter(|u| u.ours && u.kind == k) {
            let share = u.hp / u.max;
            (u.max, u.hp, u.atk, u.rank) = (body, body * share, atk, rank(self.count[k]));
        }
        let here = self.units.iter().filter(|u| u.ours && u.kind == k).count() as u32;
        for _ in 0..n.min(shown.saturating_sub(here)) {
            self.place(true, k, false, -6.0, body, atk);
        }
    }

    /// 1人の体力と力、並ぶ人数。
    fn per_man(&self, k: usize) -> (f64, f64, u32) {
        let shown = self.count[k].min(ARMY[k].most);
        let each = self.worth(k) / shown.max(1) as f64;
        (ARMY[k].hp * grade(k) * each, ARMY[k].atk * grade(k) * each, shown)
    }

    fn place(&mut self, ours: bool, kind: usize, chief: bool, x: f32, hp: f64, atk: f64) {
        self.serial += 1;
        let lane = if chief { 0.55 } else { self.rng.range(0.02, 1.0) };
        let cool = self.rng.range(0.0, 0.6);
        let rank = if ours { rank(self.count[kind]) } else { 0 };
        self.units.push(Unit { id: self.serial, ours, kind, chief, rank, x, lane, hp, max: hp, atk, cool, hurt: 0.0, lunge: 0.0, stun: 0.0, moving: true });
    }

    fn muster(&mut self) {
        self.units.clear();
        self.arrows.clear();
        for (k, kind) in ARMY.iter().enumerate().take(self.allies()) {
            let (hp, atk, shown) = self.per_man(k);
            // 射る兵ほど後ろに並ぶ。
            let back = (kind.reach * 0.35).min(16.0);
            for _ in 0..shown {
                let x = 24.0 - back + self.rng.range(-9.0, 6.0);
                self.place(true, k, false, x, hp, atk);
            }
        }
        let land = realm(self.realm);
        let scale = self.foe_scale();
        let n = self.host();
        for i in 0..n {
            // 先に書いた兵種ほど多い。
            let k = land.foes[(self.rng.unit().powf(1.7) * land.foes.len() as f32) as usize % land.foes.len()];
            // 強い兵種ほど、同じ場面での1人は重い。数と合わせて全体の強さは戦の深さだけで決まる。
            let base = &ARMY[k];
            let level = scale / n as f64;
            let (hp, atk) = (4.2 * level * (base.hp / (base.hp * base.atk).sqrt()), 4.2 * level * (base.atk / (base.hp * base.atk).sqrt()));
            let back = (base.reach * 0.3).min(14.0);
            let x = 78.0 + back + self.rng.range(-6.0, 9.0) + i as f32 * 0.25;
            self.place(false, k, false, x, 6.0 * hp, atk);
        }
        if self.battle == BATTLES - 1 {
            let k = (self.realm as usize + 1) % KINDS;
            self.place(false, k, true, 96.0, 9.0 * scale, 0.55 * scale);
        }
        self.foe_charge = 0.0;
    }

    /// 敵の人数。
    fn host(&self) -> usize {
        (4 + self.depth() * 2).min(36) as usize
    }

    fn front(&self, ours: bool) -> Option<f32> {
        let xs = self.units.iter().filter(|u| u.ours == ours && u.hp > 0.0).map(|u| u.x);
        if ours { xs.reduce(f32::max) } else { xs.reduce(f32::min) }
    }

    pub fn chief(&self) -> Option<&Unit> {
        self.units.iter().find(|u| u.chief)
    }

    /// 両軍の勢い (0..1、大きいほど自軍)。
    pub fn tide(&self) -> f32 {
        let sum = |ours: bool| self.units.iter().filter(|u| u.ours == ours).map(|u| u.hp * u.atk.max(1e-9)).sum::<f64>().sqrt();
        let (a, b) = (sum(true), sum(false));
        if a + b > 0.0 { (a / (a + b)) as f32 } else { 0.5 }
    }

    // ── 1歩 ────────────────────────────────────────────

    pub fn step(&mut self, dt: f32) {
        self.time += dt as f64;
        self.roll_cart(dt);
        self.chain_left -= dt;
        if self.chain_left <= 0.0 {
            self.chain = 0;
        }
        match &mut self.phase {
            Phase::March(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.phase = Phase::Clash;
                    self.muster();
                }
            }
            Phase::Retreat(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.phase = Phase::March(0.5);
                }
            }
            Phase::Join(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.phase = Phase::March(MARCH);
                }
            }
            Phase::Clash => self.clash(dt),
        }
    }

    fn clash(&mut self, dt: f32) {
        let (Some(ours), Some(theirs)) = (self.front(true), self.front(false)) else {
            self.settle();
            return;
        };
        let mut blows: Vec<(usize, usize)> = vec![];
        for i in 0..self.units.len() {
            let u = &mut self.units[i];
            u.hurt = (u.hurt - dt * 6.0).max(0.0);
            u.lunge = (u.lunge - dt * 5.0).max(0.0);
            u.cool -= dt;
            u.moving = false;
            if u.stun > 0.0 {
                u.stun -= dt;
                continue;
            }
            let base = &ARMY[u.kind];
            // 同じ兵種でも踏み込む深さを変え、列に厚みを出す。
            let reach = base.reach + if u.chief { 6.0 } else { (u.id * 7 % 11) as f32 * 0.9 };
            let gap = if u.ours { theirs - u.x } else { u.x - ours };
            // 忍は敵の列を飛び越えて、後ろを襲う。
            let through = u.kind == 3 && gap > -26.0 && !u.chief;
            if gap > reach || (through && u.cool < -0.4) {
                let dir = if u.ours { 1.0 } else { -1.0 };
                u.x = (u.x + dir * base.pace * dt * if u.chief { 0.6 } else { 1.0 }).clamp(-8.0, 108.0);
                u.moving = true;
            }
            if u.cool > 0.0 || gap > reach {
                continue;
            }
            let (me, x, lane, side) = (i, u.x, u.lane, u.ours);
            // 手の届く敵のうち、近い相手を狙う。
            let target = self
                .units
                .iter()
                .enumerate()
                .filter(|(_, t)| t.ours != side && t.hp > 0.0 && (t.x - x).abs() <= reach + 5.0)
                .min_by(|a, b| {
                    let far = |t: &Unit| (t.x - x).abs() + (t.lane - lane).abs() * 14.0;
                    far(a.1).total_cmp(&far(b.1))
                })
                .map(|t| t.0);
            if let Some(t) = target {
                blows.push((me, t));
            }
        }
        for (a, t) in blows {
            self.blow(a, t);
        }
        self.fly(dt);
        self.skills(dt);
        self.reap();
    }

    fn blow(&mut self, a: usize, t: usize) {
        let (kind, ours, atk, from) = (self.units[a].kind, self.units[a].ours, self.units[a].atk, (self.units[a].x, self.units[a].lane));
        let base = &ARMY[kind];
        self.units[a].cool = base.gap * self.rng.range(0.85, 1.2);
        self.units[a].lunge = 1.0;
        let to = (self.units[t].x, self.units[t].lane);
        let might = atk * base.gap as f64;
        if base.reach > 20.0 {
            let far = (to.0 - from.0).abs().max(6.0);
            let speed = match kind {
                1 => 62.0,
                4 => 260.0,
                6 => 56.0,
                _ => 90.0,
            };
            self.cues.push(Cue::Shoot(kind));
            self.arrows.push(Arrow { from, to, t: 0.0, speed: speed / far, kind, ours, might, target: self.units[t].id });
        } else {
            self.wound(t, might, kind, ours);
            if base.blast > 0.0 {
                self.burst(to, base.blast, might * 0.6, kind, ours);
            }
        }
        // 僧は、打つたびに一番弱った味方を癒す。
        if kind == 5 {
            if let Some(w) = self.units.iter_mut().filter(|u| u.ours == ours && u.hp > 0.0).min_by(|a, b| (a.hp / a.max).total_cmp(&(b.hp / b.max))) {
                w.hp = (w.hp + might * 2.0).min(w.max);
            }
        }
    }

    fn wound(&mut self, t: usize, might: f64, kind: usize, ours: bool) {
        let edge = against(kind, self.units[t].kind);
        let u = &mut self.units[t];
        if u.hp <= 0.0 {
            return;
        }
        u.hp -= might * edge;
        u.hurt = 1.0;
        let at = (u.x, u.lane);
        self.cues.push(Cue::Hit { at, might: might * edge, ours, good: edge > 1.2, big: false });
    }

    fn burst(&mut self, at: (f32, f32), wide: f32, might: f64, kind: usize, ours: bool) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.ours != ours && (u.x - at.0).abs() < wide {
                self.wound(i, might, kind, ours);
            }
        }
    }

    fn fly(&mut self, dt: f32) {
        let mut arrows = std::mem::take(&mut self.arrows);
        for a in &mut arrows {
            a.t += a.speed * dt;
            if a.t < 1.0 {
                continue;
            }
            let wide = ARMY[a.kind].blast;
            if wide > 0.0 {
                self.cues.push(Cue::Boom(a.to, wide));
                self.burst(a.to, wide, a.might, a.kind, a.ours);
            } else if let Some(i) = self.units.iter().position(|u| u.id == a.target) {
                self.wound(i, a.might, a.kind, a.ours);
            }
        }
        arrows.retain(|a| a.t < 1.0);
        self.arrows = arrows;
    }

    // ── 必殺 ───────────────────────────────────────────

    pub fn usable(&self, k: usize) -> bool {
        k < self.allies() && self.charge[k] >= 1.0 && self.phase == Phase::Clash
    }

    fn skills(&mut self, dt: f32) {
        for k in 0..self.allies() {
            if self.charge[k] < 1.0 {
                self.charge[k] = (self.charge[k] + dt / CHARGE).min(1.0);
                self.ready_for[k] = 0.0;
            } else {
                self.ready_for[k] += dt;
                if self.ready_for[k] > PATIENCE + k as f32 * 0.7 {
                    self.unleash(k);
                }
            }
        }
        if self.chief().is_some() {
            self.foe_charge += dt / 11.0;
            if self.foe_charge >= 1.0 {
                self.foe_charge = 0.0;
                let k = self.chief().map_or(0, |c| c.kind);
                let might = self.foe_scale() * 0.5;
                self.cues.push(Cue::Skill { kind: k, ours: false, chain: 0 });
                for i in 0..self.units.len() {
                    if self.units[i].ours && self.rng.unit() < 0.5 {
                        self.wound(i, might / 8.0, k, false);
                    }
                }
            }
        }
    }

    /// 必殺を放つ。続けて放つほど強い。
    pub fn unleash(&mut self, k: usize) -> bool {
        if !self.usable(k) {
            return false;
        }
        self.charge[k] = 0.0;
        self.chain += 1;
        self.chain_left = CHAIN;
        let boost = 1.0 + 0.5 * (self.chain - 1) as f64;
        self.cues.push(Cue::Skill { kind: k, ours: true, chain: self.chain });
        let army: f64 = (0..self.allies()).map(|j| self.worth(j) * ARMY[j].atk * grade(j)).sum();
        let own = self.worth(k) * ARMY[k].atk * grade(k);
        let might = (army * 0.55 + own * 1.4) * boost;
        let foes: Vec<usize> = (0..self.units.len()).filter(|&i| !self.units[i].ours && self.units[i].hp > 0.0).collect();
        if foes.is_empty() {
            return true;
        }
        let front = self.front(false).unwrap_or(60.0);
        let spread = |s: &mut Self, list: &[usize], total: f64| {
            let each = total / list.len().max(1) as f64;
            for &i in list {
                s.wound(i, each, k, true);
            }
        };
        match k {
            // 前の列を押し返す。
            0 => {
                let near: Vec<usize> = foes.iter().copied().filter(|&i| self.units[i].x < front + 16.0).collect();
                spread(self, &near, might * 1.5);
                near.iter().for_each(|&i| self.units[i].x += if self.units[i].chief { 3.0 } else { 12.0 });
            }
            3 | 8 => {
                spread(self, &foes, might * if k == 8 { 2.0 } else { 0.8 });
                foes.iter().for_each(|&i| self.units[i].stun = if self.units[i].chief { 1.2 } else { 3.2 });
            }
            5 => {
                for u in self.units.iter_mut().filter(|u| u.ours) {
                    u.hp = (u.hp + u.max * 0.45 * boost).min(u.max);
                }
                self.reinforce(0, ARMY[0].most / 2);
            }
            // 一番強い相手に、すべてを叩き込む。
            7 => {
                let i = foes.iter().copied().max_by(|&a, &b| self.units[a].hp.total_cmp(&self.units[b].hp)).unwrap();
                self.wound(i, might * 2.6, k, true);
            }
            _ => spread(self, &foes, might * [1.0, 1.7, 2.0, 1.0, 2.0, 1.0, 2.3, 1.0, 1.0, 3.2][k]),
        }
        true
    }

    fn reap(&mut self) {
        let mut fallen = vec![];
        self.units.retain(|u| {
            if u.hp <= 0.0 {
                fallen.push((u.kind, u.ours, u.chief, (u.x, u.lane)));
            }
            u.hp > 0.0
        });
        let n = self.host() as f64;
        for (kind, ours, chief, at) in fallen {
            self.cues.push(Cue::Fell { at, kind, ours, chief });
            if !ours {
                self.kills += 1;
                self.rice += self.bounty() * if chief { 8.0 } else { 6.0 / n };
            }
        }
    }

    fn settle(&mut self) {
        let won = self.front(true).is_some();
        self.arrows.clear();
        if !won {
            self.cues.push(Cue::Lost);
            self.lost += 1;
            self.phase = Phase::Retreat(RETREAT);
            return;
        }
        self.rice += self.bounty() * 5.0;
        self.cues.push(Cue::Won);
        self.lost = 0;
        self.battle += 1;
        self.phase = Phase::March(MARCH);
        if self.battle < BATTLES {
            return;
        }
        self.battle = 0;
        self.realm += 1;
        self.phase = Phase::Join(JOIN);
        let k = self.realm as usize;
        if k < KINDS {
            // 仲間になった将は、手勢を連れてくる。
            self.count[k] = 3;
            self.charge[k] = 1.0;
        }
        self.cues.push(Cue::Joined(k % KINDS));
        self.cues.push(Cue::Realm(self.realm));
    }

    // ── 荷車と留守 ──────────────────────────────────────

    fn roll_cart(&mut self, dt: f32) {
        match &mut self.cart {
            Some(x) => {
                *x += 13.0 * dt;
                if *x > 108.0 {
                    self.cart = None;
                }
            }
            None => {
                self.next_cart -= dt;
                if self.next_cart <= 0.0 {
                    self.cart = Some(-8.0);
                    self.next_cart = self.rng.range(60.0, 110.0);
                }
            }
        }
    }

    /// 米俵の荷車に触れる。
    pub fn tap(&mut self, x: f32, lane: f32) {
        if self.cart.is_some_and(|c| (c - x).abs() < 13.0 && lane > 0.55) {
            self.cart = None;
            self.rice += self.bounty() * 14.0 + self.rice * 0.08;
            self.cues.push(Cue::Rice);
        }
    }

    /// 治めた国から、1秒に届く米。
    pub fn tax(&self) -> f64 {
        self.bounty() * 40.0 / 60.0
    }

    pub fn away(&mut self, secs: f64) {
        if secs < 5.0 {
            return;
        }
        let rice = self.tax() * secs;
        self.time += secs;
        self.rice += rice;
        self.haul = Some(Haul { secs, rice });
        self.phase = Phase::March(1.0);
        self.units.clear();
        self.arrows.clear();
        self.cart = None;
        self.cues.clear();
    }
}

/// 戦の合間に並ぶ顔ぶれ。乱数を進めずに、いつも同じ隊形を返す。
pub fn roster(s: &State) -> Vec<Unit> {
    let mut t = s.clone();
    (t.rng, t.serial, t.units) = (Rng::new(s.realm * 7 + 11), 0, vec![]);
    for (k, kind) in ARMY.iter().enumerate().take(t.allies()) {
        let (hp, atk, shown) = t.per_man(k);
        for _ in 0..shown {
            let x = 24.0 - (kind.reach * 0.35).min(16.0) + t.rng.range(-9.0, 6.0);
            t.place(true, k, false, x, hp, atk);
        }
    }
    t.units
}
