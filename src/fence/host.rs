use super::native;
use crate::win::{inst, register};
use std::cell::Cell;
use windows::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::*,
};

const CLASS: PCWSTR = w!("RustDesktopIcons.MenuHost");

thread_local! {
    static HOST: Cell<isize> = const { Cell::new(0) };
    static FENCE: Cell<isize> = const { Cell::new(0) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MENURBUTTONUP => {
            native::pin(HWND(FENCE.get() as _), h, HMENU(lp.0 as _), wp.0 as u32);
            LRESULT(0)
        }
        super::openwith::WM_APPS => {
            super::openwith::ready(h, lp);
            LRESULT(0)
        }
        WM_ACTIVATE if wp.0 & 0xFFFF == WA_INACTIVE as usize => {
            super::select::away(HWND(FENCE.get() as _), HWND(lp.0 as _));
            LRESULT(0)
        }
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => {
            native::forward(HWND(FENCE.get() as _), m, wp, lp).unwrap_or_else(|| unsafe { DefWindowProcW(h, m, wp, lp) })
        }
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

pub(super) fn is(h: HWND) -> bool {
    HOST.get() != 0 && HOST.get() == h.0 as isize
}

pub fn register_class() {
    register(CLASS, Some(proc));
}

pub(super) fn for_menu(fence: HWND) -> HWND {
    let last = FENCE.replace(fence.0 as isize);
    if last != 0 && last != fence.0 as isize {
        super::select::away(HWND(last as _), fence);
    }
    let live = Some(HWND(HOST.get() as _)).filter(|h| !h.is_invalid() && unsafe { IsWindow(Some(*h)) }.as_bool());
    live.or_else(|| {
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let h = unsafe { CreateWindowExW(ex, CLASS, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst()), None) }.ok()?;
        HOST.set(h.0 as isize);
        Some(h)
    })
    .unwrap_or(fence)
}
