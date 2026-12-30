mod dblclick;
pub mod desks;
pub mod hotkeys;
pub mod mouse;
mod overlay;
pub mod privacy;

use crate::{
    app::with,
    fence, keep, search,
    shell::hide::listview,
    store, tray,
    win::{activate, front, ours, typed, visible},
};
use std::{
    cell::Cell,
    sync::atomic::{AtomicBool, Ordering::SeqCst},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
};

pub use dblclick::sync as sync_dblclick;
pub use overlay::register_class;

const PEEK_TIMER: usize = tray::timers::PEEK;

static HIDDEN: AtomicBool = AtomicBool::new(false);
static DESK: AtomicBool = AtomicBool::new(false);

thread_local! {
    static PEEKING: Cell<bool> = const { Cell::new(false) };
    static BACK: Cell<isize> = const { Cell::new(0) };
}

pub fn peeking() -> bool {
    PEEKING.get()
}

fn show_all(show: bool) {
    let cmd = if show { SW_SHOWNOACTIVATE } else { SW_HIDE };
    for h in fence::hwnds().into_iter().filter(|h| if show { desks::shown(*h) } else { !fence::afloat(*h) }) {
        let _ = unsafe { ShowWindow(h, cmd) };
    }
    if show {
        return show_list();
    }
    if let Some(lv) = listview().filter(|lv| with(|a| a.cfg.hide_desktop).unwrap_or(true) && keep::live() && visible(*lv)) {
        if let Err(e) = std::fs::write(marker(), b"") {
            return crate::report::log(&format!("desktop icons left visible: cannot write the marker ({e})"));
        }
        DESK.store(true, SeqCst);
        let _ = unsafe { ShowWindowAsync(lv, SW_HIDE) };
    }
}

fn marker() -> std::path::PathBuf {
    store::root().join("icons.hidden")
}

fn show_list() {
    if !DESK.swap(false, SeqCst) {
        return;
    }
    if let Some(lv) = listview().filter(|_| keep::live()) {
        let _ = unsafe { ShowWindowAsync(lv, SW_SHOWNA) };
    }
    let _ = std::fs::remove_file(marker());
}

pub fn reveal() {
    if HIDDEN.swap(false, SeqCst) {
        show_all(true);
    }
}

fn hide() {
    leave_peek();
    crate::fence::commit_edits();
    HIDDEN.store(true, SeqCst);
    show_all(false);
}

fn timer(on: bool) {
    tray::timers::set(PEEK_TIMER, on.then_some(250));
}

pub fn toggle_peek() {
    reveal();
    if peeking() {
        return leave_peek();
    }
    PEEKING.set(true);
    BACK.set(Some(front()).filter(|h| !fence::holds(*h)).unwrap_or_default().0 as isize);
    overlay::show();
    let fences: Vec<HWND> = fence::hwnds().into_iter().filter(|h| desks::shown(*h)).collect();
    fences.iter().for_each(|h| fence::raise(*h, true));
    if let Some(h) = fences.first() {
        activate(*h);
    }
    timer(true);
    masked_again();
}

fn masked_again() {
    if with(|a| a.cfg.privacy.on) == Some(true) {
        fence::redraw_all();
    }
}

fn leave_peek() {
    let back = HWND(BACK.take() as _);
    end_peek();
    if !back.is_invalid() && fence::holds(front()) {
        activate(back);
    }
}

pub fn end_peek() {
    if !PEEKING.replace(false) {
        return;
    }
    BACK.set(0);
    timer(false);
    overlay::hide();
    search::close();
    fence::hwnds().into_iter().for_each(|h| fence::raise(h, false));
    masked_again();
}

pub fn key(msg: &MSG) -> bool {
    if !peeking() || !fence::hwnds().contains(&msg.hwnd) || fence::writing(msg.hwnd) {
        return false;
    }
    match msg.message {
        WM_KEYDOWN if msg.wParam.0 as u16 == VK_ESCAPE.0 => leave_peek(),
        WM_CHAR => match typed(msg.wParam) {
            None => return false,
            c => search::open(c),
        },
        _ => return false,
    }
    true
}

pub fn message(m: u32, wp: WPARAM, lp: LPARAM) -> bool {
    match m {
        WM_HOTKEY => hotkeys::fired(wp.0 as i32),
        WM_TIMER if wp.0 == PEEK_TIMER => {
            let fg = front();
            if !fg.is_invalid() && !ours(fg) && !fence::film_window(fg) {
                end_peek();
            }
        }
        dblclick::WM_DESKDBL if wp.0 == 1 => mouse::failed(lp),
        dblclick::WM_DESKDBL => dblclick::received(lp),
        WM_POWERBROADCAST if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC => mouse::restart(),
        WM_TIMER if wp.0 == dblclick::TIMER => dblclick::check(),
        WM_TIMER if wp.0 == desks::TIMER => desks::poll(),
        desks::WM_DESKS => desks::woke(wp),
        _ => return false,
    }
    true
}

pub fn toggle_hidden() {
    if hidden() { reveal() } else { hide() }
}

pub fn hidden() -> bool {
    HIDDEN.load(SeqCst)
}

pub fn rehide() {
    if hidden() {
        show_all(false);
    }
}

pub fn rescue() {
    show_list();
}

pub fn recover() {
    if !hidden() && marker().exists() {
        DESK.store(true, SeqCst);
        show_list();
    }
}

pub fn shutdown() {
    end_peek();
    reveal();
    mouse::stop();
}
