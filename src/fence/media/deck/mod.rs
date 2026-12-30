mod now;
mod paint;

pub(super) use paint::sign;

use super::{control, screen};
use crate::{
    app::{moves, with},
    domain::{media::deck::Part, motions::Motion},
    fence::{fx, pacer, view},
    layered::{FADE_MS, Frame, Skin},
    win::*,
};
use now::{now, plan};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::SetCapture, WindowsAndMessaging::*},
    },
    core::*,
};

pub(in crate::fence) const DECK: usize = 14;
const REST_MS: u32 = 2_500;
const CLASS: PCWSTR = w!("RustDesktopIcons.Deck");

struct Shown {
    on: HWND,
    hot: Option<Part>,
    drag: Option<f64>,
    hint: Option<String>,
    skin: Skin,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

pub fn register_class() {
    register(CLASS, Some(proc));
}

fn on<R>(h: HWND, f: impl FnOnce(&mut Shown) -> R) -> Option<R> {
    SHOWN.with_borrow_mut(|s| s.as_mut().filter(|s| s.on == h).map(f))
}

pub(super) fn hit(h: HWND, p: (i32, i32)) -> Option<Part> {
    on(h, |_| ())?;
    plan(h)?.0.hit(p)
}

fn make(h: HWND) -> Option<HWND> {
    let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    unsafe { CreateWindowExW(ex, CLASS, None, WS_POPUP, 0, 0, 1, 1, Some(h), None, Some(inst()), None) }.ok()
}

fn above(h: HWND) -> HWND {
    let before = unsafe { GetWindow(screen::pane(h).unwrap_or(h), GW_HWNDPREV) }.unwrap_or_default();
    let top = if unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0 { HWND_TOPMOST } else { HWND_TOP };
    if before.is_invalid() { top } else { before }
}

pub(super) fn close() {
    if let Some(s) = SHOWN.take() {
        let _ = unsafe { KillTimer(Some(s.on), DECK) };
    }
}

pub(super) fn gone(h: HWND) {
    if on(h, |_| ()).is_some() {
        close();
    }
}

fn free(h: HWND) -> bool {
    view(h, |v| v.unroll >= 1. && v.inside && v.drag.is_none() && !v.busy && v.tick.is_none()) == Some(true) && !super::super::masked(h)
}

pub(super) fn stir(h: HWND, p: (i32, i32)) {
    if SHOWN.with_borrow(|s| s.as_ref().is_some_and(|s| s.on != h)) {
        close();
    }
    let Some((d, _)) = plan(h).filter(|_| free(h)) else { return close() };
    if let Some(x) = on(h, |s| s.drag.is_some()).filter(|d| *d).map(|_| p.0) {
        on(h, |s| s.drag = Some(d.ratio(x)));
        return draw(h);
    }
    let hot = d.hit(p);
    if on(h, |_| ()).is_none() {
        let Some(window) = make(h) else { return };
        SHOWN.set(Some(Shown { on: h, hot, drag: None, hint: None, skin: Skin::new(window, moves(Motion::Photos), 0) }));
        pacer::join(h);
        draw(h);
    } else if on(h, |s| s.skin.turn(false) | (std::mem::replace(&mut s.hot, hot) != hot)) == Some(true) {
        pacer::join(h);
        draw(h);
    }
    unsafe { SetTimer(Some(h), DECK, REST_MS, None) };
}

pub(super) fn leave(h: HWND) {
    if on(h, |s| s.drag.is_none() && s.skin.turn(true)) == Some(true) {
        if moves(Motion::Photos) { pacer::join(h) } else { close() }
    }
}

pub(in crate::fence) fn rest(h: HWND) {
    let _ = unsafe { KillTimer(Some(h), DECK) };
    on(h, |s| s.hint = None);
    let paused = now(h).is_some_and(|n| !n.playing);
    if on(h, |s| s.hot.is_none()) == Some(true) && !paused {
        leave(h);
    } else {
        draw(h);
    }
}

pub(in crate::fence) fn fading(h: HWND) -> bool {
    on(h, |s| s.skin.fading()) == Some(true)
}

pub(in crate::fence) fn tick(h: HWND) {
    if !fading(h) {
        return;
    }
    if on(h, |s| s.skin.step(FADE_MS)) == Some(true) {
        close();
    }
    fx::settle(h);
}

pub(super) fn refresh(h: HWND) {
    if on(h, |_| ()).is_some() {
        draw(h);
    }
}

pub(super) fn hint(h: HWND, text: String) {
    if on(h, |s| s.hint = Some(text)).is_some() {
        unsafe { SetTimer(Some(h), DECK, REST_MS / 2, None) };
        draw(h);
    }
}

fn draw(h: HWND) {
    let Some((d, n)) = plan(h) else { return close() };
    let Some((hot, drag, hint)) = on(h, |s| (s.hot, s.drag, s.hint.clone())) else { return };
    let r = window_rect(h);
    let at = (r.left + d.bar.0, r.top + d.bar.1);
    let Some(mut frame) = Frame::new(d.bar.2 - d.bar.0, d.bar.3 - d.bar.1) else { return };
    with(|a| paint::paint(&mut frame, a, (&d, &n), (hot, drag, hint), &|v| scale(h, v)));
    #[cfg(debug_assertions)]
    frame.dump("deck");
    let fresh = on(h, |s| {
        s.skin.wear(frame, at);
        (s.skin.window, !visible(s.skin.window))
    });
    if let Some((window, true)) = fresh {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(window, Some(above(h)), 0, 0, 0, 0, flags) };
        let _ = unsafe { SetWindowPos(window, None, 0, 0, 0, 0, flags | SWP_NOZORDER | SWP_SHOWWINDOW) };
    }
}

pub(super) fn window(h: HWND, part: Part) {
    match part {
        Part::Pin => super::float::toggle(h),
        Part::Full => super::float::full(h),
        Part::Shut => super::float::shut(h),
        _ => {}
    }
}

pub(super) fn press(h: HWND, p: (i32, i32)) -> bool {
    let Some(part) = hit(h, p) else { return false };
    match part {
        Part::Play => control::toggle(h),
        Part::Back => super::slides::step(h, -1),
        Part::On => super::slides::step(h, 1),
        Part::Sound => control::mute(h),
        Part::Pin | Part::Full | Part::Shut => window(h, part),
        Part::Line => {
            if let Some((d, _)) = plan(h).filter(|(_, n)| n.len.is_some()) {
                on(h, |s| s.drag = Some(d.ratio(p.0)));
                unsafe { SetCapture(h) };
                draw(h);
            }
        }
    }
    true
}

pub(in crate::fence) fn up(h: HWND) -> bool {
    let Some(ratio) = on(h, |s| s.drag.take()).flatten() else { return false };
    free_mouse();
    if let Some(len) = now(h).and_then(|n| n.len) {
        control::seek(h, ratio * len);
    }
    true
}
