use super::{edit, reopen, with};
use crate::{
    domain::{
        Config,
        areas::Rest,
        screens::{Screen, same},
    },
    keep,
};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
    },
    core::BOOL,
};

pub const TIMER: usize = crate::tray::timers::SCREENS;
const SETTLE_MS: u32 = 1500;

thread_local! {
    static REST: RefCell<Rest> = RefCell::default();
}

fn rect(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let out = unsafe { &mut *(lp.0 as *mut Vec<Screen>) };
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(m, &mut mi) }.as_bool() {
        out.push(Screen { full: rect(mi.rcMonitor), work: rect(mi.rcWork), dpi: crate::win::dpi_of(m) });
    }
    true.into()
}

fn current() -> Vec<Screen> {
    let mut out: Vec<Screen> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut out as *mut _ as isize)) };
    out.sort_by_key(|s| (s.full[0], s.full[1]));
    out
}

pub fn rects() -> Vec<(i32, i32, i32, i32)> {
    current().into_iter().map(|s| s.full.into()).collect()
}

pub fn adapt() -> bool {
    let now = current();
    let scaled = with(|a| a.cfg.screens != now).unwrap_or(false) && edit(|a| a.cfg.landed(|c| c.adapt(&now))).flatten() == Some(true);
    let reached = with(|a| a.cfg.stranded(&now)) == Some(true) && edit(|a| a.cfg.reach(&now)).is_some();
    scaled || reached
}

pub fn changed() {
    crate::tray::timers::set(TIMER, Some(SETTLE_MS));
}

pub fn work_area_changed() {
    let now = current();
    if with(|a| a.cfg.screens != now) == Some(true) {
        changed();
    }
}

fn shifted() -> Option<bool> {
    let now = current();
    let (known, changed) = with(|a| (same(&a.cfg.screens, &now), a.cfg.screens != now))?;
    known.then(|| changed && edit(|a| REST.with_borrow_mut(|r| a.cfg.landed(|c| c.shift(&now, r)))) == Some(true))
}

pub fn catch_up(before: &mut Config) {
    let Some(mut now) = with(|a| a.cfg.clone()) else { return };
    now.land_all();
    REST.with_borrow(|r| before.landed(|c| c.catch_up(&now, r)));
}

pub fn settled() {
    if crate::win::buttons_down() {
        return changed();
    }
    crate::tray::timers::set(TIMER, None);
    crate::shell::wallpaper::forget();
    if shifted().unwrap_or_else(adapt) {
        reopen();
        crate::fence::refill_screens();
        keep::soon();
    } else {
        crate::fence::apply_all();
        crate::fence::wallpaper_changed();
    }
}
