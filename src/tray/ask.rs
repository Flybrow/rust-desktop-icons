use crate::{
    app::{choose, make},
    domain::start::Ask,
    shell,
    win::cursor_pos,
};
use windows::Win32::{
    Foundation::*,
    UI::WindowsAndMessaging::{AllowSetForegroundWindow, PostMessageW, WM_APP},
};

pub(super) const WM_ASK: u32 = WM_APP + 3;

pub fn typed() -> Ask {
    let words: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    Ask::read(words.iter().map(String::as_str), shell::ASKS)
}

pub(super) fn give_front(h: HWND) {
    let _ = unsafe { AllowSetForegroundWindow(crate::win::process_of(h).0) };
}

pub fn request(ask: Ask) {
    if let Some(h) = super::hwnd() {
        give_front(h);
        let _ = unsafe { PostMessageW(Some(h), WM_ASK, WPARAM(ask.code()), LPARAM(0)) };
    }
}

pub fn launch(h: HWND, ask: Ask) {
    match ask {
        Ask::Nothing => {}
        Ask::Settings => crate::settings::open(),
        Ask::Choose => choose(h),
        Ask::Make(s) => make(h, s, cursor_pos()),
    }
}

pub(super) fn heard(h: HWND, code: usize) {
    crate::undo::step(|| launch(h, Ask::from_code(code)));
}
