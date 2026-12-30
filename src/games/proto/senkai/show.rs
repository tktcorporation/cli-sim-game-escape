//! 千回目の勇者 — 見せ方の状態。

use super::data::*;
use super::logic::{Cue, State};
use crate::dot_field::Rgb;
use crate::games::proto::hirou::show::Banner;
use crate::games::proto::kit::{Fx, BLOOD, GOLD, WHITE};
use crate::games::proto::Touch;
use crate::sound;

#[derive(Default)]
pub struct Show {
    pub time: f32,
    pub fx: Fx,
    pub banners: Vec<Banner>,
    /// なぎ払い (向き, 半径, 一周か, 残り)。
    pub slashes: Vec<(f32, f32, bool, f32)>,
    pub strikes: Vec<((f32, f32), f32)>,
    pub nova: Option<(f32, f32)>,
    pub hurt: f32,
    pub took: [f32; CARDS],
    pub souls: f64,
    beat: u32,
    hush: f32,
    quiet: f32,
    pub haul_age: f32,
    /// 今の一生が、これまでで一番長かったか。
    pub record: bool,
    pub cam: (f32, f32),
}

/// 粒の縦は上が正なので、平面の座標は上下を返して持つ。
fn up((x, y): (f32, f32)) -> (f32, f32) {
    (x, -y)
}

impl Show {
    pub fn new(s: &State) -> Self {
        Self { souls: s.souls, ..Self::default() }
    }

    fn say(&mut self, mark: impl Into<String>, text: impl Into<String>, tone: Rgb) {
        if self.banners.len() < 4 {
            self.banners.push(Banner { mark: mark.into(), text: text.into(), tone, left: 2.0 });
        }
    }

    fn sound(&mut self, name: &str, gap: f32) {
        if self.hush <= 0.0 {
            sound::play(name);
            self.hush = gap;
        }
    }

    pub fn step(&mut self, s: &mut State, touch: Touch) {
        const DT: f32 = 1.0 / 60.0;
        self.time += DT;
        self.hush -= DT;
        self.quiet -= DT;
        self.haul_age += DT;
        self.beat += 1;
        if self.beat.is_multiple_of(12) {
            self.souls = s.souls;
        }
        self.fx.step(DT);
        self.hurt = (self.hurt - DT * 5.0).max(0.0);
        self.took.iter_mut().for_each(|v| *v = (*v - DT).max(0.0));
        self.slashes.iter_mut().for_each(|k| k.3 -= DT / 0.26);
        self.slashes.retain(|k| k.3 > 0.0);
        self.strikes.iter_mut().for_each(|k| k.1 -= DT / 0.2);
        self.strikes.retain(|k| k.1 > 0.0);
        self.nova = self.nova.map(|(r, t)| (r, t - DT / 0.5)).filter(|n| n.1 > 0.0);
        let crowded = self.banners.len() > 1;
        if let Some(b) = self.banners.first_mut() {
            b.left -= DT * if b.left < 1.4 && crowded { 2.0 } else { 1.0 };
            if b.left <= 0.0 {
                self.banners.remove(0);
            }
        }
        // 指を置いている間は、その向きへ歩く。
        s.pull = touch.down.then(|| super::render::toward(touch.x, touch.y)).flatten();
        self.cam = (s.x, s.y);
        for cue in std::mem::take(&mut s.cues) {
            self.hear(s, cue);
        }
    }

    fn hear(&mut self, s: &State, cue: Cue) {
        match cue {
            Cue::Slash(a, r, full) => self.slashes.push((a, r, full, 1.0)),
            Cue::Nova(r) => {
                self.nova = Some((r, 1.0));
                self.fx.ring(up((s.x, s.y)), r, [0.6, 0.95, 1.0]);
            }
            Cue::Strike(at) => {
                self.strikes.push((at, 1.0));
                self.fx.burst(up(at), [0.76, 0.84, 1.0], 5, 40.0);
            }
            Cue::Blast(at, r, c) => {
                self.fx.ring(up(at), r, DECK[c].tone);
                self.fx.burst(up(at), DECK[c].tone, 9, r * 3.6);
                if c == 7 {
                    self.fx.shake = self.fx.shake.max(0.35);
                }
                self.sound(sound::BLOOM, 0.22);
            }
            Cue::Hit(at, might, crit) => {
                if crit || self.quiet <= 0.0 {
                    self.quiet = 0.10;
                    self.fx.number(up((at.0, at.1 - 6.0)), might, if crit { GOLD } else { WHITE }, if crit { 2 } else { 1 });
                }
            }
            Cue::Slain(at, breed) => {
                let big = breed == Breed::Boss;
                self.fx.burst(up((at.0, at.1 - 3.0)), world(s.world).foe, if big { 80 } else { 7 }, if big { 90.0 } else { 40.0 });
                self.sound(sound::KILL, 0.10);
                if big {
                    (self.fx.flash, self.fx.shake) = (0.8, 0.9);
                }
            }
            Cue::Hurt => {
                if self.hurt < 0.2 {
                    self.hurt = 1.0;
                    self.fx.burst(up((s.x, s.y - 5.0)), BLOOD, 5, 32.0);
                    self.sound(sound::DAMAGE, 0.3);
                }
            }
            Cue::Gem => self.sound(sound::TICK, 0.07),
            Cue::LevelUp => {
                self.fx.ring(up((s.x, s.y - 5.0)), 20.0, GOLD);
                self.fx.burst(up((s.x, s.y - 5.0)), GOLD, 18, 56.0);
                self.sound(sound::LEVEL_UP, 0.1);
            }
            Cue::Took(c, _) => {
                self.took[c] = 0.8;
                self.fx.burst(up((s.x, s.y - 5.0)), DECK[c].tone, 14, 50.0);
                sound::play(sound::SELECT);
            }
            Cue::Awake(c) => {
                self.fx.flash = 0.7;
                self.say("覚醒", DECK[c].awake, DECK[c].tone);
                sound::play(sound::GACHA);
            }
            Cue::Pair(p) => {
                let (a, _, name, hint) = PAIRS[p];
                self.say(name, hint, DECK[a].tone);
                sound::play(sound::ENHANCE);
            }
            Cue::Herald => {
                self.fx.shake = 0.5;
                self.sound(sound::BOSS_APPEAR, 0.1);
            }
            Cue::Lord => {
                self.fx.shake = 0.9;
                self.say(world(s.world).lord, "あらわる", BLOOD);
                sound::play(sound::BOSS_APPEAR);
            }
            Cue::Died { best, .. } => {
                self.record = best;
                self.fx.shake = 0.9;
                self.banners.clear();
                sound::play(sound::DEFEAT);
            }
            Cue::Learned(c) => self.say(DECK[c].name, format!("新しい札  {}", DECK[c].hint), DECK[c].tone),
            Cue::Ascended(w) => {
                self.fx.flash = 1.0;
                self.banners.clear();
                self.say(format!("{}", w + 1), world(w).name, GOLD);
                sound::play(sound::VICTORY);
            }
            Cue::Bought(_) => {
                self.fx.burst(up((s.x, s.y - 5.0)), [0.7, 0.8, 1.0], 20, 60.0);
                sound::play(sound::PURCHASE);
            }
        }
    }
}
