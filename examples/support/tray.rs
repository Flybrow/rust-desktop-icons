use super::{poll, windows_all};
use std::{thread, time::Duration};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect},
        WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW, RegisterWindowMessageW, SendNotifyMessageW, WM_APP},
    },
};

pub const WM_TRAY: u32 = WM_APP + 1;

pub fn trays(pid: u32) -> Vec<HWND> {
    ["RustDesktopIcons.Tray.dev", "RustDesktopIcons.Tray"].iter().flat_map(|c| windows_all(pid, c)).collect()
}

pub fn tray_icon(pid: u32) -> bool {
    let id = |h| NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: h, uID: 1, ..Default::default() };
    trays(pid).into_iter().any(|h| unsafe { Shell_NotifyIconGetRect(&id(h)) }.is_ok())
}

pub fn tray(pid: u32, event: u32) {
    for h in trays(pid) {
        let _ = unsafe { PostMessageW(Some(h), WM_TRAY, WPARAM(0), LPARAM(event as isize)) };
    }
    thread::sleep(Duration::from_millis(400));
}

fn created() -> u32 {
    unsafe { RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) }
}

pub fn taskbar_while_opening() -> bool {
    let first = || {
        let h = windows_all(0, "RustDesktopIcons.Tray.dev").pop()?;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        (!windows_all(pid, "RustDesktopIcons.Fence").is_empty()).then_some(h)
    };
    poll(20, first).is_some_and(|h| unsafe { SendNotifyMessageW(h, created(), WPARAM(0), LPARAM(0)) }.is_ok())
}

pub fn explorer_restarted(pid: u32) {
    let msg = created();
    for h in trays(pid) {
        let _ = unsafe { PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0)) };
    }
    thread::sleep(Duration::from_millis(1500));
}
