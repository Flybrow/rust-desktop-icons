use super::mouse;
use crate::{
    app::with,
    domain::search::{Click, double},
    shell::hide::Desk,
    tray,
    win::{bare_at, buttons_down, desktop_at, xy},
};
use std::cell::Cell;
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::{Input::KeyboardAndMouse::GetDoubleClickTime, WindowsAndMessaging::*},
};

pub const WM_DESKDBL: u32 = WM_APP + 22;
pub const TIMER: usize = tray::timers::DBLCLICK;

thread_local! {
    static LAST: Cell<Option<Click>> = const { Cell::new(None) };
    static PENDING: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

pub fn pressed(m: &MSLLHOOKSTRUCT) {
    let now = Click { time: m.time, at: (m.pt.x, m.pt.y) };
    let span = unsafe { (GetSystemMetrics(SM_CXDOUBLECLK), GetSystemMetrics(SM_CYDOUBLECLK)) };
    if !desktop_at(now.at) && !bare_at(now.at) {
        LAST.set(None);
    } else if double(LAST.get(), now, unsafe { GetDoubleClickTime() }, span) {
        LAST.set(None);
        let packed = (now.at.0 as u16 as isize) | ((now.at.1 as u16 as isize) << 16);
        let _ = tray::hwnd().map(|t| unsafe { PostMessageW(Some(t), WM_DESKDBL, WPARAM(0), LPARAM(packed)) });
    } else {
        LAST.set(Some(now));
    }
}

pub fn sync() {
    mouse::want(mouse::DOUBLE, with(|a| a.cfg.dblclick_hide) == Some(true));
}

pub fn received(lp: LPARAM) {
    PENDING.set(Some(xy(lp)));
    check();
}

pub fn check() {
    if buttons_down() {
        return tray::timers::set(TIMER, Some(50));
    }
    tray::timers::set(TIMER, None);
    let Some(p) = PENDING.take() else { return };
    if super::hidden() || bare_at(p) || !Desk::open().is_none_or(|d| d.item_at(p)) {
        super::toggle_hidden();
    }
}
