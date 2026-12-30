use std::{sync::mpsc, thread, time::Duration};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

pub fn open(style: WINDOW_STYLE, r: RECT, show: SHOW_WINDOW_CMD) -> HWND {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("RdiE2E.Window"),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(5 as _),
            ..Default::default()
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("RdiE2E.Window"),
            w!("RdiE2E"),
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
        let _ = ShowWindow(h, show);
        tx.send(h.0 as isize).unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
    let h = HWND(rx.recv().unwrap() as _);
    thread::sleep(Duration::from_millis(500));
    h
}

pub fn close(h: HWND) {
    let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    thread::sleep(Duration::from_millis(300));
}

pub fn top_at((x, y): (i32, i32)) -> HWND {
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
}

pub fn center(r: RECT) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}
