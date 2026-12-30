//! 自販機の塔 — 見せ方の状態。保存しない。遊びの出来事を受け取り、光・知らせ・音に変える。

use std::cell::Cell;

use super::album;
use super::data::{Guest, FLOORS, TOWER};
use super::logic::{Crate, Event, State, Upgrade, GUEST_STAY};
use super::news;
use crate::dot_field::Rgb;
use crate::games::proto::away::spell;
use crate::games::proto::Touch;
use crate::sound;

/// 1つの階の高さ (行)。右の値札とぴったり並ぶ。
pub const ROWS: i32 = 5;
/// 知らせを出しておく秒数。
const TOAST: f32 = 3.4;
const NEWS_EVERY: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Tower,
    Album,
    Noren,
}

/// 指やご褒美から飛び散る粒。位置は面の割合。
#[derive(Clone, Copy, Debug)]
pub struct Pop {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub tone: Rgb,
    pub big: bool,
}

pub struct Show {
    pub page: Page,
    /// 一番下から何行ぶん上を見ているか。
    pub scroll: f32,
    aim: Option<f32>,
    held: Option<(f32, f32)>,
    /// 描いた時の面の高さ (行)。触れた所の計算に使う。
    pub rows: Cell<i32>,
    pub flash: [f32; FLOORS],
    pub pops: Vec<Pop>,
    pub toast: Option<(String, String, Rgb, f32)>,
    pub news: String,
    news_age: f32,
    news_seed: u32,
    /// 数字は毎フレーム変えると画面全体の塗り直しになるので、間引いて見せる。
    pub money: f64,
    pub rate: f64,
    ticks: u32,
    /// 1度に買う数。0 は「次の飾りまで」。
    pub bulk: u32,
    pub picked: usize,
    /// のれん分けの確かめ。
    pub sure: bool,
    pub fresh_sticker: bool,
    pub time: f32,
    /// 開いた時に、てっぺんを映し終えたか。
    settled: bool,
}

impl Show {
    pub fn new(s: &State) -> Self {
        Self {
            page: Page::Tower,
            scroll: 0.0,
            aim: None,
            held: None,
            rows: Cell::new(30),
            flash: [0.0; FLOORS],
            pops: vec![],
            toast: None,
            news: news::pick(s, 0),
            news_age: 0.0,
            news_seed: 0,
            money: s.money,
            rate: s.rate(),
            ticks: 0,
            bulk: 1,
            picked: 0,
            sure: false,
            fresh_sticker: false,
            time: 0.0,
            settled: false,
        }
    }

    /// 次に建つ階とその先の影まで見える位置。
    fn home(&self, s: &State) -> f32 {
        let shown = (s.open() + 2).min(s.limit().max(s.open()));
        (shown as i32 * ROWS - self.rows.get()).max(0) as f32
    }

    pub fn say(&mut self, title: impl Into<String>, line: impl Into<String>, tone: Rgb) {
        self.toast = Some((title.into(), line.into(), tone, TOAST));
    }

    pub fn go(&mut self, page: Page) {
        self.page = if self.page == page { Page::Tower } else { page };
        self.sure = false;
        if self.page == Page::Album {
            self.fresh_sticker = false;
        }
    }

    /// 今のお客の位置 (面の割合)。
    pub fn guest_at(s: &State) -> Option<(Guest, f32, f32)> {
        let v = s.visit?;
        let t = (v.age / GUEST_STAY) as f32;
        let x = if v.left { 1.15 - 1.3 * t } else { -0.15 + 1.3 * t };
        let bob = if v.guest == Guest::Cat || v.guest == Guest::Fox { (v.age as f32 * 5.0).sin().abs() * -0.012 } else { (v.age as f32 * 1.3).sin() * 0.03 };
        Some((v.guest, x, v.lane + bob))
    }

