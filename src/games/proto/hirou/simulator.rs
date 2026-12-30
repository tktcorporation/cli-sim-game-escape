//! 拾う剣 — 自動プレイ。土地が進む速さと、武器や印の選び方が効くかを測る。

use super::data::*;
use super::logic::{Arm, Cue, Phase, State};
use super::super::away::{Clock, HOUR};

const DT: f32 = 1.0 / 30.0;

struct Player {
    s: State,
    clock: f64,
    news: Vec<(f64, bool, String)>,
    /// 土地に合わせて武器を持ち替えるか。
    clever: bool,
    falls: u32,
}

impl Player {
    fn new(seed: u32, clever: bool) -> Self {
        Self { s: State::new(seed), clock: 0.0, news: vec![], clever, falls: 0 }
    }

    fn note(&mut self) {
        for c in std::mem::take(&mut self.s.cues) {
            let (big, what) = match c {
                Cue::NewArm(k) => (true, format!("武器 {}", k.name())),
                Cue::NewMark(m) => (true, format!("印 {}", m.name())),
                Cue::MarkUp(m, l) => (false, format!("印 {}{l}", m.name())),
                Cue::BossSlain(r) => (true, format!("土地{} {}", r + 2, land_of(r + 1).name)),
                Cue::Socket(n) => (true, format!("印の枠{n}")),
                Cue::Hare => (false, "兎".into()),
                Cue::Better(k, by, r) if by > 1.25 => (false, format!("{}{} ×{by:.1}", RARITY[r].0, k.map_or("鎧", Kind::name))),
                Cue::Fell => {
                    self.falls += 1;
                    continue;
                }
                _ => continue,
            };
            self.news.push((self.clock, big, what));
        }
    }

    /// 土地の敵に一番よく通る武器を持つ。主が見えたら、主に合わせる。
    fn choose(&mut self) {
        let land = land_of(self.s.region);
        let score = |k: Kind| {
            let Some(a) = self.s.arms[k as usize] else { return 0.0 };
            let (gap, weight, _) = k.swing();
            let foes: f64 = if self.s.wave == WAVES && self.s.eager { k.against(land.boss) } else { land.foes.iter().map(|&b| k.against(b) * if b == Body::Swarm && matches!(k, Kind::Hammer | Kind::Spear | Kind::Staff) { 2.0 } else { 1.0 }).sum::<f64>() / land.foes.len() as f64 };
            a.power * weight / gap as f64 * foes
        };
        let best = Kind::ALL.into_iter().max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap();
        self.s.hold(best);
        for m in Mark::ALL {
            if self.s.worn.len() < self.s.sockets() && self.s.marks[m as usize] > 0 && !self.s.worn.contains(&m) {
                self.s.wear(m);
            }
        }
    }

