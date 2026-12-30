use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND},
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    },
    core::PWSTR,
};

pub fn process_of(h: HWND) -> (u32, u32) {
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    (pid, thread)
}

pub(super) fn opened<R>(pid: u32, read: impl FnOnce(HANDLE) -> Option<R>) -> Option<R> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let out = read(process);
    let _ = unsafe { CloseHandle(process) };
    out
}

fn program(h: HWND) -> Option<PathBuf> {
    opened(process_of(h).0, |p| {
        let (mut buf, mut n) = ([0u16; 1024], 1024);
        unsafe { QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n) }.ok()?;
        Some(String::from_utf16_lossy(&buf[..n as usize]).into())
    })
}

pub fn explorer_runs() -> bool {
    super::progman().and_then(program).is_some_and(|p| crate::store::name(&p).eq_ignore_ascii_case("explorer.exe"))
}
