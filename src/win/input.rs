use std::{cell::Cell, sync::LazyLock};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::SystemInformation::{GetVersionExW, OSVERSIONINFOW},
    UI::{
        Input::KeyboardAndMouse::GetDoubleClickTime,
        WindowsAndMessaging::{GetMessagePos, GetMessageTime, GetSystemMetrics, MSG, SM_CXDOUBLECLK, SM_CYDOUBLECLK},
    },
};

pub fn message_pos() -> (i32, i32) {
    super::xy(LPARAM(unsafe { GetMessagePos() } as isize))
}

pub fn windows_11() -> bool {
    static YES: LazyLock<bool> = LazyLock::new(|| {
        let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        unsafe { GetVersionExW(&mut v) }.is_ok() && v.dwBuildNumber >= 22000
    });
    *YES
}

pub fn drop_pos() -> (i32, i32) {
    if windows_11() { message_pos() } else { super::cursor_pos() }
}

pub struct Click(u32, (i32, i32));

impl Click {
    pub fn last() -> Click {
        Click(unsafe { GetMessageTime() } as u32, message_pos())
    }

    pub fn again(&self, m: &MSG) -> bool {
        let near = |a: i32, b: i32, span| (a - b).abs() <= unsafe { GetSystemMetrics(span) };
        m.time.wrapping_sub(self.0) < unsafe { GetDoubleClickTime() }
            && near(m.pt.x, self.1.0, SM_CXDOUBLECLK)
            && near(m.pt.y, self.1.1, SM_CYDOUBLECLK)
    }
}

pub fn wheel(wp: WPARAM) -> i32 {
    (wp.0 >> 16) as i16 as i32
}

thread_local! {
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static REST: Cell<i32> = const { Cell::new(0) };
}

pub fn typed(wp: WPARAM) -> Option<char> {
    let (unit, high) = (wp.0 as u16, HIGH.take());
    match unit {
        0xD800..0xDC00 => HIGH.set(unit),
        0xDC00..0xE000 => return char::decode_utf16([high, unit]).next()?.ok().filter(|c| *c != '\0'),
        _ => {}
    }
    (wp.0 >= 0x20 && wp.0 != 0x7F).then(|| char::from_u32(wp.0 as u32)).flatten()
}

pub fn wheel_px(wp: WPARAM, notch: i32) -> i32 {
    let mut rest = REST.get();
    let px = crate::domain::pick::notches(&mut rest, wheel(wp) * notch, 120);
    REST.set(rest);
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_sent_in_two_halves_is_typed_whole() {
        let mut out = String::new();
        let mut buf = [0u16; 2];
        for u in 'a'.encode_utf16(&mut buf).iter().copied().chain("😀é𠮷".encode_utf16()) {
            out.extend(typed(WPARAM(u as usize)));
        }
        assert_eq!(out, "a😀é𠮷");
        assert_eq!((typed(WPARAM(0xDE00)), typed(WPARAM(0xD83D)), typed(WPARAM(0x62))), (None, None, Some('b')), "a lone half is dropped");
        assert_eq!((typed(WPARAM(8)), typed(WPARAM(0x7F)), typed(WPARAM(0x20))), (None, None, Some(' ')));
    }

    #[test]
    fn slow_touchpad_steps_add_up_to_the_same_distance() {
        let turn = |d: i16| WPARAM((d as u16 as usize) << 16);
        assert_eq!((0..120).map(|_| wheel_px(turn(1), 84)).sum::<i32>(), 84);
        assert_eq!((0..40).map(|_| wheel_px(turn(-3), 84)).sum::<i32>(), -84);
        assert_eq!((wheel_px(turn(120), 84), wheel_px(turn(-240), 84)), (84, -168));
    }
}
