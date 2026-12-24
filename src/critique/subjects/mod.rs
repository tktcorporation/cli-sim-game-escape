//! 評価対象ゲームのアダプタ。

mod cookie;
mod everlight;
mod pachinko;

use crate::critique::probe::Subject;

pub fn all() -> Vec<Box<dyn Subject>> {
    vec![
        cookie(),
        everlight(),
        pachinko(),
    ]
}

pub fn cookie() -> Box<dyn Subject> {
    Box::new(cookie::CookieSubject::new())
}

pub fn everlight() -> Box<dyn Subject> {
    Box::new(everlight::EverlightSubject::new())
}

pub fn pachinko() -> Box<dyn Subject> {
    Box::new(pachinko::PachinkoSubject::new())
}
