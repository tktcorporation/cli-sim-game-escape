//! 拾う剣 — 見せ方の状態。出来事を、粒・数字・揺れ・音・ひとことに変える。

use super::data::*;
use super::logic::{Cue, Phase, State, HERO_X};
use crate::dot_field::Rgb;
use crate::games::proto::kit::{Fx, BLOOD, GOLD, WHITE};
use crate::games::proto::Touch;
use crate::sound;

/// 画面の真ん中に大きく出すひとこと。
#[derive(Clone, Debug)]
pub struct Banner {
    pub mark: String,
    pub text: String,
    pub tone: Rgb,
    pub left: f32,
}

/// 稲妻 (起点, 終点, 残り)。
type Zap = ((f32, f32), (f32, f32), f32);

#[derive(Default)]
pub struct Show {
    pub time: f32,
    pub fx: Fx,
    pub banners: Vec<Banner>,
    /// 光の柱 (横, 残り, 珍しさ)。
    pub beams: Vec<(f32, f32, usize)>,
    pub zaps: Vec<Zap>,
    pub hurt: f32,
    pub walk: f32,
    /// 持ち替えた・覚えた枠の光り。
    pub lit: [f32; KINDS],
    pub lit_mark: [f32; MARKS],
    pub dust: f64,
    dusty: u32,
    /// 眠っている間の音を鳴らしすぎないための間。
    hush: f32,
    /// 留守の報告を閉じるまで。
    pub haul_age: f32,
}

impl Show {
    pub fn new(s: &State) -> Self {
        Self { dust: s.dust, ..Self::default() }
    }

