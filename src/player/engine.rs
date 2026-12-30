use super::orders::{News, Place, Size};
use std::sync::Arc;

pub type Tell = Arc<dyn Fn(News) + Send + Sync>;

const KEPT: i32 = 1600;

pub struct Still {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

pub fn still_size((w, h): Size) -> Size {
    let k = (KEPT as f32 / w.max(h).max(1) as f32).min(1.);
    (((w as f32 * k) as i32).max(1), ((h as f32 * k) as i32).max(1))
}

pub trait Engine {
    fn place(&mut self, at: Place);
    fn play(&mut self, on: bool);
    fn seek(&mut self, _to: f64) {}
    fn sound(&mut self, volume: f32, muted: bool);
    fn snap(&mut self) -> Option<Still> {
        None
    }
    fn heard(&mut self, _event: (u32, usize, u32)) {}
}
