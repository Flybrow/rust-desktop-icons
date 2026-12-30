use super::{hwnd, timers};
use std::{
    cell::RefCell,
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::DataExchange::COPYDATASTRUCT,
    UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA},
};

const MARK: usize = 0x5244_4953;
const GATHER_MS: u32 = 300;
const WAIT_MS: u32 = 5_000;
const LONGEST: usize = 33_000;

thread_local! {
    static ASKED: RefCell<Vec<OsString>> = const { RefCell::new(vec![]) };
}

pub fn asked() -> Vec<OsString> {
    std::env::args_os().skip_while(|a| a != crate::shell::SHOW_ARG).skip(1).collect()
}

pub fn hand_over(list: &[OsString]) {
    let Some(h) = hwnd() else { return };
    super::ask::give_front(h);
    for one in list {
        let text: Vec<u16> = OsStr::new(one).encode_wide().collect();
        let data = COPYDATASTRUCT { dwData: MARK, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as _ };
        unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&raw const data as isize), SMTO_ABORTIFHUNG, WAIT_MS, None) };
    }
}

pub fn heard(lp: LPARAM) -> bool {
    let Some(data) = (unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }) else { return false };
    let len = data.cbData as usize / 2;
    if data.dwData != MARK || data.lpData.is_null() || len == 0 || len > LONGEST {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData as *const u8, len * 2) };
    let text: Vec<u16> = crate::domain::text::utf16(bytes).collect();
    ask(vec![OsString::from_wide(&text)]);
    true
}

pub fn ask(list: Vec<OsString>) {
    if !list.is_empty() {
        ASKED.with_borrow_mut(|a| a.extend(list));
        timers::set(timers::SHOWN, Some(GATHER_MS));
    }
}

pub fn open() {
    timers::set(timers::SHOWN, None);
    crate::fence::show_media(ASKED.take());
}