    pub fn step(&mut self, s: &mut State, touch: Touch) {
        let dt = 1.0 / 60.0;
        self.time += dt;
        self.ticks += 1;
        if !self.settled && self.ticks > 6 {
            (self.scroll, self.settled) = (self.home(s), true);
        }
        match self.page {
            Page::Tower => self.touch(s, touch),
            Page::Album if touch.pressed => self.picked = album::under(touch.x, touch.y),
            _ => {}
        }
        if let Some(aim) = self.aim {
            self.scroll += (aim - self.scroll) * 0.10;
            if (aim - self.scroll).abs() < 0.2 {
                (self.scroll, self.aim) = (aim, None);
            }
        }
        self.scroll = self.scroll.clamp(0.0, self.home(s));
        self.flash.iter_mut().for_each(|f| *f = (*f - dt / 0.9).max(0.0));
        self.pops.retain_mut(|p| {
            p.age += dt;
            p.age < if p.big { 1.2 } else { 0.6 }
        });
        self.toast = self.toast.take().map(|(a, b, c, t)| (a, b, c, t - dt)).filter(|t| t.3 > 0.0);
        self.news_age += dt;
        if self.news_age > NEWS_EVERY {
            (self.news_age, self.news_seed) = (0.0, self.news_seed + 1);
            self.news = news::pick(s, self.news_seed);
        }
        if self.ticks.is_multiple_of(12) {
            (self.money, self.rate) = (s.money, s.rate());
        }
        self.hear(s);
    }

    fn touch(&mut self, s: &mut State, t: Touch) {
        if t.pressed {
            if let Some((g, x, y)) = Self::guest_at(s) {
                if (x - t.x).abs() < 0.20 && (y - t.y).abs() < 0.11 {
                    s.catch();
                    self.pops.push(Pop { x, y, age: 0.0, tone: g.tone(), big: true });
                    return;
                }
            }
            self.held = Some((t.y, self.scroll));
            self.aim = None;
            s.tap();
            self.pops.push(Pop { x: t.x, y: t.y, age: 0.0, tone: [1.0, 0.82, 0.40], big: false });
        } else if let (true, Some((y, from))) = (t.down, self.held) {
            self.scroll = from + (t.y - y) * self.rows.get() as f32;
        } else {
            self.held = None;
        }
    }

    /// 出来事を、目と耳に届く形にする。
    fn hear(&mut self, s: &mut State) {
        for e in std::mem::take(&mut s.events) {
            let sound = match e {
                Event::Tapped => sound::TICK,
                Event::Bought(k) => {
                    self.flash[k] = self.flash[k].max(0.55);
                    sound::PURCHASE
                }
                Event::Opened(k) => {
                    self.flash[k] = 1.0;
                    self.aim = Some(self.home(s));
                    self.say(format!("{}の階", TOWER[k].item), s.title(), TOWER[k].tone);
                    (self.news, self.news_age) = (news::opened(k).into(), 0.0);
                    sound::FLOOR_CLEAR
                }
                Event::Ranked(k, r) => {
                    self.flash[k] = 1.0;
                    self.say(format!("{} ×2", TOWER[k].item), news::ranked(r), TOWER[k].tone);
                    sound::LEVEL_UP
                }
                Event::Upgraded(what) => {
                    if let Upgrade::Better(k) = what {
                        self.flash[k] = 1.0;
                    } else {
                        self.flash = [1.0; FLOORS];
                    }
                    sound::ENHANCE
                }
                Event::Sticker(_) => {
                    self.fresh_sticker = true;
                    sound::SELECT
                }
                Event::Appeared(_) => sound::EMBER,
                Event::Caught(g) => {
                    let (title, line) = news::caught(g, s);
                    self.say(title, line, g.tone());
                    if g == Guest::Alien {
                        self.aim = Some(self.home(s));
                    }
                    sound::GACHA
                }
                Event::Truck => {
                    self.say("問屋が来た", "", [1.0, 0.78, 0.40]);
                    sound::SELECT
                }
                Event::Took(c) => {
                    if let Crate::Boost(k, _) | Crate::Cheap(k) = c {
                        self.flash[k] = 1.0;
                    }
                    sound::ENHANCE
                }
                Event::Fest => {
                    self.say("祭り ×5", "", [1.0, 0.44, 0.34]);
                    sound::VICTORY
                }
                Event::FestReady => sound::SELECT,
                Event::Moved => {
                    (self.page, self.sure) = (Page::Tower, false);
                    (self.scroll, self.aim) = (0.0, None);
                    self.say(format!("{}つ目の町", s.town + 1), format!("のれん {}枚", s.noren), [1.0, 0.80, 0.42]);
                    sound::VICTORY
                }
            };
            sound::play(sound);
        }
        if let Some(h) = s.haul.take() {
            self.say(format!("{}ぶり", spell(h.secs)), format!("+¥{}", yen(h.coins)), [1.0, 0.80, 0.42]);
            self.money = s.money;
            self.aim = Some(self.home(s));
        }
    }

