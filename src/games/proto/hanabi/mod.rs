use super::{Proto,Touch}; use crate::input::ClickState; use ratzilla::ratatui::{Frame,layout::Rect};
pub const SAVE_KEY:&str="proto_hanabi"; pub struct Hanabi; impl Hanabi{pub fn open(_:u32)->Self{Self}}
impl Proto for Hanabi{fn step(&mut self,_:Touch){} fn act(&mut self,_:u16){} fn key(&mut self,_:char){} fn save(&self){} fn render(&self,_:&mut Frame,_:Rect,_:&mut ClickState)->Option<Rect>{None}}
