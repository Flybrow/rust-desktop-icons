use super::{inst, is_desktop, register};
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::*,
        System::Threading::{AttachThreadInput, GetCurrentThreadId},
        UI::{
            Input::KeyboardAndMouse::{GetActiveWindow, GetCapture, GetFocus, ReleaseCapture, SetActiveWindow, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

const LAST: PCWSTR = w!("RustDesktopIcons.Last");

type Tie = (isize, isize, u32);

thread_local! {
    static LED: Cell<isize> = const { Cell::new(0) };
    static LOOSE: Cell<bool> = const { Cell::new(false) };
    static UNTIED: Cell<Option<Tie>> = const { Cell::new(None) };
}

fn thread(h: HWND) -> u32 {
    super::process_of(h).1
}

fn base(h: HWND) -> HWND {
    unsafe { GetAncestor(h, GA_ROOTOWNER) }
}

pub fn on_desktop(h: HWND) -> bool {
    is_desktop(base(h))
}

fn topmost(h: HWND) -> bool {
    (unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0) != 0
}

fn led(h: HWND, p: &WINDOWPOS) -> bool {
    let (after, desk) = (p.hwndInsertAfter, base(h));
    let special = [HWND_TOP, HWND_BOTTOM, HWND_TOPMOST, HWND_NOTOPMOST].contains(&after);
    let joined = after.0 as isize == LED.get() || (thread(after) == thread(desk) && !topmost(after));
    (p.flags & SWP_NOACTIVATE).0 != 0 && !special && is_desktop(desk) && joined
}

unsafe extern "system" fn sent(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let m = unsafe { &*(lp.0 as *const CWPSTRUCT) };
    if code >= 0 && m.message == WM_WINDOWPOSCHANGING {
        let p = unsafe { &*(m.lParam.0 as *const WINDOWPOS) };
        if (p.flags & SWP_NOZORDER).0 == 0 {
            LED.set(if led(m.hwnd, p) { m.hwnd.0 as isize } else { 0 });
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe extern "system" fn still(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_WINDOWPOSCHANGING {
        keep_bottom(h, lp);
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

pub fn follow_desktop() -> Result<()> {
    register(LAST, Some(still));
    unsafe { SetWindowsHookExW(WH_CALLWNDPROC, Some(sent), None, GetCurrentThreadId()) }.map(|_| ())
}

pub fn loose() -> bool {
    LOOSE.get()
}

pub fn last_active(desk: HWND) -> HWND {
    unsafe { GetLastActivePopup(desk) }
}

pub fn active() -> HWND {
    unsafe { GetActiveWindow() }
}

fn own(h: HWND, owner: isize) -> isize {
    unsafe { SetWindowLongPtrW(h, GWLP_HWNDPARENT, owner) }
}

fn share(h: HWND, to: u32, on: bool) {
    let _ = unsafe { AttachThreadInput(thread(h), to, on) };
}

fn cut(h: HWND) -> Tie {
    let to = thread(unsafe { GetWindow(h, GW_OWNER) }.unwrap_or_default());
    share(h, to, true);
    (h.0 as isize, own(h, 0), to)
}

fn mend((h, owner, to): Tie) {
    let h = HWND(h as _);
    own(h, owner);
    share(h, to, false);
}

pub fn untie(h: HWND) {
    if front() != h && on_desktop(h) {
        tie();
        UNTIED.set(Some(cut(h)));
    }
}

pub fn tie() {
    UNTIED.take().into_iter().for_each(mend);
}

pub fn forget_last(desk: HWND, then: &[HWND]) {
    LOOSE.set(true);
    unsafe {
        let focus = GetFocus();
        if let Ok(t) = CreateWindowExW(WS_EX_TOOLWINDOW, LAST, None, WS_POPUP, 0, 0, 0, 0, Some(desk), None, Some(inst()), None) {
            let ties: Vec<_> = then.iter().map(|h| cut(*h)).collect();
            let _ = SetActiveWindow(t);
            for h in then {
                let _ = SetActiveWindow(*h);
            }
            if !focus.is_invalid() {
                let _ = SetFocus(Some(focus));
            }
            ties.into_iter().for_each(mend);
            let _ = DestroyWindow(t);
        }
    }
    LOOSE.set(false);
}

pub fn front() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn maximized(h: HWND) -> bool {
    unsafe { IsZoomed(h) }.as_bool()
}

pub fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) }.as_bool()
}

pub fn activate(h: HWND) {
    untie(h);
    let _ = unsafe { SetForegroundWindow(h) };
    tie();
}

pub fn ours(h: HWND) -> bool {
    super::process_of(h).0 == std::process::id()
}

pub fn mouse_held() -> bool {
    !unsafe { GetCapture() }.is_invalid()
}

pub fn free_mouse() {
    let held = unsafe { GetCapture() };
    if !held.is_invalid() {
        unsafe {
            SendMessageW(held, WM_CANCELMODE, None, None);
            let _ = ReleaseCapture();
        }
    }
}

pub fn keep_bottom(h: HWND, lp: LPARAM) {
    let p = unsafe { &mut *(lp.0 as *mut WINDOWPOS) };
    let me = h.0 as isize;
    if LOOSE.get() || UNTIED.get().is_some_and(|t| t.0 == me) {
        p.flags |= SWP_NOZORDER;
    } else if (p.flags & SWP_NOZORDER).0 == 0 && LED.get() != me && !led(h, p) {
        p.hwndInsertAfter = HWND_BOTTOM;
    }
}
