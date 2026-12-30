mod support;

use serde_json::json;
use std::{env, fs, path::PathBuf, thread, time::Duration};
use support::{app, capture, chord, desk, double_click, fences, quit, scale, type_text, wait, windows, work};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_ESCAPE, VK_F2, VK_F9, VK_F11, VK_F12, VK_MENU, VK_SHIFT};

const PEEK: [windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F11];
const SEARCH: [windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F12];
use windows::Win32::UI::WindowsAndMessaging::*;

fn topmost(pid: u32) -> bool {
    let f = support::windows(pid, "RustDesktopIcons.Fence");
    !f.is_empty() && f.iter().all(|h| unsafe { GetWindowLongPtrW(*h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0)
}

fn above_desktop(pid: u32) -> bool {
    let f = support::windows(pid, "RustDesktopIcons.Fence");
    let owned = |h: HWND| unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| matches!(support::class(o).as_str(), "Progman" | "WorkerW"));
    let seen = |h: HWND| {
        let r = support::rect(h);
        let hit = unsafe { GetAncestor(WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: r.top + 12 }), GA_ROOT) };
        hit == h
    };
    !f.is_empty() && f.iter().all(|h| owned(*h) && seen(*h))
}

fn main() {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    let shots = env::args().skip_while(|a| a != "--shots").nth(1).map(PathBuf::from);
    let w = work();
    let root = env::temp_dir().join(format!("rdi-peek-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    for (id, files) in [(1, vec!["Photo été.jpg", "notes.txt"]), (2, vec!["rapport.docx"]), (3, vec!["budget.xlsx"])] {
        let dir = data.join("fences").join(id.to_string());
        fs::create_dir_all(&dir).unwrap();
        files.iter().for_each(|f| fs::write(dir.join(f), "x").unwrap());
    }
    let tabs = json!([{"id": 2, "title": "Bureau"}, {"id": 3, "title": "Compta"}]);
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "dblclick_hide": true,
        "peek_key": {"mods": 7, "vk": 122}, "search_key": {"mods": 7, "vk": 123}, "hide_key": {"mods": 7, "vk": 120}, "fences": [
        {"id": 1, "x": w.left + scale(200), "y": w.top + scale(150), "w": scale(360), "h": scale(240), "tabs": [{"id": 1, "title": "Photos"}]},
        {"id": 2, "x": w.left + scale(650), "y": w.top + scale(150), "w": scale(360), "h": scale(240), "labels": false, "tabs": tabs}
    ]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut app = app(&root, &[("RDI_REAL_DESKTOP", "1")], &[]);
    let pid = app.id();
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| {
        support::verdict(ok, what, &mut fails);
    };
    check(wait(10, || fences(pid).len() == 2), "two fences shown");
    thread::sleep(Duration::from_millis(800));
    let hide = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F9];
    support::click((w.left + scale(260), w.top + scale(190 + support::bar_h())));
    thread::sleep(Duration::from_millis(400));
    chord(&[VK_F2]);
    let editing = wait(3, || !windows(pid, "Edit").is_empty());
    chord(&hide);
    let hidden = wait(3, || fences(pid).is_empty());
    check(editing && hidden && windows(pid, "Edit").is_empty(), "Hide all closes a rename box left open in a fence");
    chord(&hide);
    wait(3, || fences(pid).len() == 2);
    thread::sleep(Duration::from_millis(600));

    support::show_desktop();
    check(wait(3, || above_desktop(pid)), "Win+D (Show desktop) leaves the fences visible on the desktop");
    support::show_desktop();

    chord(&PEEK);
    check(wait(3, || topmost(pid)), "the peek shortcut brings the fences above the windows");
    check(windows(pid, "RustDesktopIcons.Overlay").len() == 1, "a dim layer covers the rest of the screen");
    type_text("ete");
    check(wait(3, || windows(pid, "RustDesktopIcons.Search").len() == 1), "typing while peeking opens the search");
    thread::sleep(Duration::from_millis(400));
    if let Some(dir) = &shots {
        capture(&RECT { left: w.left, top: w.top, right: w.right, bottom: w.bottom }, &dir.join("peek_search.bmp"));
    }
    chord(&[VK_ESCAPE]);
    check(wait(3, || windows(pid, "RustDesktopIcons.Search").is_empty()), "Esc closes the search");
    if !topmost(pid) {
        chord(&PEEK);
        wait(3, || topmost(pid));
    }
    chord(&[VK_ESCAPE]);
    check(wait(3, || !topmost(pid) && windows(pid, "RustDesktopIcons.Overlay").is_empty()), "Esc ends the peek");

    chord(&PEEK);
    wait(3, || topmost(pid));
    let bar = (w.left + scale(500), w.top + scale(150 + support::bar_h() / 2));
    support::right_click(bar);
    let copied = support::menu::open() && support::menu::pick(&["Duplicate"]);
    let shown = wait(3, || fences(pid).len() == 3 && windows(pid, "RustDesktopIcons.Overlay").is_empty());
    check(copied && shown, "Duplicate while peeking ends the peek, so the copy is not left under the dim layer");
    support::right_click(bar);
    if support::menu::open() {
        support::menu::pick(&["Undo"]);
    }
    wait(3, || fences(pid).len() == 2);
    thread::sleep(Duration::from_millis(400));

    chord(&PEEK);
    wait(3, || topmost(pid));
    type_text("note");
    wait(3, || windows(pid, "RustDesktopIcons.Search").len() == 1);
    support::point((w.left + 30, w.bottom - 30));
    support::press(true);
    support::press(false);
    let gone = wait(3, || windows(pid, "RustDesktopIcons.Overlay").is_empty() && windows(pid, "RustDesktopIcons.Search").is_empty());
    check(gone, "one click outside ends the peek and closes the search");

    chord(&SEARCH);
    check(wait(3, || windows(pid, "RustDesktopIcons.Search").len() == 1), "the search shortcut opens the search");
    chord(&[VK_ESCAPE]);
    wait(3, || windows(pid, "RustDesktopIcons.Search").is_empty());

    let lv = desk::listview();
    let uncovered = support::free_desktop_spot(&fences(pid)).is_none();
    if uncovered {
        support::show_desktop();
    }
    match support::free_desktop_spot(&fences(pid)) {
        Some(p) => {
            double_click(p);
            let known = desk::positions().len();
            let gone = wait(3, || fences(pid).is_empty());
            check(gone, &format!("double-click on the empty desktop hides the fences (at {p:?}, {known} icons known)"));
            check(!unsafe { IsWindowVisible(lv) }.as_bool(), "double-click on the empty desktop hides the icons");
            support::explorer_restarted(pid);
            check(fences(pid).is_empty() && !unsafe { IsWindowVisible(lv) }.as_bool(), "an Explorer restart keeps everything hidden");
            thread::sleep(Duration::from_millis(600));
            double_click(p);
            check(wait(3, || fences(pid).len() == 2), "a second double-click shows the fences again");
            check(unsafe { IsWindowVisible(lv) }.as_bool(), "a second double-click shows the icons again");
        }
        None => println!("[SKIP] double-click: no empty desktop spot visible"),
    }
    quit(&mut app);
    let mut cfg = support::saved(&data);
    cfg["hide_desktop"] = json!(false);
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut app = support::app(&root, &[("RDI_REAL_DESKTOP", "1")], &[]);
    let pid = app.id();
    check(wait(10, || fences(pid).len() == 2), "fences shown again with Hide all: desktop icons too off");
    thread::sleep(Duration::from_millis(800));
    match support::free_desktop_spot(&fences(pid)) {
        Some(p) => {
            double_click(p);
            check(wait(3, || fences(pid).is_empty()), "with Hide all: desktop icons too off, a double-click still hides the fences");
            check(unsafe { IsWindowVisible(lv) }.as_bool(), "and leaves the desktop icons visible");
            thread::sleep(Duration::from_millis(600));
            double_click(p);
            check(wait(3, || fences(pid).len() == 2), "a second double-click shows the fences again");
        }
        None => println!("[SKIP] Hide all without desktop icons: no empty desktop spot visible"),
    }
    quit(&mut app);
    if uncovered {
        support::show_desktop();
    }
    if !unsafe { IsWindowVisible(lv) }.as_bool() {
        let _ = unsafe { ShowWindow(lv, SW_SHOWNA) };
        check(false, "desktop icons visible after quitting");
    }
    if fails.is_empty() {
        let _ = fs::remove_dir_all(&root);
        println!("all peek checks passed");
    } else {
        println!("{} failed", fails.len());
        std::process::exit(1);
    }
}
