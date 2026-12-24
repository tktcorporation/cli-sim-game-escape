//! 短夜 — 常夜灯のもう1つの遊び方の試作。
//!
//! 1回30秒前後の夜と、火種で伸ばす「灯の木」を交互に繰り返す。夜番
//! (`super::logic`) とは進行もセーブも独立している。

pub mod logic;
pub mod render;
pub mod save;
#[cfg(test)]
mod simulator;
