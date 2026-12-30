use std::{cell::RefCell, path::PathBuf, sync::mpsc, thread};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

thread_local! {
    static FILES: RefCell<Vec<PathBuf>> = const { RefCell::new(vec![]) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE => return LRESULT(0),
        WM_LBUTTONDOWN => super::source::drag_files(h, &FILES.with_borrow(Clone::clone)),
        WM_APP => return unsafe { DestroyWindow(h) }.map_or(LRESULT(0), |_| LRESULT(1)),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

pub fn uncover(h: HWND) {
    let _ = unsafe { PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0)) };
}

pub fn lift(h: HWND) {
    let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

pub fn cover(r: RECT) -> HWND {
    window(r, WS_EX_TOPMOST, vec![])
}

pub fn sheet() -> HWND {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let (left, top) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
    let h = window(RECT { left, top, right: left + m(SM_CXVIRTUALSCREEN), bottom: top + m(SM_CYVIRTUALSCREEN) }, WS_EX_TOOLWINDOW, vec![]);
    let _ = unsafe { SetForegroundWindow(h) };
    h
}

pub fn window(r: RECT, ex: WINDOW_EX_STYLE, files: Vec<PathBuf>) -> HWND {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        FILES.set(files);
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("RdiE2E.Cover"), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_POPUP | WS_VISIBLE | WS_BORDER;
        let h = CreateWindowExW(
            ex,
            w!("RdiE2E.Cover"),
            w!("cover"),
            style,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        tx.send(h.0 as isize).unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
    HWND(rx.recv().unwrap() as _)
}