    fn say(&mut self, mark: impl Into<String>, text: impl Into<String>, tone: Rgb) {
        if self.banners.len() < 4 {
            self.banners.push(Banner { mark: mark.into(), text: text.into(), tone, left: 2.4 });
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
        self.haul_age += DT;
        self.dusty += 1;
        if self.dusty.is_multiple_of(12) {
            self.dust = s.dust;
        }
        let moving = matches!(s.phase, Phase::Stroll(_) | Phase::Triumph(_));
        if moving {
            self.walk += 46.0 * DT;
        }
        self.fx.step(DT);
        self.hurt = (self.hurt - DT * 4.0).max(0.0);
        self.lit.iter_mut().chain(&mut self.lit_mark).for_each(|v| *v = (*v - DT * 0.6).max(0.0));
        self.beams.iter_mut().for_each(|b| b.1 -= DT);
        self.beams.retain(|b| b.1 > 0.0);
        self.zaps.iter_mut().for_each(|z| z.2 -= DT);
        self.zaps.retain(|z| z.2 > 0.0);
        let crowded = self.banners.len() > 1;
        if let Some(b) = self.banners.first_mut() {
            // 後ろがつかえている時は、早めに送る。
            b.left -= DT * if b.left < 1.6 && crowded { 2.0 } else { 1.0 };
            if self.banners[0].left <= 0.0 {
                self.banners.remove(0);
            }
        }
        if touch.pressed {
            let (x, y) = super::render::world(touch.x, touch.y);
            s.tap(x, y);
        }
        if s.twister.is_some() && self.dusty.is_multiple_of(5) {
            let x = s.twister.unwrap_or(0.0);
            self.fx.puff((x, 2.0), (8.0, 12.0), [0.6, 1.0, 0.84], 0.5);
        }
        for cue in std::mem::take(&mut s.cues) {
            self.hear(s, cue);
        }
    }

    fn hear(&mut self, s: &State, cue: Cue) {
        let tone = land_of(s.region).tone;
        match cue {
            Cue::Swing(Kind::Hammer) => {
                self.fx.shake = self.fx.shake.max(0.45);
                self.fx.ring((HERO_X + 14.0, 1.0), 22.0, [1.0, 0.86, 0.6]);
                self.fx.burst((HERO_X + 16.0, 1.0), [0.8, 0.7, 0.5], 12, 46.0);
                self.sound(sound::HIT_HERO, 0.2);
            }
            Cue::Swing(_) => {}
            Cue::Hit { at, might, good, big } => {
                let c = if big { GOLD } else if good > 1.3 { [1.0, 0.70, 0.36] } else if good < 0.6 { [0.56, 0.58, 0.64] } else { WHITE };
                self.fx.number(at, might, c, if big || good > 1.3 { 2 } else { 1 });
                self.fx.burst(at, c, if big { 9 } else { 3 }, 40.0);
                if good < 0.6 {
                    self.fx.puff((at.0 - 4.0, at.1), (-20.0, 14.0), WHITE, 0.2);
                }
                if big {
                    self.fx.shake = self.fx.shake.max(0.3);
                }
            }
            Cue::Slain { at, boss, body } => {
                self.fx.burst((at.0, at.1 + 6.0), tone, if boss { 90 } else if body == Body::Big { 30 } else { 12 }, if boss { 90.0 } else { 52.0 });
                self.sound(sound::KILL, 0.09);
                if boss {
                    (self.fx.flash, self.fx.shake) = (1.0, 1.0);
                }
            }
            Cue::Spark(m, at, reach) => {
                self.fx.ring(at, reach, m.tone());
                self.fx.burst(at, m.tone(), 12, reach * 3.4);
                if m == Mark::Star {
                    self.fx.shake = self.fx.shake.max(0.5);
                }
                self.sound(sound::BLOOM, 0.16);
            }
            Cue::Zap(a, b) => self.zaps.push((a, b, 0.16)),
            Cue::Hurt(_) => {
                self.hurt = 1.0;
                self.fx.burst((HERO_X, 9.0), BLOOD, 4, 30.0);
            }
            Cue::Better(kind, by, rarity) => {
                if rarity >= 1 || by > 1.2 {
                    self.beams.push((HERO_X + 26.0, 1.3, rarity));
                }
                if let Some(k) = kind {
                    self.lit[k as usize] = 1.0;
                }
                if rarity >= 3 || by >= 1.6 {
                    let (tag, _, c) = RARITY[rarity];
                    self.say(format!("{tag}{}", kind.map_or("鎧", Kind::name)), format!("強さ ×{by:.1}"), c);
                    self.sound(if rarity >= 3 { sound::GACHA } else { sound::PURCHASE }, 0.1);
                }
            }
            Cue::NewArm(k) => {
                self.lit[k as usize] = 1.0;
                self.say(k.name(), "新しい武器", RARITY[1].2);
                self.sound(sound::GACHA, 0.1);
            }
            Cue::NewMark(m) => {
                self.lit_mark[m as usize] = 1.0;
                self.say(m.name(), m.hint(), m.tone());
                self.sound(sound::GACHA, 0.1);
            }
            Cue::MarkUp(m, level) => {
                self.lit_mark[m as usize] = 1.0;
                self.say(m.name(), format!("{level} に育った"), m.tone());
            }
            Cue::Socket(n) => self.say("印", format!("{n}つ付けられる"), GOLD),
            Cue::BossCame => {
                self.fx.shake = 0.8;
                self.say("主", "", BLOOD);
                self.sound(sound::BOSS_APPEAR, 0.1);
            }
            Cue::BossSlain(r) => {
                self.say(format!("{}", r + 2), land_of(r + 1).name, land_of(r + 1).tone);
                sound::play(sound::VICTORY);
            }
            Cue::Fell => {
                self.fx.shake = 0.8;
                sound::play(sound::DEFEAT);
            }
            Cue::Hare => self.sound(sound::EMBER, 0.1),
            Cue::HareCaught => {
                let x = HERO_X + 26.0;
                self.fx.burst((x, 6.0), GOLD, 60, 80.0);
                self.fx.flash = 0.5;
                sound::play(sound::GACHA);
            }
            Cue::Tapped(at) => {
                self.fx.ring(at, 11.0, WHITE);
                self.fx.burst(at, [0.8, 0.9, 1.0], 6, 40.0);
            }
            Cue::Trained(i, _) => {
                self.fx.burst((HERO_X, 10.0), [[1.0, 0.6, 0.4], [0.5, 0.8, 1.0], [0.9, 0.9, 0.5]][i], 16, 44.0);
                sound::play(sound::ENHANCE);
            }
        }
    }
}
