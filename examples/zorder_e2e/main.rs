mod lone;
#[path = "../support/mod.rs"]
mod support;
mod window;

use serde_json::json;
use std::{env, fs, thread, time::Duration};
use support::{chord, click, fences, front, quit, scale, show_desktop, wait, work};
use window::{center, close, open, top_at};
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F2, VK_HOME};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const TOGGLE_DESKTOP: usize = 407;

fn main() {
    let w = work();
    let screen = unsafe { RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) } };
    let root = env::temp_dir().join(format!("rdi-zorder-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    let (fx, fy, fw, fh) = (w.left + scale(120), w.top + scale(120), scale(360), scale(240));
    let places = [(fx, fy), (fx + fw + scale(20), fy), (fx, fy + fh + scale(20))];
    let place = |(id, (x, y)): (u64, (i32, i32))| json!({"id": id, "x": x, "y": y, "w": fw, "h": fh, "tabs": [{"id": id, "title": "Z"}]});
    let list: Vec<_> = (1..).zip(places).map(place).collect();
    for id in 1..=list.len() {
        let dir = data.join("fences").join(id.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "x").unwrap();
    }
    let cfg = json!({"auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "fences": list});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut app = support::app(&root, &[], &[]);
    let pid = app.id();
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| support::verdict(ok, what, &mut fails);
    check(wait(10, || fences(pid).len() == places.len()), "fences shown");
    thread::sleep(Duration::from_millis(800));
    let fence = |p: (i32, i32)| support::class(top_at(p)) == "RustDesktopIcons.Fence";
    let desktop = |p: (i32, i32)| matches!(support::class(top_at(p)).as_str(), "Progman" | "WorkerW");
    let bodies = places.map(|(x, y)| (x + scale(130), y + scale(70)));
    let inside = bodies[0];
    let (bare, framed) = (WS_POPUP | WS_VISIBLE, WS_OVERLAPPEDWINDOW | WS_VISIBLE);

    for (name, style, r, show, typed) in [
        ("full-screen window", bare, screen, SW_SHOW, false),
        ("full-screen window, once a fence had the keyboard", bare, screen, SW_SHOW, true),
        ("maximized window", framed, w, SW_MAXIMIZE, false),
        ("maximized window, once a fence had the keyboard", framed, w, SW_MAXIMIZE, true),
    ] {
        if typed {
            click(bodies[2]);
        }
        let g = open(style, r, show);
        click(center(w));
        check(wait(3, || top_at(center(w)) == g && !bodies.into_iter().any(fence)), &format!("{name} covers the screen"));
        for k in 1..=3 {
            show_desktop();
            let shown = wait(3, || top_at(center(w)) != g && bodies.into_iter().all(fence));
            check(shown, &format!("{name}: Win+D #{k} shows the desktop and every fence"));
            show_desktop();
            let back = wait(3, || top_at(center(w)) == g && !bodies.into_iter().any(fence));
            check(back, &format!("{name}: Win+D again #{k} brings the window back"));
        }
        close(g);
    }

    let beside = RECT { left: fx + fw * 2 + scale(40), top: fy, right: w.right - scale(40), bottom: fy + fh };
    let g = open(framed, beside, SW_SHOWNORMAL);
    let small = || unsafe { IsIconic(g) }.as_bool();
    click(center(beside));
    click(inside);
    let held = top_at(inside);
    check(wait(2, || front() == held && fence(inside)) && !small(), "a click on a fence beside a window gives it the keyboard");
    for k in 1..=3 {
        show_desktop();
        check(
            wait(3, || small() && bodies.into_iter().all(fence)),
            &format!("Win+D #{k} while a fence has the keyboard shows the desktop"),
        );
        show_desktop();
        check(wait(3, || !small() && front() == held), &format!("Win+D again #{k} brings the window and the keyboard back"));
    }
    let toggle = || {
        let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
        let _ = unsafe { PostMessageW(Some(bar), WM_COMMAND, WPARAM(TOGGLE_DESKTOP), LPARAM(0)) };
        thread::sleep(Duration::from_millis(800));
    };
    toggle();
    check(wait(3, || small() && bodies.into_iter().all(fence)), "the desktop is shown without the keyboard while a fence has it");
    toggle();
    check(wait(3, || !small() && front() == held), "shown again, the window comes back and the fence keeps the keyboard");
    close(g);
    let boxed = || !support::windows(pid, "Edit").is_empty();
    let typed = || {
        chord(&[VK_HOME]);
        chord(&[VK_F2]);
        let open = wait(2, boxed);
        chord(&[VK_ESCAPE]);
        open && wait(2, || !boxed())
    };
    for (name, style, r, show) in [("full-screen", bare, screen, SW_SHOW), ("maximized", framed, w, SW_MAXIMIZE)] {
        for (end, hidden) in [("closed", false), ("hidden", true), ("closed again", false)] {
            click(inside);
            let g = open(style, r, show);
            click(center(w));
            let covered = wait(3, || front() == g);
            thread::sleep(Duration::from_millis(300));
            if hidden {
                let _ = unsafe { ShowWindowAsync(g, SW_HIDE) };
            } else {
                close(g);
            }
            let back = wait(3, || front() == held);
            thread::sleep(Duration::from_millis(300));
            let now = support::class(front());
            check(covered && back && front() == held, &format!("a {name} program {end} gives the keyboard back to the fence (now {now})"));
            check(typed(), &format!("a {name} program {end}: the keys reach the fence"));
            if hidden {
                close(g);
            }
        }
    }
    for ms in (0..=80).step_by(10) {
        click(inside);
        let g = open(bare, screen, SW_SHOW);
        support::point(center(w));
        thread::sleep(Duration::from_millis(150));
        support::press(true);
        thread::sleep(Duration::from_millis(ms));
        close(g);
        support::press(false);
        let back = wait(2, || front() == held);
        let (after, now) = (60 + ms, support::class(front()));
        check(back, &format!("a program closed {after} ms after a click in it gives the keyboard back (now {now})"));
    }
    let settings = || {
        support::tray(pid, WM_LBUTTONDBLCLK);
        support::poll(4, || support::windows(pid, "RustDesktopIcons.Settings").first().copied()).unwrap_or_default()
    };
    click(inside);
    let set = settings();
    check(wait(3, || front() == set), "the settings opened after a click in a fence come to the front");
    thread::sleep(Duration::from_millis(500));
    support::close(set);
    let back = wait(3, || front() == held);
    check(back, &format!("closing the settings gives the keyboard back to the fence (now {})", support::class(front())));
    let set = settings();
    check(wait(3, || front() == set), "the settings come to the front again");
    thread::sleep(Duration::from_millis(500));
    for k in 1..=2 {
        show_desktop();
        let shown = wait(3, || matches!(support::class(front()).as_str(), "Progman" | "WorkerW"));
        check(shown, &format!("Win+D #{k} from the settings shows the desktop (now {})", support::class(front())));
        show_desktop();
        check(wait(3, || front() == set), &format!("Win+D again #{k} brings the settings back (now {})", support::class(front())));
    }
    support::close(set);
    wait(3, || support::windows(pid, "RustDesktopIcons.Settings").is_empty());

    let over = RECT { left: fx + fw / 2, top: fy - scale(40), right: fx + fw / 2 + scale(500), bottom: fy + fh + scale(80) };
    let shared = (fx + fw * 3 / 4, fy + fh / 2);
    let spare = (over.right + scale(120), over.bottom.min(w.bottom - scale(40)));
    if desktop(spare) {
        click(inside);
        let g = open(framed, over, SW_SHOWNORMAL);
        click(center(over));
        let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
        let moved = wait(3, || front() == g) && unsafe { SetForegroundWindow(bar) }.as_bool() && wait(2, || front() == bar);
        close(g);
        click(spare);
        thread::sleep(Duration::from_millis(500));
        let now = support::class(front());
        let kept = matches!(now.as_str(), "Progman" | "WorkerW");
        check(
            moved && kept,
            &format!("a program closed from the taskbar, then a click on the desktop: the desktop keeps the keyboard (now {now})"),
        );
    }
    let g = open(framed, over, SW_SHOWNORMAL);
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
    let small = open(framed, RECT { left: 0, top: 0, right: 300, bottom: 200 }, SW_SHOWMINIMIZED);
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
    lone::run(&mut check);
    if fails.is_empty() {
        println!("ZORDER E2E OK");
    } else {
        println!("ZORDER E2E FAILED: {}", fails.join("; "));
        std::process::exit(1);
    }
}
