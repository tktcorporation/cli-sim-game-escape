//! いくさ絵巻 — 自動プレイ。将が増える間隔と、相性・連携が効くかを測る。

use super::data::*;
use super::logic::{Cue, Phase, State};
use super::super::away::{Clock, HOUR};

const DT: f32 = 1.0 / 30.0;

#[derive(Clone, Copy, PartialEq)]
enum Style {
    /// 安い兵から雇い、技は将に任せる。
    Lazy,
    /// 相性を見て雇い、技をまとめて放つ。
    Clever,
}

struct Player {
    s: State,
    clock: f64,
    style: Style,
    news: Vec<(f64, bool, String)>,
    lost: u32,
}

impl Player {
    fn new(seed: u32, style: Style) -> Self {
        Self { s: State::new(seed), clock: 0.0, style, news: vec![], lost: 0 }
    }

    fn note(&mut self) {
        for c in std::mem::take(&mut self.s.cues) {
            let (big, what) = match c {
                Cue::Joined(k) if self.s.realm < KINDS as u32 => (true, format!("仲間 {} {}", ARMY[k].name, ARMY[k].leader)),
                Cue::Realm(r) => (true, format!("国{} {}", r + 1, realm(r).name)),
                Cue::Rank(k, r) => (false, format!("{}の装い{r}", ARMY[k].name)),
                Cue::Lost => {
                    self.lost += 1;
                    continue;
                }
                _ => continue,
            };
            self.news.push((self.clock, big, what));
        }
    }

    fn spend(&mut self) {
        for _ in 0..6 {
            let foes = realm(self.s.realm).foes;
            let gain = |k: usize| {
                let edge = if self.style == Style::Clever { foes.iter().map(|&b| against(k, b) / against(b, k).sqrt()).sum::<f64>() / foes.len() as f64 } else { 1.0 };
                let mut t = self.s.clone();
                t.count[k] += t.offer(k).0;
                (t.worth(k) - self.s.worth(k)) * 2.9f64.powi(k as i32) * edge / self.s.offer(k).1
            };
            let best = (0..self.s.allies()).max_by(|&a, &b| gain(a).total_cmp(&gain(b))).unwrap();
            if !self.s.recruit(best) {
                break;
            }
        }
    }

    fn watch(&mut self, secs: f64) {
        for i in 0..(secs / DT as f64) as u32 {
            self.s.step(DT);
            self.clock += DT as f64;
            if i % 30 == 0 {
                self.spend();
                if self.style == Style::Clever && self.s.phase == Phase::Clash {
                    let ready: Vec<usize> = (0..self.s.allies()).filter(|&k| self.s.usable(k)).collect();
                    if ready.len() * 2 > self.s.allies() {
                        ready.into_iter().for_each(|k| _ = self.s.unleash(k));
                    }
                }
                if let Some(x) = self.s.cart.filter(|&x| x > 40.0) {
                    self.s.tap(x, 0.9);
                }
                self.note();
            }
        }
    }

    fn days(&mut self, days: u32) {
        self.watch(1_200.0);
        for i in 0..days * 4 {
            let h = [5.0, 6.0, 8.0, 5.0][i as usize % 4] * HOUR;
            self.s.away(h);
            self.clock += h;
            self.watch(300.0);
        }
    }
}

fn spell(at: f64) -> String {
    if at < HOUR { format!("{:.1}分", at / 60.0) } else { format!("{:.1}時間", at / HOUR) }
}

#[test]
#[ignore = "人が読むための進み方の一覧"]
fn report() {
    for style in [Style::Clever, Style::Lazy] {
        let mut p = Player::new(3, style);
        p.days(4);
        let mut last = 0.0;
        for (at, _, what) in p.news.iter().filter(|n| style == Style::Clever && (n.1 || n.0 < 900.0)) {
            eprintln!("■{:>8} (+{:>7}) {what}", spell(*at), spell(at - last));
            last = *at;
        }
        eprintln!("賢い{}: 国{} 戦{} 負け{} 兵{:?} 米{:.1e}", style == Style::Clever, p.s.realm + 1, p.s.battle, p.lost, p.s.count, p.s.rice);
    }
}

