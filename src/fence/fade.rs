use super::{anim, fx, pacer, paint, render, view};
use crate::{
    app::moves,
    domain::{anim::ease, motions::Motion},
    layered::Frame,
    render::mix,
};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(super) const SOON: f64 = 350.;
pub(super) const SLOW: f64 = 900.;
pub(super) const MELT: usize = 15;
const MELT_MS: f64 = 600.;
const STEP_MS: u32 = 66;

pub struct Fade {
    from: Frame,
    to: Option<Frame>,
    now: Frame,
    began: f64,
    ms: f64,
    soft: bool,
    pos: (i32, i32),
    alpha: u8,
}

impl Fade {
    fn mixed(&mut self, k: f32) -> bool {
        let Some(to) = self.to.as_mut() else { return false };
        mix(self.now.canvas.px(), self.from.canvas.px(), to.canvas.px(), (ease(k.clamp(0., 1.)) * 256.).round() as u32);
        true
    }
}

pub(super) fn running(h: HWND) -> bool {
    view(h, |v| v.fade.is_some()) == Some(true)
}

pub(super) fn still(h: HWND, why: Motion) -> Option<Frame> {
    if !moves(why) || anim::animating(h) || !crate::win::visible(h) {
        return None;
    }
    match view(h, |v| v.fade.take()).flatten() {
        Some(f) => Some(f.now),
        None => paint::now(h),
    }
}

pub(super) fn begin(h: HWND, from: Frame, ms: f64) {
    start(h, from, (ms, false));
}

pub(super) fn melt(h: HWND, from: Frame) {
    start(h, from, (MELT_MS, true));
}

fn start(h: HWND, mut from: Frame, (ms, soft): (f64, bool)) {
    from.compact();
    if let Some(now) = Frame::bare(from.w, from.h) {
        crate::perf::mark(if soft { Motion::Live } else { Motion::Photos }.mark(), h.0 as isize, 0.);
        view(h, |v| v.fade = Some(Fade { from, to: None, now, began: pacer::now(), ms, soft, pos: (0, 0), alpha: 255 }));
        match soft {
            true => _ = unsafe { SetTimer(Some(h), MELT, STEP_MS, None) },
            false => pacer::join(h),
        }
    }
    render(h);
}

pub(super) fn keep(h: HWND, mut frame: Frame, pos: (i32, i32), alpha: u8) -> Option<Frame> {
    let Some(mut f) = view(h, |v| v.fade.take()).flatten() else { return Some(frame) };
    let hurried = f.soft && f.to.is_some() && view(h, |v| v.inside) == Some(true);
    if hurried || (f.now.w, f.now.h) != (frame.w, frame.h) {
        fx::settle(h);
        return Some(frame);
    }
    frame.compact();
    (f.to, f.pos, f.alpha) = (Some(frame), pos, alpha);
    show(h, f);
    None
}

fn show(h: HWND, mut f: Fade) {
    if f.mixed(((pacer::now() - f.began) / f.ms) as f32) {
        f.now.present(h, f.pos, f.alpha);
    }
    view(h, |v| v.fade = Some(f));
}

pub(super) fn melted(h: HWND) {
    tick(h);
    if view(h, |v| v.fade.as_ref().is_some_and(|f| f.soft)) != Some(true) {
        let _ = unsafe { KillTimer(Some(h), MELT) };
    }
}

pub(super) fn tick(h: HWND) {
    let Some(f) = view(h, |v| v.fade.take()).flatten() else { return };
    if pacer::now() - f.began >= f.ms || anim::animating(h) {
        fx::settle(h);
        return match f.to.filter(|_| f.soft && !anim::animating(h)) {
            Some(to) => {
                to.present(h, f.pos, f.alpha);
                paint::store(h, Some(to));
            }
            None => render(h),
        };
    }
    show(h, f);
}
