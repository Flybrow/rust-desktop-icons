use super::Frame;
use crate::{domain::anim, win::now_ms};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::DestroyWindow};

pub const FADE_MS: u32 = 160;

pub struct Skin {
    pub window: HWND,
    frame: Option<Frame>,
    at: (i32, i32),
    slide: i32,
    shade: f32,
    leaving: bool,
    tick: f64,
}

impl Skin {
    pub fn new(window: HWND, fades: bool, slide: i32) -> Self {
        Skin { window, frame: None, at: (0, 0), slide, shade: if fades { 0. } else { 1. }, leaving: false, tick: now_ms() }
    }

    pub fn wear(&mut self, frame: Frame, at: (i32, i32)) {
        (self.frame, self.at) = (Some(frame), at);
        self.present();
    }

    pub fn turn(&mut self, leaving: bool) -> bool {
        let turned = self.leaving != leaving;
        if turned {
            (self.leaving, self.tick) = (leaving, now_ms());
        }
        turned
    }

    pub fn fading(&self) -> bool {
        self.shade < 1. || self.leaving
    }

    pub fn step(&mut self, ms: u32) -> bool {
        let (now, to) = (now_ms(), if self.leaving { 0. } else { 1. });
        self.shade = anim::advance(self.shade, to, (now - self.tick).max(0.) as f32, ms);
        self.tick = now;
        self.present();
        self.leaving && self.shade == 0.
    }

    fn present(&self) {
        let shown = anim::ease(self.shade);
        if let Some(f) = &self.frame {
            f.present(
                self.window,
                (self.at.0, self.at.1 + ((1. - shown) * self.slide as f32).round() as i32),
                (shown * 255.).round() as u8,
            );
        }
    }
}

impl Drop for Skin {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}
