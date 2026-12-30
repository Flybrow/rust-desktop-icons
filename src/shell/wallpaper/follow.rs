use super::read::DESKTOP;
use crate::{
    shell::{
        reg::reg_bytes,
        regwatch::{Watcher, watch},
    },
    tray::timers,
};
use std::{
    cell::{Cell, RefCell},
    hash::{DefaultHasher, Hash, Hasher},
};
use windows::Win32::{Foundation::WPARAM, System::Registry::RRF_RT_ANY, UI::WindowsAndMessaging::WM_APP};

pub const WM_PAPER: u32 = WM_APP + 28;
const COLORS: &str = r"Control Panel\Colors";
const NAMES: [&str; 4] = ["WallPaper", "WallpaperStyle", "TileWallpaper", "TranscodedImageCache"];
const SCREENS: usize = 16;
const SETTLE_MS: u32 = 400;

thread_local! {
    static WATCH: RefCell<Option<Watcher>> = const { RefCell::new(None) };
    static SEEN: Cell<u64> = const { Cell::new(0) };
}

fn paper() -> u64 {
    let mut h = DefaultHasher::new();
    let each = (0..SCREENS).map(|i| format!("TranscodedImageCache_{i:03}"));
    NAMES.iter().map(|n| n.to_string()).chain(each).for_each(|n| reg_bytes(DESKTOP, &n, RRF_RT_ANY).hash(&mut h));
    reg_bytes(COLORS, "Background", RRF_RT_ANY).hash(&mut h);
    h.finish()
}

pub fn follow() {
    WATCH.with_borrow_mut(|w| {
        if w.is_none() {
            SEEN.set(paper());
            *w = watch(&[DESKTOP, COLORS].map(String::from), WM_PAPER);
        }
    });
}

pub fn noticed(wp: WPARAM) {
    if wp.0 != 0 {
        return WATCH.set(None);
    }
    let now = paper();
    if SEEN.replace(now) != now {
        timers::set(timers::PAPER, Some(SETTLE_MS));
    }
}
