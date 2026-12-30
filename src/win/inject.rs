use super::cursor_pos;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub const OURS: usize = 0x5244_4931;

fn event(flags: MOUSE_EVENT_FLAGS, at: Option<(i32, i32)>) -> INPUT {
    let mut mi = MOUSEINPUT { dwFlags: flags, dwExtraInfo: OURS, ..Default::default() };
    if let Some((x, y)) = at {
        let m = |i| unsafe { GetSystemMetrics(i) };
        let part = |v: i32, from, len| {
            let last = (m(len) as i64 - 1).max(1);
            (((v - m(from)) as i64 * 65535 + last / 2) / last) as i32
        };
        mi.dwFlags |= MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        (mi.dx, mi.dy) = (part(x, SM_XVIRTUALSCREEN, SM_CXVIRTUALSCREEN), part(y, SM_YVIRTUALSCREEN, SM_CYVIRTUALSCREEN));
    }
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

fn send(all: &[INPUT]) -> bool {
    unsafe { SendInput(all, size_of::<INPUT>() as i32) == all.len() as u32 }
}

fn button(main: bool, down: bool) -> MOUSE_EVENT_FLAGS {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    match (main != swapped, down) {
        (true, true) => MOUSEEVENTF_LEFTDOWN,
        (true, false) => MOUSEEVENTF_LEFTUP,
        (false, true) => MOUSEEVENTF_RIGHTDOWN,
        (false, false) => MOUSEEVENTF_RIGHTUP,
    }
}

pub fn menu_click() -> bool {
    send(&[event(button(false, true), None), event(button(false, false), None)])
}

pub fn main_down(at: (i32, i32)) -> bool {
    send(&[event(button(true, true), Some(at)), event(MOUSE_EVENT_FLAGS(0), Some(cursor_pos()))])
}

pub fn main_up() -> bool {
    send(&[event(button(true, false), None)])
}
