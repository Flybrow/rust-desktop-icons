mod support;

use serde_json::json;
use std::{env, fs, sync::mpsc, thread, time::Duration};
use support::{click, fences, quit, show_desktop, wait, work};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

fn open(style: WINDOW_STYLE, r: RECT, show: SHOW_WINDOW_CMD) -> HWND {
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

fn close(h: HWND) {
    let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    thread::sleep(Duration::from_millis(300));
}

fn top_at((x, y): (i32, i32)) -> HWND {
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
}

fn center(r: RECT) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn main() {
    let w = work();
    let screen = unsafe { RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) } };
    let root = env::temp_dir().join(format!("rdi-zorder-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(data.join("fences").join("1")).unwrap();
    fs::write(data.join("fences").join("1").join("notes.txt"), "x").unwrap();
    let (fx, fy, fw, fh) = (w.left + support::scale(120), w.top + support::scale(120), support::scale(360), support::scale(240));
    let cfg = json!({"auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"),
        "fences": [{"id": 1, "x": fx, "y": fy, "w": fw, "h": fh, "tabs": [{"id": 1, "title": "Z"}]}]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut app = support::app(&root, &[], &[]);
    let pid = app.id();
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| support::verdict(ok, what, &mut fails);
    check(wait(10, || fences(pid).len() == 1), "fence shown");
    thread::sleep(Duration::from_millis(800));
    let fence = |p: (i32, i32)| support::class(top_at(p)) == "RustDesktopIcons.Fence";
    let desktop = |p: (i32, i32)| matches!(support::class(top_at(p)).as_str(), "Progman" | "WorkerW");
    let inside = (fx + support::scale(40), fy + fh / 2);

    for (name, style, r, show) in [
        ("full-screen window", WS_POPUP | WS_VISIBLE, screen, SW_SHOW),
        ("maximized window", WS_OVERLAPPEDWINDOW | WS_VISIBLE, w, SW_MAXIMIZE),
    ] {
        let g = open(style, r, show);
        click(center(w));
        check(wait(3, || top_at(center(w)) == g), &format!("{name} covers the screen"));
        for k in 1..=3 {
            show_desktop();
            check(wait(3, || top_at(center(w)) != g && fence(inside)), &format!("{name}: Win+D #{k} shows the desktop and the fence"));
            show_desktop();
            check(wait(3, || top_at(center(w)) == g), &format!("{name}: Win+D again #{k} brings the window back"));
        }
        close(g);
    }

    let over = RECT {
        left: fx + fw / 2,
        top: fy - support::scale(40),
        right: fx + fw / 2 + support::scale(500),
        bottom: fy + fh + support::scale(80),
    };
    let shared = (fx + fw * 3 / 4, fy + fh / 2);
    let g = open(WS_OVERLAPPEDWINDOW | WS_VISIBLE, over, SW_SHOWNORMAL);
    let spare = (over.right + support::scale(120), over.bottom.min(w.bottom - support::scale(40)));
    click(center(over));
    check(wait(3, || top_at(shared) == g), "a window covers half of the fence");
    click(inside);
    check(wait(2, || top_at(shared) == g), "clicking the fence keeps it under the window");
    if desktop(spare) {
        click(spare);
        click(inside);
        check(wait(2, || top_at(shared) == g), "after a desktop click, clicking the fence keeps it under the window");
    } else {
        println!("[SKIP] desktop click: no free desktop spot");
    }
    let small = open(WS_OVERLAPPEDWINDOW | WS_VISIBLE, RECT { left: 0, top: 0, right: 300, bottom: 200 }, SW_SHOWMINIMIZED);
    click(center(over));
    click(inside);
    check(wait(2, || top_at(shared) == g), "with a minimized window, clicking the fence keeps it under the window");
    click(center(over));
    show_desktop();
    check(wait(3, || fence(shared)), "Win+D over a normal window shows the whole fence");
    show_desktop();
    if top_at(shared) != g {
        unsafe {
            let _ = ShowWindow(g, SW_RESTORE);
        }
        click(center(over));
    }
    check(wait(3, || top_at(shared) == g), "after Win+D, the window back on screen covers the fence again");
    close(small);
    close(g);

    quit(&mut app);
    let _ = fs::remove_dir_all(&root);
    if fails.is_empty() {
        println!("ZORDER E2E OK");
    } else {
        println!("ZORDER E2E FAILED: {}", fails.join("; "));
        std::process::exit(1);
    }
}