    fn watch(&mut self, secs: f64) {
        for i in 0..(secs / DT as f64) as u32 {
            self.s.step(DT, true);
            self.clock += DT as f64;
            if i % 30 == 0 {
                let order = if self.s.level[0] <= self.s.level[1] + 2 { [0, 1, 2] } else { [1, 0, 2] };
                order.into_iter().for_each(|k| _ = self.s.offer(k).1 <= self.s.dust && self.s.train(k));
                if self.clever {
                    self.choose();
                }
                if self.s.hare.is_some_and(|a| a > 2.0) {
                    let x = self.s.hare_x().unwrap();
                    self.s.tap(x, 3.0);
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
    for clever in [true, false] {
        let mut p = Player::new(3, clever);
        p.days(if clever { 7 } else { 2 });
        let mut last = 0.0;
        for (at, big, what) in p.news.iter().filter(|n| clever && (n.1 || n.0 < 900.0)) {
            eprintln!("{:>8} (+{:>7}) {} {what}", spell(*at), spell(at - last), if *big { "■" } else { " " });
            last = *at;
        }
        eprintln!("賢い{clever}: 土地{} 波{} 倒れ{} 段{:?} 攻{:.1e} 印{:?}", p.s.region + 1, p.s.wave, p.falls, p.s.level, p.s.attack(), p.s.marks);
    }
}

/// 土地 `r` に、同じ強さの武器を6種そろえて立つ。
fn standing(r: u32, seed: u32) -> State {
    let mut s = State::new(seed);
    s.region = r;
    let power = 2.6f64.powi(r as i32) * 1.6;
    s.arms = [Some(Arm { power, rarity: 1 }); KINDS];
    s.mail = Arm { power: power * 1e6, rarity: 1 };
    s.level = [r * 11, 0, 0];
    (s.eager, s.beaten) = (false, f64::MAX);
    s
}

fn kills(mut s: State, secs: u32) -> u32 {
    // 拾い物で強さがずれないよう、武器だけは毎秒戻す。
    let arms = s.arms;
    for _ in 0..secs {
        (0..30).for_each(|_| s.step(DT, false));
        s.arms = arms;
    }
    s.kills
}

fn best_arm(r: u32) -> Kind {
    let score = |k: Kind| (0..3).map(|seed| { let mut s = standing(r, 40 + seed); s.hold(k); kills(s, 60) }).sum::<u32>();
    Kind::ALL.into_iter().max_by_key(|&k| score(k)).unwrap()
}

#[test]
fn the_arm_that_clears_a_land_fastest_changes_from_land_to_land() {
    let best: Vec<Kind> = (0..LANDS.len() as u32).map(best_arm).collect();
    let mut kinds: Vec<usize> = best.iter().map(|&k| k as usize).collect();
    kinds.sort();
    kinds.dedup();
    assert!(kinds.len() >= 3, "{best:?}");
}

#[test]
fn every_mark_does_something_you_can_see() {
    for m in Mark::ALL {
        let mut with = standing(7, 8);
        with.region = 0;
        (with.region, with.marks[m as usize]) = (7, 3);
        with.mail.power = 2.6f64.powi(7) * 1.6;
        with.level[1] = 80;
        let mut without = with.clone();
        assert!(with.wear(m));
        let watch = |s: &mut State| {
            let mut shown = 0;
            for _ in 0..1_800 {
                s.step(DT, false);
                shown += s.cues.iter().filter(|c| matches!(c, Cue::Zap(..) | Cue::Spark(..))).count();
                shown += s.fires.len() + usize::from(s.twister.is_some()) + s.foes.iter().filter(|f| f.slow > 0.0).count();
                s.cues.clear();
            }
            (shown, s.kills, (s.dust * 1e3) as u64, s.hp.max(0.0) as u64)
        };
        assert_ne!(watch(&mut with), watch(&mut without), "{}", m.name());
    }
}

#[test]
fn new_ways_to_fight_open_quickly_and_keep_coming() {
    for seed in [3, 11, 29] {
        let mut p = Player::new(seed, true);
        p.watch(900.0);
        let big: Vec<f64> = p.news.iter().filter(|n| n.1).map(|n| n.0).collect();
        assert!(big.iter().filter(|&&t| t < 120.0).count() >= 5, "{big:?}");
        let gap = big.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(gap < 480.0 && p.s.region >= 4, "{gap} {}", p.s.region);
    }
}

#[test]
fn weeks_of_play_never_stop_or_lose_ground() {
    let mut p = Player::new(17, true);
    let mut region = 0;
    for _ in 0..14 {
        p.s.away(12.0 * HOUR);
        assert!(p.s.haul.unwrap().dust > 0.0, "土地{} {} {:?} 波{} {:?} 体{}/{} 攻{} {:?}", p.s.region + 1, p.s.held.name(), p.s.phase, p.s.wave, p.s.foes.iter().map(|f| (f.body, f.x, f.y, f.hp, f.max)).collect::<Vec<_>>(), p.s.hp, p.s.max_hp(), p.s.attack(), (p.s.falls, p.s.dust));
        p.watch(240.0);
        assert!(p.s.region >= region && p.s.attack().is_finite());
        region = p.s.region;
    }
    assert!(region >= 12, "{region}");
}

#[test]
fn a_save_brings_back_every_arm_and_mark() {
    let mut p = Player::new(5, true);
    p.watch(300.0);
    let json = super::codec::encode(&p.s, Clock::default()).unwrap();
    let (s, _) = super::codec::decode(&json, 1).unwrap();
    assert_eq!((s.region, s.marks, s.held, s.level), (p.s.region, p.s.marks, p.s.held, p.s.level));
    for (a, b) in s.arms.iter().zip(&p.s.arms) {
        assert_eq!(a.map(|a| a.rarity), b.map(|b| b.rarity));
        assert!(a.zip(*b).is_none_or(|(a, b)| (a.power / b.power - 1.0).abs() < 1e-9));
    }
    assert_eq!(s.worn, p.s.worn);
    assert!(super::codec::decode("{}", 1).is_none());
    assert!(matches!(s.phase, Phase::Stroll(_)));
}

#[test]
fn a_hare_caught_by_a_finger_pays_and_a_miss_costs_nothing() {
    let mut s = State::new(9);
    s.hare = Some(3.0);
    let (x, dust) = (s.hare_x().unwrap(), s.dust);
    s.tap(x + 60.0, 5.0);
    assert!(s.hare.is_some());
    s.tap(x, 5.0);
    assert!(s.hare.is_none() && s.dust > dust);
}

/// 進んだ状態を、いろいろな大きさの画面へ描く。
fn draw(s: &mut State, show: &mut super::show::Show, frames: u32) {
    use ratzilla::ratatui::{backend::TestBackend, Terminal};
    for (w, h) in [(24, 16), (33, 29), (33, 60), (65, 47), (163, 49)] {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        for _ in 0..frames {
            (0..7).for_each(|_| {
                s.step(1.0 / 60.0, true);
                show.step(s, Default::default());
            });
            t.draw(|f| _ = super::render::render(s, show, f, f.area(), &mut crate::input::ClickState::new())).unwrap();
        }
    }
}

#[test]
fn every_land_draws_at_any_size() {
    for r in 0..10 {
        let mut s = standing(r, 60 + r);
        s.marks = [2; MARKS];
        (0..5).for_each(|i| _ = s.wear(Mark::ALL[(i * 3 + r as usize) % MARKS]));
        s.hold(Kind::ALL[r as usize % KINDS]);
        s.eager = r % 2 == 0;
        s.wave = if s.eager { WAVES } else { 3 };
        let mut show = super::show::Show::new(&s);
        draw(&mut s, &mut show, 25);
    }
}

#[test]
fn a_glance_away_never_weakens_the_land() {
    for seed in 0..40 {
        let mut s = standing(5, 100 + seed);
        s.mail.power = 1.0;
        s.level = [0; 3];
        s.away(25.0);
        assert!(s.falls <= 14, "{}", s.falls);
    }
}
