//! 留守の時計。画面を離れていた秒数を測る。

use serde::{Deserialize, Serialize};

pub const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;

/// 最後に見た時刻 (秒)。0 は未計測。
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Clock(f64);

impl Clock {
    /// 前に呼ばれてから過ぎた秒数。`least` 秒より短い途切れ (処理落ちなど) は留守とみなさない。
    pub fn gap(&mut self, least: f64) -> Option<f64> {
        self.see(now_secs(), least)
    }

    fn see(&mut self, now: f64, least: f64) -> Option<f64> {
        // 端末の時計が戻された時は、そこから数え直す。
        let gap = if self.0 > 0.0 { now - self.0 } else { 0.0 };
        self.0 = now;
        (gap >= least).then_some(gap)
    }
}

#[cfg(target_arch = "wasm32")]
fn now_secs() -> f64 {
    js_sys::Date::now() / 1000.0
}

#[cfg(not(target_arch = "wasm32"))]
fn now_secs() -> f64 {
    0.0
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
        assert_eq!(c.see(1000.0, 20.0), None, "初回は留守ではない");
        assert_eq!(c.see(1005.0, 20.0), None);
        assert_eq!(c.see(1065.0, 20.0), Some(60.0));
        assert_eq!(c.see(500.0, 20.0), None);
        assert_eq!(c.see(560.0, 20.0), Some(60.0));
    }
}