    /// まとめ買いの数を切り替える。
    pub fn turn_bulk(&mut self) {
        self.bulk = match self.bulk {
            1 => 10,
            10 => 0,
            _ => 1,
        };
    }

    /// その階で、次に押すと買う台数。
    pub fn amount(&self, s: &State, k: usize) -> u32 {
        match self.bulk {
            _ if s.count[k] == 0 => 1,
            0 => super::data::RANKS.iter().find(|&&n| n > s.count[k]).map_or(10, |n| n - s.count[k]),
            n => n,
        }
    }
}

/// 金額の読み。小さいうちは小数も見せて、伸びが分かるようにする。
pub fn yen(n: f64) -> String {
    const UNITS: [(f64, &str); 9] = [(1e36, "澗"), (1e32, "溝"), (1e28, "穣"), (1e24, "秭"), (1e20, "垓"), (1e16, "京"), (1e12, "兆"), (1e8, "億"), (1e4, "万")];
    for (size, name) in UNITS {
        if n >= size {
            let v = n / size;
            return match v {
                v if v < 10.0 => format!("{:.2}{name}", (v * 100.0).floor() / 100.0),
                v if v < 100.0 => format!("{:.1}{name}", (v * 10.0).floor() / 10.0),
                v => format!("{:.0}{name}", v.floor()),
            };
        }
    }
    if n < 10.0 && n.fract() > 0.04 { format!("{:.1}", n) } else { format!("{:.0}", n.floor()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_never_reads_higher_than_it_is_and_stays_short() {
        for (n, want) in [(0.4, "0.4"), (9.0, "9"), (999.9, "999"), (12_345.0, "1.23万"), (9.999e7, "9999万"), (1.0e8, "1.00億"), (3.456e13, "34.5兆")] {
            assert_eq!(yen(n), want);
        }
        assert!(yen(2.5e38).ends_with('澗'));
    }

    #[test]
    fn dragging_looks_up_the_tower_and_a_new_floor_pulls_the_view_to_it() {
        let mut s = State::new(1);
        s.count = [1; FLOORS];
        let mut v = Show::new(&s);
        v.settled = true;
        s.events.clear();
        let press = |x: f32, y: f32, pressed: bool| Touch { x, y, down: true, pressed, released: false };
        v.step(&mut s, press(0.5, 0.2, true));
        v.step(&mut s, press(0.5, 0.6, false));
        assert!((v.scroll - 12.0).abs() < 0.1, "{}", v.scroll);
        let mut s = State::new(1);
        s.count[..9].fill(1);
        s.money = 1e30;
        assert!(s.buy(9, 1));
        let mut v = Show::new(&s);
        (0..240).for_each(|_| v.step(&mut s, Touch::default()));
        assert_eq!(v.scroll, 12.0 * ROWS as f32 - 30.0);
    }
}
