//! 留守の時計。離れていた秒数を測り、試作用の「時間を進める」もここへ足す。

use serde::{Deserialize, Serialize};

/// これより短い途切れは留守とみなさない (処理落ちやタブの一瞬の切り替え)。
const MIN_GAP: f64 = 20.0;
pub const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Clock {
    /// 最後に見た時刻 (この端末の地方時、秒)。0 は未計測。
    last: f64,
    /// 「時間を進める」で先送りした合計。
    ahead: f64,
}

impl Clock {
    /// 前に呼ばれてから過ぎた秒数。留守と呼べる長さの時だけ返す。
    pub fn gap(&mut self) -> Option<f64> {
        self.see(local_secs() + self.ahead)
    }

    fn see(&mut self, now: f64) -> Option<f64> {
        let gap = if self.last > 0.0 { now - self.last } else { 0.0 };
        self.last = now;
        (gap >= MIN_GAP).then_some(gap)
    }

    /// 時計を先へ進める。返す秒数を留守として扱う。
    pub fn skip(&mut self, secs: f64) -> f64 {
        self.ahead += secs;
        self.last = local_secs() + self.ahead;
        secs
    }

    /// 何日目か。午前0時に変わる。
    pub fn day(&self) -> u32 {
        ((local_secs() + self.ahead) / DAY).max(0.0) as u32
    }
}

#[cfg(target_arch = "wasm32")]
fn local_secs() -> f64 {
    let now = js_sys::Date::new_0();
    now.get_time() / 1000.0 - now.get_timezone_offset() * 60.0
}

#[cfg(not(target_arch = "wasm32"))]
fn local_secs() -> f64 {
    1_000.0 * DAY
}

/// 「8時間」「35分」のような長さの読み。
pub fn spell(secs: f64) -> String {
    match secs {
        s if s >= DAY => format!("{}日", (s / DAY) as u32),
        s if s >= HOUR => format!("{}時間", (s / HOUR) as u32),
        s => format!("{}分", (s / 60.0).max(1.0) as u32),
    }
}

/// 桁の大きい数を短く読ませる。
pub fn short(n: f64) -> String {
    match n {
        n if n >= 1e20 => format!("{:.1}垓", n / 1e20),
        n if n >= 1e16 => format!("{:.1}京", n / 1e16),
        n if n >= 1e12 => format!("{:.1}兆", n / 1e12),
        n if n >= 1e8 => format!("{:.1}億", n / 1e8),
        n if n >= 1e5 => format!("{:.0}万", n / 1e4),
        n if n >= 1e4 => format!("{:.1}万", n / 1e4),
        n => format!("{}", n as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_absences_count_and_a_clock_set_back_is_ignored() {
        let mut c = Clock::default();
        assert_eq!(c.see(1000.0), None, "初回は留守ではない");
        assert_eq!(c.see(1005.0), None);
        assert_eq!(c.see(1065.0), Some(60.0));
        assert_eq!(c.see(500.0), None);
        assert_eq!(c.see(560.0), Some(60.0));
    }

    #[test]
    fn skipping_a_day_moves_the_calendar() {
        let mut c = Clock::default();
        let today = c.day();
        assert_eq!(c.skip(DAY), DAY);
        assert_eq!(c.day(), today + 1);
        assert_eq!(c.gap(), None, "進めた分を二重に数えない");
    }
}
