use super::{scale, uncover, window, work};
use windows::Win32::{
    Foundation::RECT,
    UI::{
        Shell::{ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage},
        WindowsAndMessaging::WS_EX_TOOLWINDOW,
    },
};

pub struct Reserved(APPBARDATA);

pub fn reserve(height: i32) -> Reserved {
    let w = work();
    let rc = RECT { left: w.left, top: w.top, right: w.right, bottom: w.top + scale(height) };
    let hwnd = window(rc, WS_EX_TOOLWINDOW, vec![]);
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, uEdge: ABE_TOP, rc, ..Default::default() };
    [ABM_NEW, ABM_QUERYPOS, ABM_SETPOS].iter().for_each(|m| _ = unsafe { SHAppBarMessage(*m, &mut d) });
    Reserved(d)
}

impl Drop for Reserved {
    fn drop(&mut self) {
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut self.0) };
        uncover(self.0.hWnd);
    }
}
