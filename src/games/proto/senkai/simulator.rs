//! 千回目の勇者 — 自動プレイ。一生の長さ、技が増える間隔、選び方の差を測る。

use super::data::*;
use super::logic::{Cue, Phase, State};
use super::super::away::{Clock, HOUR};

const DT: f32 = 1.0 / 30.0;

struct Player {
    s: State,
    clock: f64,
    /// 札をすぐ選び、技を伸ばすか。偽なら勇者に任せる。
    keen: bool,
    news: Vec<(f64, bool, String)>,
    spans: Vec<f32>,
}

impl Player {
    fn new(seed: u32, keen: bool) -> Self {
        Self { s: State::new(seed), clock: 0.0, keen, news: vec![], spans: vec![] }
    }

    fn watch(&mut self, secs: f64) {
        for i in 0..(secs / DT as f64) as u32 {
            self.s.step(DT);
            self.clock += DT as f64;
            if i % 15 != 0 {
                continue;
            }
            let order = if self.s.perm[0] <= self.s.perm[1] + 1 { [2, 0, 1] } else { [2, 1, 0] };
            order.into_iter().for_each(|k| _ = self.s.buy(k));
            if self.keen && !self.s.offer.is_empty() {
                let i = self.pick();
                self.s.choose(i);
            }
            for c in std::mem::take(&mut self.s.cues) {
                let (big, what) = match c {
                    Cue::Learned(c) => (true, format!("札 {}", DECK[c].name)),
                    Cue::Ascended(w) => (true, format!("世界{} {}", w + 1, world(w).name)),
                    Cue::Awake(c) => (false, format!("覚醒 {}", DECK[c].awake)),
                    Cue::Pair(p) => (false, format!("組 {}", PAIRS[p].2)),
                    Cue::Died { .. } => {
                        self.spans.push(self.s.last.secs);
                        continue;
                    }
                    _ => continue,
                };
                self.news.push((self.clock, big, what));
            }
        }
    }

