use super::is_desktop;
use windows::Win32::{
    Foundation::*,
    UI::{
        Input::KeyboardAndMouse::{GetCapture, ReleaseCapture},
        WindowsAndMessaging::*,
    },
};

fn thread(h: HWND) -> u32 {
    unsafe { GetWindowThreadProcessId(h, None) }
}

fn topmost(h: HWND) -> bool {
    (unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0) != 0
}

fn follows(h: HWND, p: &WINDOWPOS) -> bool {
    let after = p.hwndInsertAfter;
    let special = [HWND_TOP, HWND_BOTTOM, HWND_TOPMOST, HWND_NOTOPMOST].contains(&after);
    let Ok(owner) = (unsafe { GetWindow(h, GW_OWNER) }) else { return false };
    (p.flags & SWP_NOACTIVATE).0 != 0 && !special && is_desktop(owner) && thread(after) == thread(owner) && !topmost(after)
}

pub fn front() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) }.as_bool()
}

pub fn activate(h: HWND) {
    let _ = unsafe { SetForegroundWindow(h) };
}

pub fn ours(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == std::process::id()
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
    if (p.flags & SWP_NOZORDER).0 == 0 && !follows(h, p) {
        p.hwndInsertAfter = HWND_BOTTOM;
    }
}
