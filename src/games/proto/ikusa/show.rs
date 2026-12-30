//! いくさ絵巻 — 見せ方の状態。

use super::data::*;
use super::logic::{Cue, Phase, State};
use crate::dot_field::Rgb;
use crate::games::proto::hirou::show::Banner;
use crate::games::proto::kit::{Fx, BLOOD, GOLD, WHITE};
use crate::games::proto::Touch;
use crate::sound;

pub const SKILL_SECS: f32 = 0.95;
/// 粒の座標での、戦場の奥行きの長さ。粒は (横, 手前の端からの高さ) で持つ。
pub const DEEP: f32 = 52.0;

/// 戦場の足元の位置を、胸の高さの粒の座標に直す。
fn chest((x, lane): (f32, f32)) -> (f32, f32) {
    (x, (1.0 - lane) * DEEP + 6.0)
}

#[derive(Default)]
pub struct Show {
    pub time: f32,
    pub fx: Fx,
    pub banners: Vec<Banner>,
    /// 画面を覆っている必殺 (兵種, 自軍か, 残り)。
    pub skills: Vec<(usize, bool, f32)>,
    pub walk: f32,
    pub lit: [f32; KINDS],
    pub rice: f64,
    beat: u32,
    hush: f32,
    /// 数字を次に出してよくなるまで。大軍でも読める数に抑える。
    quiet: f32,
    pub haul_age: f32,
    pub tide: f32,
}

impl Show {
    pub fn new(s: &State) -> Self {
        Self { rice: s.rice, tide: 0.5, walk: (s.realm * BATTLES + s.battle) as f32 * 60.0, ..Self::default() }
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
            self.rice = s.rice;
        }
        if matches!(s.phase, Phase::March(_)) {
            self.walk += 34.0 * DT;
        }
        let tide = if s.phase == Phase::Clash { s.tide() } else { self.tide };
        self.tide += (tide - self.tide) * 0.08;
        self.fx.step(DT);
        self.lit.iter_mut().for_each(|v| *v = (*v - DT * 0.7).max(0.0));
        self.skills.iter_mut().for_each(|k| k.2 -= DT / SKILL_SECS);
        self.skills.retain(|k| k.2 > 0.0);
        let crowded = self.banners.len() > 1;
        if let Some(b) = self.banners.first_mut() {
            b.left -= DT * if b.left < 1.4 && crowded { 2.0 } else { 1.0 };
            if b.left <= 0.0 {
                self.banners.remove(0);
            }
        }
        if touch.pressed {
            s.tap(touch.x * 100.0, super::render::lane_of(touch.y));
        }
        for cue in std::mem::take(&mut s.cues) {
            self.hear(s, cue);
        }
    }

    fn hear(&mut self, s: &State, cue: Cue) {
        match cue {
            Cue::Hit { at, might, ours, good, big } => {
                // 味方が受けた傷は粒だけにして、数字は与えた分だけ出す。
                if ours && (big || self.quiet <= 0.0) {
                    self.quiet = 0.11;
                    self.fx.number(chest(at), might, if good { GOLD } else { WHITE }, 1);
                }
                self.fx.burst(chest(at), if ours { [1.0, 0.86, 0.6] } else { BLOOD }, if good { 4 } else { 2 }, 34.0);
            }
            Cue::Fell { at, kind, ours, chief } => {
                self.fx.burst(chest(at), if ours { ARMY[kind].tone } else { realm(s.realm).tone }, if chief { 90 } else { 9 }, if chief { 90.0 } else { 44.0 });
                self.sound(sound::KILL, 0.12);
                if chief {
                    (self.fx.flash, self.fx.shake) = (1.0, 1.0);
                }
            }
            Cue::Shoot(k) => {
                if k == 6 {
                    self.fx.shake = self.fx.shake.max(0.3);
                }
            }
            Cue::Boom(at, wide) => {
                self.fx.ring(chest(at), wide, [1.0, 0.7, 0.4]);
                self.fx.burst(chest(at), [1.0, 0.6, 0.3], 14, 56.0);
                self.sound(sound::BLOOM, 0.2);
            }
            Cue::Skill { kind, ours, chain } => {
                self.skills.push((kind, ours, 1.0));
                self.fx.shake = self.fx.shake.max(if ours { 0.6 } else { 0.8 });
                if ours {
                    self.lit[kind] = 1.0;
                    // 出し直すのは前の必殺の名だけ。待っている知らせは残す。
                    self.banners.retain(|b| !ARMY.iter().any(|k| b.text.starts_with(k.skill)));
                    let text = if chain > 1 { format!("{}  連携×{chain}", ARMY[kind].skill) } else { ARMY[kind].skill.to_string() };
                    self.banners.insert(0, Banner { mark: ARMY[kind].name.into(), text, tone: ARMY[kind].tone, left: 1.1 });
                    sound::play(if chain > 2 { sound::CRITICAL } else { sound::BLOOM });
                } else {
                    self.sound(sound::DAMAGE, 0.1);
                }
            }
            Cue::Recruit(k, _) => {
                self.lit[k] = self.lit[k].max(0.5);
                sound::play(sound::PURCHASE);
            }
            Cue::Rank(k, r) => {
                self.lit[k] = 1.0;
                self.say(ARMY[k].name, format!("{} 強さ×2", ["", "鉄の装い", "金の装い", "のぼり旗", "光る装い", "光る装い", "天下の装い", "天下の装い"][r.min(7)]), ARMY[k].tone);
                sound::play(sound::LEVEL_UP);
            }
            Cue::Won => self.sound(sound::FLOOR_CLEAR, 0.2),
            Cue::Lost => self.sound(sound::DEFEAT, 0.2),
            Cue::Joined(k) => {
                self.lit[k] = 1.0;
                self.fx.flash = 0.6;
                self.say(ARMY[k].name, format!("{} が仲間に", ARMY[k].leader), ARMY[k].tone);
                sound::play(sound::GACHA);
            }
            Cue::Realm(r) => self.say(format!("{}", r + 1), realm(r).name, realm(r).tone),
            Cue::Rice => {
                self.fx.burst((50.0, 14.0), GOLD, 50, 70.0);
                sound::play(sound::EMBER);
            }
        }
    }
}
