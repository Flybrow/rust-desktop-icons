use super::dblclick;
use crate::{
    i18n::T,
    lasso::swap,
    report, tray,
    win::{OURS, inst},
};
use std::{
    sync::atomic::{AtomicU32, Ordering},
    thread,
};
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST},
    UI::WindowsAndMessaging::*,
};

pub const DOUBLE: u32 = 1;
pub const BOX: u32 = 2;

static WANTED: AtomicU32 = AtomicU32::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
const STARTING: u32 = u32::MAX;

fn asked(what: u32) -> bool {
    WANTED.load(Ordering::Acquire) & what != 0
}

unsafe extern "system" fn proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let (m, e) = (wp.0 as u32, unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) });
        if e.dwExtraInfo != OURS {
            if m == WM_LBUTTONDOWN && asked(DOUBLE) {
                dblclick::pressed(e);
            }
            if asked(BOX) && swap::heard(m, e) {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

fn watch() {
    let mut msg = MSG::default();
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let hook = match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(proc), Some(inst()), 0) } {
        Ok(h) => h,
        Err(e) => {
            let _ = THREAD.compare_exchange(STARTING, 0, Ordering::AcqRel, Ordering::Acquire);
            let _ = tray::hwnd().map(|t| unsafe { PostMessageW(Some(t), dblclick::WM_DESKDBL, WPARAM(1), LPARAM(e.code().0 as isize)) });
            return;
        }
    };
    if THREAD.compare_exchange(STARTING, unsafe { GetCurrentThreadId() }, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            swap::play(&msg);
        }
    }
    let _ = unsafe { UnhookWindowsHookEx(hook) };
    swap::leave();
}

pub fn want(what: u32, on: bool) {
    let was = if on { WANTED.fetch_or(what, Ordering::AcqRel) } else { WANTED.fetch_and(!what, Ordering::AcqRel) };
    if (was & what != 0) != on {
        crate::perf::mark(if on { "mouse.on" } else { "mouse.off" }, what as isize, 0.);
    }
    sync();
}

fn sync() {
    if WANTED.load(Ordering::Acquire) == 0 {
        stop();
    } else if THREAD.compare_exchange(0, STARTING, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        thread::spawn(watch);
    }
}

pub fn failed(lp: LPARAM) {
    let e = windows::core::Error::from_hresult(windows::core::HRESULT(lp.0 as i32)).to_string();
    if asked(DOUBLE) {
        report::cannot_start(T::DblClickHide, &e);
    } else {
        report::log(&format!("cannot follow the mouse for the boxes drawn on the desktop: {e}"));
    }
}

pub fn restart() {
    stop();
    sync();
}

pub fn stop() {
    let t = THREAD.swap(0, Ordering::AcqRel);
    if t != 0 && t != STARTING {
        let _ = unsafe { PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}