#[test]
fn allies_join_quickly_at_first_and_all_ten_come_within_days() {
    for seed in [3, 14] {
        let mut p = Player::new(seed, Style::Clever);
        p.watch(420.0);
        assert!(p.s.allies() >= 5, "{}", p.s.allies());
        p.days(4);
        assert_eq!(p.s.allies(), KINDS);
    }
}

#[test]
fn hiring_the_troops_that_beat_the_land_goes_further() {
    let reach = |style| {
        [3, 8, 21].into_iter().map(|seed| { let mut p = Player::new(seed, style); p.days(3); p.s.realm * BATTLES + p.s.battle }).sum::<u32>()
    };
    let (clever, lazy) = (reach(Style::Clever), reach(Style::Lazy));
    assert!(clever > lazy, "{clever} {lazy}");
}

/// 敵を並べて、技を放った後に残る体力の割合。
fn after(casts: &[usize], wait: f32) -> f64 {
    let mut s = State::new(4);
    (s.realm, s.battle) = (5, 1);
    s.count = [40, 40, 40, 30, 20, 10, 0, 0, 0, 0];
    while s.phase != Phase::Clash {
        s.step(DT);
    }
    // 技だけの効き目を見るため、味方も敵も手を出せないよう遠ざける。
    s.units.iter_mut().for_each(|u| u.stun = 99.0);
    s.units.iter_mut().filter(|u| !u.ours).for_each(|u| (u.hp, u.max) = (1e12, 1e12));
    for &k in casts {
        s.charge[k] = 1.0;
        assert!(s.unleash(k));
        (0..(wait / DT) as u32).for_each(|_| { s.units.iter_mut().for_each(|u| u.stun = 99.0); s.step(DT) });
    }
    s.units.iter().filter(|u| !u.ours).map(|u| 1e12 - u.hp).sum()
}

#[test]
fn skills_fired_one_after_another_hit_harder_than_fired_apart() {
    let (chained, apart) = (after(&[1, 2, 4], 0.3), after(&[1, 2, 4], 4.0));
    assert!(chained > apart * 1.3, "{chained} {apart}");
}

#[test]
fn being_pushed_back_tires_the_foe_and_keeps_the_ground() {
    let mut s = State::new(6);
    (s.realm, s.battle) = (4, 2);
    let mut lost = 0;
    for _ in 0..(120.0 / DT) as u32 {
        s.step(DT);
        assert!(s.realm == 4 && s.battle >= 2);
        lost = lost.max(s.lost);
    }
    assert!(lost >= 2 && s.weary() < 1.0);
}

#[test]
fn a_save_brings_back_the_army() {
    let mut p = Player::new(5, Style::Clever);
    p.watch(300.0);
    let json = super::codec::encode(&p.s, Clock::default()).unwrap();
    let (s, _) = super::codec::decode(&json, 1).unwrap();
    assert_eq!((s.count, s.realm, s.battle, s.lost), (p.s.count, p.s.realm, p.s.battle, p.s.lost));
    assert!(super::codec::decode("[]", 1).is_none());
}

/// 進んだ状態を、いろいろな大きさの画面へ描く。
fn draw(s: &mut State, show: &mut super::show::Show, frames: u32) {
    use ratzilla::ratatui::{backend::TestBackend, Terminal};
    for (w, h) in [(24, 16), (33, 29), (33, 60), (65, 47), (163, 49)] {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        for _ in 0..frames {
            (0..7).for_each(|_| {
                s.step(1.0 / 60.0);
                show.step(s, Default::default());
            });
            t.draw(|f| _ = super::render::render(s, show, f, f.area(), &mut crate::input::ClickState::new())).unwrap();
        }
    }
}

#[test]
fn every_realm_draws_at_any_size() {
    for r in 0..12 {
        let mut s = State::new(70 + r);
        (s.realm, s.battle) = (r, if r % 2 == 0 { BATTLES - 1 } else { 1 });
        (0..s.allies()).for_each(|k| s.count[k] = 12 + 14 * r);
        let mut show = super::show::Show::new(&s);
        while s.phase != Phase::Clash {
            s.step(DT);
        }
        for k in 0..s.allies() {
            s.charge[k] = 1.0;
            s.unleash(k);
        }
        draw(&mut s, &mut show, 20);
    }
}
