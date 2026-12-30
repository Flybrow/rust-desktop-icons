use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState},
    UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetDpiForWindow, MDT_EFFECTIVE_DPI},
};

pub fn sides(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}

fn monitor(r: &RECT) -> MONITORINFO {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut mi) };
    mi
}

pub fn work_area(r: &RECT) -> RECT {
    monitor(r).rcWork
}

pub fn awake(on: bool) {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ON.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
        let all = ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED;
        unsafe { SetThreadExecutionState(if on { all } else { ES_CONTINUOUS }) };
    }
}

pub fn screen_area(r: &RECT) -> RECT {
    monitor(r).rcMonitor
}

pub fn work_area_at((x, y): (i32, i32)) -> RECT {
    work_area(&RECT { left: x, top: y, right: x + 1, bottom: y + 1 })
}

pub fn scale(h: HWND, v: i32) -> i32 {
    v * unsafe { GetDpiForWindow(h) }.max(96) as i32 / 96
}

pub fn unscale(h: HWND, v: i32) -> i32 {
    v * 96 / scale(h, 96)
}

pub fn sys_scale(v: i32) -> i32 {
    v * unsafe { GetDpiForSystem() }.max(96) as i32 / 96
}

pub fn scale_at((x, y): (i32, i32), v: i32) -> i32 {
    let m = unsafe { MonitorFromRect(&RECT { left: x, top: y, right: x + 1, bottom: y + 1 }, MONITOR_DEFAULTTONEAREST) };
    v * dpi_of(m).max(96) as i32 / 96
}

pub fn dpi_of(m: HMONITOR) -> u32 {
    let (mut dx, mut dy) = (0, 0);
    if unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) }.is_ok() { dx } else { unsafe { GetDpiForSystem() } }
}
