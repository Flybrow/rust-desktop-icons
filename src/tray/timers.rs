use super::hwnd;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

pub const RULES: usize = 7;
pub const KEEP_TICK: usize = 8;
pub const KEEP_SOON: usize = 9;
pub const SCREENS: usize = 10;
pub const DBLCLICK: usize = 11;
pub const PEEK: usize = 12;
pub const AGE: usize = 13;
pub const DESKS: usize = 14;
pub const ICON: usize = 15;
pub const ADOPT: usize = 16;
pub const WALLS: usize = 17;
pub const TRIM: usize = 18;
pub const UPDATE: usize = 19;
pub const LEFT: usize = 20;
pub const FILMS: usize = 21;
pub const SHOWN: usize = 22;
pub const PAPER: usize = 23;
pub const LASSO: usize = 24;
pub const CLEAR: usize = 25;
pub const TASKBAR: usize = 26;
pub const LIVE: usize = 27;
const REST_MS: u32 = 10_000;

pub fn trim_soon() {
    set(TRIM, Some(REST_MS));
}

pub fn trim() {
    set(TRIM, None);
    crate::fence::prune_media();
    crate::win::trim();
}

pub fn set(id: usize, ms: Option<u32>) {
    let Some(t) = hwnd() else { return };
    match ms {
        Some(ms) => unsafe {
            SetTimer(Some(t), id, ms, None);
        },
        None => {
            let _ = unsafe { KillTimer(Some(t), id) };
        }
    }
}
