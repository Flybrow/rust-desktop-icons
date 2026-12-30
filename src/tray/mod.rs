pub mod ask;
mod layouts;
mod menu;
pub mod shown;
pub mod timers;
pub mod updates;

use crate::{
    app::{reopen, save_now, screens, with},
    keep, report, rules, settings, visibility,
    win::*,
};
use windows::{
    Win32::{
        Foundation::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

const WM_TRAY: u32 = WM_APP + 1;
const CLASS: PCWSTR = if cfg!(debug_assertions) { w!("RustDesktopIcons.Tray.dev") } else { w!("RustDesktopIcons.Tray") };

pub fn hwnd() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None) }.ok()
}

pub fn create() -> Option<HWND> {
    register(CLASS, Some(proc));
    let h =
        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, PCWSTR::null(), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst()), None).ok()? };
    allow(h, &[ask::WM_ASK, WM_TRAY, WM_COPYDATA, crate::keep::reply(), rules::WM_DESK]);
    Some(h)
}

thread_local! {
    static MISSED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub fn show_icon() {
    let Some(h) = hwnd() else { return };
    let hidden = with(|a| a.cfg.hide_tray) == Some(true);
    if hidden {
        icon(h, NIM_DELETE);
    }
    let done = hidden || icon(h, NIM_ADD) || icon(h, NIM_MODIFY);
    let missed = if done { 0 } else { MISSED.get() + 1 };
    MISSED.set(missed);
    if noted(missed) {
        report::log(&format!("tray icon not added yet ({missed} tries), retrying"));
    }
    timers::set(timers::ICON, (!done).then_some(2000));
}

fn noted(missed: u32) -> bool {
    missed.is_power_of_two()
}

pub fn icon(h: HWND, op: NOTIFY_ICON_MESSAGE) -> bool {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON);
        let icon = LoadImageW(Some(inst()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR | LR_SHARED)
            .map(|i| HICON(i.0))
            .unwrap_or_default();
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: icon,
            ..Default::default()
        };
        for (d, s) in nid.szTip.iter_mut().zip("Rust Desktop Icons".encode_utf16()) {
            *d = s;
        }
        Shell_NotifyIconW(op, &nid).as_bool()
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TRAY if lp.0 as u32 == WM_RBUTTONUP => {
            crate::fence::settle_edits();
            crate::undo::step(|| menu::show(h))
        }
        WM_TRAY if lp.0 as u32 == WM_LBUTTONDBLCLK => settings::open(),
        ask::WM_ASK => ask::heard(h, wp.0),
        WM_COPYDATA => return LRESULT(shown::heard(lp) as isize),
        WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE => crate::fence::screen_turned(lp),
        WM_TIMER if wp.0 == timers::SHOWN => crate::undo::step(shown::open),
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION if wp.0 != 0 => {
            report::quiet();
            crate::shell::clip::keep();
            crate::fence::commit_edits();
            crate::keep::drain();
            visibility::shutdown();
            crate::keep::shutdown();
            save_now();
            quit("closed by Windows (session end or installer)")
        }
        WM_CLOSE => quit("closed on request"),
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_CLOSE as usize => {}
        rules::WM_DESK => rules::changed(lp.0),
        WM_TIMER if wp.0 == rules::TIMER => rules::run(true, false),
        WM_TIMER if wp.0 == rules::age::TIMER => rules::age::run(),
        keep::WM_KEEP => keep::finish(lp),
        WM_ACTIVATEAPP if wp.0 == 0 && !crate::win::loose() => crate::fence::settle(),
        WM_TIMER if wp.0 == timers::LEFT => _ = crate::fence::programs_front(),
        WM_TIMER if wp.0 == timers::LASSO => crate::lasso::tick(),
        WM_TIMER if wp.0 == timers::CLEAR => crate::lasso::clear(),
        WM_DISPLAYCHANGE => screens::changed(),
        WM_DEVICECHANGE if matches!(wp.0 as u32, DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE) => crate::fence::drives_changed(),
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETDESKWALLPAPER.0 => crate::fence::wallpaper_changed(),
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => screens::work_area_changed(),
        WM_SETTINGCHANGE if crate::app::theme::changed(lp) => crate::app::theme::apply(true),
        WM_TIMER if wp.0 == screens::TIMER => screens::settled(),
        WM_TIMER if wp.0 == keep::TICK => keep::tick(),
        WM_TIMER if wp.0 == keep::SOON => keep::apply(),
        updates::WM_UPDATE => updates::received(lp),
        crate::fence::WM_READY => crate::fence::media_ready(lp),
        crate::player::WM_PLAYER => crate::fence::film_news(lp),
        WM_TIMER if wp.0 == timers::FILMS => crate::fence::watch_films(),
        report::WM_REPORT => report::received(lp),
        _ if m == keep::reply() => keep::apply(),
        _ if visibility::message(m, wp, lp) => {}
        WM_TIMER if wp.0 == timers::ICON => show_icon(),
        WM_TIMER if wp.0 == timers::TRIM => timers::trim(),
        WM_TIMER if wp.0 == timers::UPDATE => updates::tick(h),
        _ if crate::shell::wallpaper::message(m, wp, lp) => {}
        WM_TIMER if wp.0 == crate::fence::ADOPT => crate::fence::adopt(),
        _ if with(|a| a.taskbar) == Some(m) => timers::set(timers::TASKBAR, Some(0)),
        WM_TIMER if wp.0 == timers::TASKBAR => {
            timers::set(timers::TASKBAR, None);
            show_icon();
            crate::shell::wallpaper::forget();
            reopen();
            keep::apply();
            rules::bind(h);
        }
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

fn quit(reason: &str) {
    report::log(reason);
    crate::perf::flush();
    unsafe { PostQuitMessage(0) }
}

#[cfg(test)]
#[test]
fn a_missing_tray_logs_less_and_less_often() {
    assert_eq!((1..=1800).filter(|n| noted(*n)).count(), 11, "an hour of retries every 2 s writes 11 lines, not 1800");
    assert!(!noted(0));
}
