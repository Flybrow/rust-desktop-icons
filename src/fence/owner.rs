use super::{items, media, window::raise};
use crate::{
    domain::kept::{Front, Kept},
    tray::{self, timers},
    win::{
        activate, active, desk_host, forget_last, front, is_desktop, last_active, mouse_held, on_desktop, ours, process_of, tie, visible,
    },
};
use std::cell::Cell;
use windows::Win32::{
    Foundation::HWND,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

pub const ADOPT: usize = timers::ADOPT;
const SETTLE_MS: u32 = 100;

thread_local! {
    static HOOKS: Cell<[isize; 2]> = const { Cell::new([0; 2]) };
    static SHELL: Cell<u32> = const { Cell::new(0) };
    static KEPT: Cell<Kept> = const { Cell::new(Kept::by(0)) };
    static STUCK: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn owner(raised: bool) -> Option<HWND> {
    if super::window::top() || raised {
        return None;
    }
    let p = desk_host();
    if p.is_none() {
        crate::tray::timers::set(ADOPT, Some(500));
    }
    p
}

pub fn adopt() {
    let Some(p) = desk_host() else { return };
    crate::tray::timers::set(ADOPT, None);
    if super::window::top() || crate::visibility::peeking() {
        return;
    }
    let stray = items::windows().into_iter().filter(|h| unsafe { GetWindow(*h, GW_OWNER) }.ok() != Some(p) && !media::afloat(*h));
    stray.for_each(|h| raise(h, false));
}

fn known(h: HWND) -> bool {
    ours(h) || media::engine(h)
}

pub fn settle() {
    timers::set(timers::LEFT, Some(SETTLE_MS));
}

fn unremember() {
    let (Some(desk), Some(rest)) = (desk_host(), tray::hwnd()) else { return };
    let (last, held) = (last_active(desk), active());
    let next = if held.is_invalid() { rest } else { held };
    if known(last) && known(next) {
        KEPT.set(Kept::by(last.0 as isize));
        let both = [last, next];
        let then = &both[(last == next) as usize..];
        crate::perf::span("owner.forget", last.0 as isize, || forget_last(desk, then));
        STUCK.set(last_active(desk) == last);
    }
}

fn passed(to: HWND) {
    let front = match to {
        _ if is_desktop(to) => Front::Desktop,
        _ if known(to) && on_desktop(to) => Front::Ours(to.0 as isize),
        _ if visible(to) => Front::Program(to.0 as isize),
        _ => return,
    };
    let (kept, back) = KEPT.get().passed(front, |h| visible(HWND(h as _)));
    KEPT.set(kept);
    if let Some(h) = back {
        activate(HWND(h as _));
    }
}

fn told(to: HWND) {
    passed(to);
    if !mouse_held() {
        media::fronted(to);
    }
}

pub fn left() -> bool {
    timers::set(timers::LEFT, None);
    tie();
    let to = front();
    let away = !ours(to);
    if away {
        items::windows().into_iter().for_each(|f| super::select::away(f, to));
    }
    if mouse_held() {
        settle()
    } else {
        unremember()
    }
    told(to);
    away
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, e: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
    if e == EVENT_SYSTEM_FOREGROUND && unsafe { IsWindow(Some(h)) }.as_bool() {
        let again = if known(h) {
            told(front());
            !STUCK.get()
        } else {
            !left()
        };
        if again {
            settle();
        }
    }
    if e == EVENT_SYSTEM_FOREGROUND {
        crate::shell::wallpaper::live::wake();
        crate::lasso::look();
    }
    if e == EVENT_SYSTEM_FOREGROUND || (obj == OBJID_WINDOW.0 && is_desktop(h)) {
        adopt();
    }
}

pub fn bind() {
    let Some(p) = crate::win::progman() else { return };
    let pid = process_of(p).0;
    if SHELL.replace(pid) == pid {
        return;
    }
    for h in HOOKS.get() {
        let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(h as _)) };
    }
    crate::perf::mark("owner.bind", 0, 0.);
    let hook = |from, to, pid| unsafe { SetWinEventHook(from, to, None, Some(event), pid, 0, WINEVENT_OUTOFCONTEXT).0 as isize };
    let hooks = [hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0), hook(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, pid)];
    if hooks.contains(&0) {
        SHELL.set(0);
        crate::report::log("cannot watch Explorer's desktop windows, retried at the next change");
    }
    HOOKS.set(hooks);
}