    /// 組になる技と、伸ばしている技を優先する。
    fn pick(&self) -> usize {
        let s = &self.s;
        let score = |c: usize| {
            let mate = PAIRS.iter().any(|p| (p.0 == c && s.cards[p.1] > 0) || (p.1 == c && s.cards[p.0] > 0));
            match c {
                10 | 11 => 3.5,
                12 => 2.4,
                13 => 1.0,
                _ if s.cards[c] == 0 => 2.5 + if mate { 2.0 } else { 0.0 },
                _ => 3.0 + s.cards[c] as f32 * 0.5,
            }
        };
        (0..s.offer.len()).max_by(|&a, &b| score(s.offer[a]).total_cmp(&score(s.offer[b]))).unwrap()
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
    for keen in [true, false] {
        let mut p = Player::new(3, keen);
        p.days(3);
        let mut last = 0.0;
        for (at, _, what) in p.news.iter().filter(|n| keen && n.1) {
            eprintln!("■{:>8} (+{:>7}) {what}", spell(*at), spell(at - last));
            last = *at;
        }
        eprintln!("賢い{keen}: 世界{} 一生{} 最長{:.0}秒 恒久{:?} 魂{:.1e} 最初の一生{:?}", p.s.world + 1, p.s.lives, p.s.best, p.s.perm, p.s.souls, p.spans.iter().take(16).map(|s| *s as u32).collect::<Vec<_>>());
    }
}

#[test]
#[ignore = "種を変えた時のばらつき"]
fn spread() {
    for seed in [5, 9, 21, 33] {
        for keen in [true, false] {
            let mut p = Player::new(seed, keen);
            p.watch(1_200.0);
            let worlds: Vec<String> = p.news.iter().filter(|n| n.2.starts_with("世界")).map(|n| spell(n.0)).collect();
            eprintln!("■種{seed} 賢い{keen}: {worlds:?} {:?}", p.spans.iter().map(|s| *s as u32).collect::<Vec<_>>());
        }
    }
}

#[test]
fn a_life_lasts_about_a_minute_and_always_ends() {
    for seed in [2, 13, 40] {
        let mut p = Player::new(seed, true);
        p.watch(1_200.0);
        let mean = p.spans.iter().sum::<f32>() / p.spans.len() as f32;
        assert!((35.0..115.0).contains(&mean), "{mean} {:?}", p.spans);
        assert!(p.spans.iter().all(|&s| s < 220.0), "{:?}", p.spans);
        assert!(p.s.lessons >= 9, "{}", p.s.lessons);
    }
}

#[test]
fn the_next_world_comes_the_first_evening_and_later_ones_within_days() {
    for seed in [3, 9] {
        let mut p = Player::new(seed, true);
        p.watch(2_400.0);
        assert!(p.s.world >= 1, "{}", p.s.world);
        p.days(4);
        assert!((4..=24).contains(&p.s.world), "{}", p.s.world);
    }
}

/// 決まった札だけを持って40秒戦い、倒した数。
fn slain(cards: &[(usize, u32)]) -> u32 {
    [7, 19, 31, 52].into_iter().map(|seed| {
        let mut s = State::new(seed);
        s.world = 1;
        s.be_born();
        s.perm = [9, 60, 0];
        s.hp = s.max_hp();
        s.cards = [0; CARDS];
        cards.iter().for_each(|&(c, l)| s.cards[c] = l);
        for _ in 0..(40.0 / DT) as u32 {
            s.pending = 0;
            s.step(DT);
        }
        s.kills
    }).sum()
}

#[test]
fn every_skill_alone_can_clear_a_path() {
    let list: Vec<_> = (0..SKILLS).filter(|&c| c != 8).map(|c| (DECK[c].name, slain(&[(c, 3)]))).collect();
    assert!(list.iter().all(|s| s.1 >= 40), "{list:?}");
}

#[test]
fn cards_that_belong_together_beat_the_same_cards_apart() {
    for (a, b, name, _) in PAIRS {
        let (one, other, both) = (slain(&[(a, 3)]), slain(&[(b, 3)]), slain(&[(a, 3), (b, 3)]));
        assert!(both * 5 > one.max(other) * 6, "{name} {one} {other} {both}");
    }
    assert!(slain(&[(0, 5)]) > slain(&[(0, 4)]));
}

#[test]
fn dying_never_takes_anything_that_was_kept() {
    let mut p = Player::new(8, false);
    let (mut souls, mut perm) = (0.0, [0; 3]);
    for _ in 0..20 {
        p.s.step(DT);
        (0..(30.0 / DT) as u32).for_each(|_| p.s.step(DT));
        assert!(p.s.souls >= souls && p.s.perm >= perm);
        (souls, perm) = (p.s.souls, p.s.perm);
    }
    assert!(souls > 0.0 && p.s.lives > 0 && matches!(p.s.phase, Phase::Alive | Phase::Dying(_) | Phase::Rising(_)));
}

#[test]
fn a_save_keeps_what_outlives_a_life() {
    let mut p = Player::new(5, true);
    p.watch(400.0);
    let json = super::codec::encode(&p.s, Clock::default()).unwrap();
    let (s, _) = super::codec::decode(&json, 1).unwrap();
    assert_eq!((s.lives, s.lessons, s.world, s.perm), (p.s.lives, p.s.lessons, p.s.world, p.s.perm));
    assert!(s.souls >= p.s.souls);
    assert!(super::codec::decode("0", 1).is_none());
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
fn every_world_draws_at_any_size() {
    for w in 0..10 {
        let mut s = State::new(80 + w);
        s.world = w;
        s.perm = [w * 9, w * 9 + 20, 3];
        s.be_born();
        s.cards = [3; CARDS];
        s.cards[w as usize] = TOP;
        s.age = 74.0;
        let mut show = super::show::Show::new(&s);
        draw(&mut s, &mut show, 30);
    }
}

#[test]
fn only_the_lord_opens_the_next_world() {
    let mut s = State::new(3);
    s.perm = [30, 90, 0];
    s.be_born();
    // 節目の大物が残ったまま、主を迎える。
    while !s.lord {
        s.cards = [0; CARDS];
        s.step(DT);
    }
    s.foes.iter_mut().filter(|f| f.breed == Breed::Boss).rev().skip(1).for_each(|f| f.hp = -1.0);
    s.step(DT);
    assert_eq!((s.world, s.boss().is_some()), (0, true));
    s.foes.iter_mut().for_each(|f| f.hp = -1.0);
    s.step(DT);
    assert_eq!(s.world, 1);
}

#[test]
fn souls_are_counted_once_however_the_page_is_closed() {
    let reopen = |s: &State| super::codec::decode(&super::codec::encode(s, Clock::default()).unwrap(), 1).unwrap().0.souls;
    let mut s = State::new(12);
    while s.pot < 1.0 {
        s.step(DT);
    }
    assert!((reopen(&s) - s.pot).abs() < 1e-6);
    let pot = s.pot;
    let mut t = s.clone();
    t.away(30.0);
    assert_eq!((t.pot, t.lives), (pot, 0));
    t.away(HOUR);
    assert!(t.souls > pot && t.pot == 0.0);
    while s.phase == Phase::Alive {
        s.step(DT);
    }
    assert!((reopen(&s) - s.souls).abs() < 1e-6);
}
