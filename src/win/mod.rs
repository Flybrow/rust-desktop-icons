use std::{
    ffi::OsStr,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::Path,
    process::Command,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{HBITMAP, HBRUSH, HFONT},
        System::{
            LibraryLoader::GetModuleHandleW,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        },
        UI::{
            Controls::{Dialogs::*, EM_GETMODIFY, EM_LIMITTEXT, EM_SETSEL},
            Input::KeyboardAndMouse::{
                DragDetect, GetAsyncKeyState, GetKeyState, SetFocus, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TRACKMOUSEEVENT_FLAGS,
                TrackMouseEvent, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON, VK_RWIN, VK_SHIFT,
            },
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

pub mod bitmap;
mod dialogs;
mod inject;
mod input;
mod memory;
mod menus;
mod process;
mod refresh;
mod screen;
mod token;
mod zorder;

pub use dialogs::*;
pub use inject::{OURS, main_down, main_up, menu_click};
pub use input::{Click, drop_pos, message_pos, typed, wheel, wheel_px, windows_11};
pub use memory::trim;
pub use menus::*;
pub use process::{explorer_runs, process_of};
pub use refresh::Refresh;
pub use screen::*;
pub use token::{elevated, elevated_pid, user_sid};
pub use zorder::{
    activate, active, follow_desktop, forget_last, free_mouse, front, keep_bottom, last_active, loose, maximized, mouse_held, on_desktop,
    ours, tie, untie, visible,
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

pub fn pump(msg: &mut MSG, alive: impl Fn() -> bool) -> bool {
    if !alive() {
        return false;
    }
    let more = unsafe { GetMessageW(msg, None, 0, 0) }.as_bool();
    if !more {
        unsafe { PostQuitMessage(msg.wParam.0 as i32) };
    }
    more
}

pub fn silent(program: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    c
}

pub fn quitting() -> bool {
    unsafe { PeekMessageW(&mut MSG::default(), None, WM_QUIT, WM_QUIT, PM_NOREMOVE) }.as_bool()
}

pub fn inst() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default() }
}

pub fn window_rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok() };
    r
}

pub fn client_rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r).ok() };
    r
}

pub fn until_nul(buf: &[u16]) -> &[u16] {
    &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]
}

pub const WM_MOUSELEAVE: u32 = 0x02A3;

pub fn xy(lp: LPARAM) -> (i32, i32) {
    (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32)
}

fn track(h: HWND, flags: TRACKMOUSEEVENT_FLAGS) {
    if pretended().is_some() {
        return;
    }
    let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: flags, hwndTrack: h, dwHoverTime: 0 };
    let _ = unsafe { TrackMouseEvent(&mut tme) };
}

pub fn track_leave(h: HWND) {
    track(h, TME_LEAVE);
}

pub fn track_nc_leave(h: HWND) {
    track(h, TME_LEAVE | TME_NONCLIENT);
}

fn pretended() -> Option<(i32, i32)> {
    static MOUSE: std::sync::LazyLock<Option<(i32, i32)>> = std::sync::LazyLock::new(|| {
        let p = std::env::var("RDI_MOUSE").ok()?;
        let (x, y) = p.split_once(',')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    });
    cfg!(debug_assertions).then(|| *MOUSE).flatten()
}

pub fn cursor_pos() -> (i32, i32) {
    if let Some(p) = pretended() {
        return p;
    }
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

pub fn key_down(k: VIRTUAL_KEY) -> bool {
    (unsafe { GetKeyState(k.0 as i32) }) < 0
}

pub fn held(k: VIRTUAL_KEY) -> bool {
    (unsafe { GetAsyncKeyState(k.0 as i32) }) < 0
}

pub fn buttons_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON].into_iter().any(held)
}

pub fn keys_held() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(held)
}

pub fn main_held() -> bool {
    held(if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } == 0 { VK_LBUTTON } else { VK_RBUTTON })
}

pub fn dragged(h: HWND, (x, y): (i32, i32)) -> bool {
    let still = || {
        let (at, reach) = (cursor_pos(), |m| unsafe { GetSystemMetrics(m) });
        (at.0 - x).abs() <= reach(SM_CXDRAG) && (at.1 - y).abs() <= reach(SM_CYDRAG)
    };
    while buttons_down() || !still() {
        if !unsafe { DragDetect(h, POINT { x, y }) }.as_bool() {
            return false;
        }
        if !still() {
            return true;
        }
    }
    false
}

fn qpc_ms(ticks: i64) -> f64 {
    let mut freq = 0i64;
    let _ = unsafe { QueryPerformanceFrequency(&mut freq) };
    ticks as f64 * 1000. / freq.max(1) as f64
}

pub fn animations() -> bool {
    let mut on = BOOL(1);
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    ok.is_err() || on.as_bool()
}

pub fn now_ms() -> f64 {
    let mut t = 0i64;
    let _ = unsafe { QueryPerformanceCounter(&mut t) };
    qpc_ms(t)
}

pub fn allow(h: HWND, messages: &[u32]) {
    if !elevated() {
        return;
    }
    for &m in messages {
        let _ = unsafe { ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None) };
    }
}

pub fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

pub fn is_desktop(h: HWND) -> bool {
    matches!(class_of(h).as_str(), "Progman" | "WorkerW")
}

pub fn root_at((x, y): (i32, i32)) -> HWND {
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
}

pub fn desktop_at(p: (i32, i32)) -> bool {
    is_desktop(root_at(p))
}

pub fn bare_at((x, y): (i32, i32)) -> bool {
    let h = unsafe { WindowFromPoint(POINT { x, y }) };
    h.is_invalid() || h == unsafe { GetDesktopWindow() }
}

pub fn stamp(seconds: bool) -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let day = format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute);
    if seconds { format!("{day}:{:02}", t.wSecond) } else { day }
}

pub fn register(class: PCWSTR, proc: WNDPROC) {
    register_with(class, proc, HBRUSH::default());
}

pub fn register_with(class: PCWSTR, proc: WNDPROC, brush: HBRUSH) {
    let wc = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: proc,
        hInstance: inst(),
        lpszClassName: class,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: brush,
        ..Default::default()
    };
    unsafe { RegisterClassW(&wc) };
}

pub fn progman() -> Option<HWND> {
    unsafe { FindWindowW(w!("Progman"), None) }.ok()
}

pub fn desk_view() -> Option<(HWND, HWND)> {
    let view = |h: HWND| unsafe { FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) }.ok().map(|v| (h, v));
    let progman = progman()?;
    let mut worker = None;
    view(progman).or_else(|| {
        loop {
            let h = unsafe { FindWindowExW(None, worker, w!("WorkerW"), None) }.ok()?;
            if let Some(found) = view(h) {
                return Some(found);
            }
            worker = Some(h);
        }
    })
}

pub fn desk_host() -> Option<HWND> {
    match desk_view() {
        Some((h, _)) if visible(h) => Some(h),
        _ => progman(),
    }
}
