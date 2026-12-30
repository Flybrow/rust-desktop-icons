mod offer;
mod paint;
mod plan;
pub mod swap;

use crate::{
    app::{screens, with},
    domain::{
        lasso::Lasso,
        part::{Area, overlap},
        pins::key,
        system::Sys,
    },
    fence, keep,
    shell::hide::{Desk, listview},
    tray::timers,
    visibility::mouse,
    win::*,
};
pub use offer::register_class;
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    System::SystemInformation::GetTickCount,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

const LATE_MS: u32 = 150;
const HELD_MS: u32 = 50;
const DONE_MS: u32 = 60;
const CLEAR_MS: u32 = 300;
const ABSENT_MS: u32 = 2_000;
const SOON_MS: u32 = 300;
const GRID: (i32, i32) = (16, 9);

type Desktop = (u32, u32);

thread_local! {
    static HOOK: Cell<Option<(isize, Desktop)>> = const { Cell::new(None) };
    static LASSO: Cell<Option<Lasso>> = const { Cell::new(None) };
    static OVER: Cell<Option<u64>> = const { Cell::new(None) };
}

fn desktop() -> Option<Desktop> {
    listview().or_else(progman).map(process_of).filter(|(_, thread)| *thread != 0)
}

fn hook((pid, thread): Desktop) -> Option<isize> {
    let (from, to) = (EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTUREEND);
    let h = unsafe { SetWinEventHook(from, to, None, Some(event), pid, thread, WINEVENT_OUTOFCONTEXT) };
    (!h.is_invalid()).then_some(h.0 as isize)
}

fn full(list: HWND, screens: &[Area]) -> bool {
    let (h, mut r) = (front(), RECT::default());
    let _ = unsafe { GetWindowRect(h, &mut r) };
    let area = (r.left, r.top, r.right, r.bottom);
    process_of(h).1 != process_of(list).1 && !maximized(h) && screens.iter().any(|s| overlap(area, *s) == Some(*s))
}

fn seen() -> bool {
    let screens = screens::rects();
    let Some(list) = listview().filter(|l| !full(*l, &screens)) else { return false };
    let on = |(l, t, r, b): Area, i: i32, k: i32| {
        let at = |a: i32, z: i32, i: i32, n: i32| a + (z - a) * (2 * i + 1) / (2 * n);
        unsafe { WindowFromPoint(POINT { x: at(l, r, i, GRID.0), y: at(t, b, k, GRID.1) }) == list }
    };
    screens.into_iter().any(|s| (0..GRID.0 * GRID.1).any(|n| on(s, n % GRID.0, n / GRID.0)))
}

pub fn look() {
    if LASSO.get().is_none() && HOOK.get().is_some() {
        timers::set(timers::LASSO, Some(SOON_MS));
    }
}

pub fn sync() {
    let on = keep::live() && with(|a| a.cfg.lasso) == Some(true);
    let desk = on.then(desktop).flatten();
    if HOOK.get().map(|h| h.1) != desk {
        if let Some((h, _)) = HOOK.take() {
            let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(h as _)) };
        }
        HOOK.set(desk.and_then(|d| Some((hook(d)?, d))));
        LASSO.set(None);
        offer::close();
    }
    let ready = HOOK.get().is_some() && (swap::busy() || seen());
    if !ready {
        swap::over();
    }
    mouse::want(mouse::BOX, ready);
    timers::set(timers::LASSO, (on && !ready).then_some(ABSENT_MS));
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, e: u32, h: HWND, _: i32, _: i32, _: u32, time: u32) {
    if unsafe { GetTickCount() }.wrapping_sub(time) > LATE_MS {
        return;
    }
    let from = swap::from();
    let (list, held) = (from.is_some() && listview() == Some(h) && visible(h), main_held());
    let was = LASSO.get().unwrap_or_default();
    let now = if e == EVENT_SYSTEM_CAPTURESTART {
        offer::close();
        was.taken(list, held, from.unwrap_or_default())
    } else {
        was.freed(list, held, cursor_pos())
    };
    follow(now);
}

fn follow(l: Lasso) {
    LASSO.set(Some(l).filter(|l| !l.idle()));
    timers::set(timers::LASSO, (!l.idle()).then_some(if l.ended() { DONE_MS } else { HELD_MS }));
}

pub fn tick() {
    let Some(l) = LASSO.get() else { return sync() };
    let (next, drawn) = l.tick(main_held());
    follow(next);
    if next.idle() {
        swap::over();
    }
    drawn.into_iter().for_each(offer::show);
}

pub fn clear_soon(fence: u64) {
    if keep::live() {
        OVER.set(Some(fence));
        timers::set(timers::CLEAR, Some(CLEAR_MS));
    }
}

pub fn clear() {
    if buttons_down() {
        return;
    }
    timers::set(timers::CLEAR, None);
    let Some(((area, ..), desk)) = OVER.take().and_then(fence::around).zip(Desk::open()) else { return };
    let Some((pins, placed)) = with(|a| (a.cfg.pin_keys(), a.cfg.placed())) else { return };
    let left = |p: &std::path::PathBuf| match Sys::of(p) {
        Some(s) => !placed.contains(&s),
        None => !pins.contains(&key(p)),
    };
    let icons: Vec<_> = desk.beneath(area).into_iter().filter(left).collect();
    if !icons.is_empty() {
        desk.uncover(&icons, &fence::footprints());
    }
}
