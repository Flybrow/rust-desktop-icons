use super::{State, ask, show, tab, view};
use crate::win::{root_at, visible, window_rect};
use std::cell::Cell;
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(in crate::fence) const SLIDE: usize = 12;
const LATER_MS: u32 = 2_000;

thread_local! {
    static HAND: Cell<isize> = const { Cell::new(0) };
}

pub(super) fn by_hand(h: HWND) -> bool {
    HAND.replace(0) == h.0 as isize
}

pub(super) fn step(h: HWND, by: i32) {
    if show(h, |s| s.count > 1) == Some(true) {
        HAND.set(h.0 as isize);
        ask(h, by);
    }
}

pub(super) fn arm(h: HWND) {
    let secs = tab(h).map_or(0, |(_, m)| m.secs);
    let ends = |s: &super::Show| s.film.as_ref().is_some_and(|f| f.path().is_some()) && s.reel.as_ref().is_none_or(|r| !r.failed());
    let on = secs > 0 && show(h, |s| s.count > 1 && s.state == State::Shown && !ends(s)) == Some(true);
    if on {
        crate::shell::dark::watch();
    }
    match on {
        true => _ = unsafe { SetTimer(Some(h), SLIDE, secs * 1000, None) },
        false => _ = unsafe { KillTimer(Some(h), SLIDE) },
    }
}

pub(super) fn spots(h: HWND) -> usize {
    if view(h, |v| v.unroll > 0.) == Some(true) { uncovered(h) } else { 0 }
}

pub(in crate::fence) fn uncovered(h: HWND) -> usize {
    let away = crate::shell::dark::dark() || crate::shell::absent() && !super::float::filled(h);
    if away || !visible(h) {
        return 0;
    }
    let r = window_rect(h);
    let at = |a: i32, b: i32, k: i32| a + (b - a) * k / 6;
    let spots = [1, 3, 5].map(|y| [1, 3, 5].map(|x| (at(r.left, r.right, x), at(r.top, r.bottom, y))));
    spots.as_flattened().iter().map(|p| root_at(*p)).filter(|w| *w == h || super::screen::engine_at(h, *w)).count()
}

fn seen(h: HWND) -> bool {
    view(h, |v| v.unroll >= 1. && !v.busy && v.drag.is_none() && v.edit.is_none()) == Some(true) && spots(h) > 0
}

pub(in crate::fence) fn due(h: HWND) {
    if tab(h).is_none() {
        let _ = unsafe { KillTimer(Some(h), SLIDE) };
    } else if seen(h) {
        let _ = unsafe { KillTimer(Some(h), SLIDE) };
        ask(h, 1);
    } else {
        unsafe { SetTimer(Some(h), SLIDE, LATER_MS, None) };
    }
}
