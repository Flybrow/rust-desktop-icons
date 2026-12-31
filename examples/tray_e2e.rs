mod support;

use serde_json::{Value, json};
use std::{env, fs, thread, time::Duration};
use support::{app, chord, drag, fences, menu, point, poll, saved, type_text, wait, windows, work};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_A, VK_CONTROL, VK_ESCAPE, VK_RETURN},
    WindowsAndMessaging::{WM_LBUTTONDBLCLK, WM_RBUTTONUP},
};

fn tray(pid: u32, event: u32) {
    let w = work();
    point(((w.left + w.right) / 2, (w.top + w.bottom) / 2));
    support::tray(pid, event);
}

fn tray_menu(pid: u32, path: &[&str]) -> bool {
    tray(pid, WM_RBUTTONUP);
    menu::open() && menu::pick(path)
}

fn main() {
    let w = work();
    let root = env::temp_dir().join(format!("rdi-tray-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(data.join("fences").join("1")).unwrap();
    let portal = root.join("Projects");
    fs::create_dir_all(&portal).unwrap();
    fs::write(portal.join("plan.txt"), "x").unwrap();
    let (x0, y0) = (w.left + 200, w.top + 200);
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "autostart": true, "version": env!("CARGO_PKG_VERSION"),
        "peek_key": null, "search_key": null,
        "fences": [{"id": 1, "x": x0, "y": y0, "w": 300, "h": 200, "tabs": [{"id": 1, "title": "Tray"}]}]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_TOP", "1"), ("RDI_PICK", portal.to_str().unwrap())], &[]);
    let pid = child.id();
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| {
        support::verdict(ok, what, &mut fails);
    };
    let until = |f: &dyn Fn(&Value) -> bool| wait(3, || f(&saved(&data)));
    check(wait(10, || fences(pid).len() == 1), "fence shown");
    thread::sleep(Duration::from_millis(800));

    tray_menu(pid, &["Layouts", "Save current layout"]);
    check(until(&|c| c["snapshots"].as_array().is_some_and(|a| a.len() == 1)), "Layouts → Save current layout adds a layout");
    let name = saved(&data)["snapshots"][0]["name"].as_str().unwrap_or("").to_string();
    let r = fences(pid)[0];
    drag((r.left + 80, r.top + 12), (r.left + 380, r.top + 212));
    thread::sleep(Duration::from_millis(500));
    let moved = until(&|c| c["fences"][0]["x"] != json!(x0));
    tray_menu(pid, &["Layouts", &name, "Restore"]);
    check(
        moved && until(&|c| c["fences"][0]["x"] == json!(x0) && c["fences"][0]["y"] == json!(y0)) && wait(3, || fences(pid)[0].left == x0),
        "Restore puts the fences back where the layout was saved",
    );
    tray_menu(pid, &["Layouts", &name, "Rename"]);
    thread::sleep(Duration::from_millis(400));
    chord(&[VK_CONTROL, VK_A]);
    type_text("Work");
    chord(&[VK_RETURN]);
    check(until(&|c| c["snapshots"][0]["name"] == "Work"), "a layout can be renamed");
    tray_menu(pid, &["Layouts", "Work", "Delete"]);
    check(until(&|c| c["snapshots"].as_array().is_none_or(|a| a.is_empty())), "a layout can be deleted");

    tray(pid, WM_RBUTTONUP);
    let open = menu::open();
    let entries = menu::level(0);
    menu::close();
    let wanted = ["New fence", "Search the fences…", "Layouts", "Privacy mode", "Settings…", "Check for updates", "About", "Quit"];
    let said: Vec<&String> = entries.iter().filter(|e| *e != "Undo").collect();
    check(open && said == wanted, &format!("the tray menu goes straight to what is used every day ({entries:?})"));

    tray_menu(pid, &["Search the fences"]);
    check(wait(3, || windows(pid, "RustDesktopIcons.Search").len() == 1), "Search the fences… opens the search");
    chord(&[VK_ESCAPE]);
    check(wait(3, || windows(pid, "RustDesktopIcons.Search").is_empty()), "Esc closes it");
    tray_menu(pid, &["Settings"]);
    let s = poll(3, || windows(pid, "RustDesktopIcons.Settings").first().copied());
    check(s.is_some(), "Settings… opens the settings");
    s.into_iter().for_each(support::close);
    thread::sleep(Duration::from_millis(400));
    tray(pid, WM_LBUTTONDBLCLK);
    let s = poll(3, || windows(pid, "RustDesktopIcons.Settings").first().copied());
    check(s.is_some(), "double-clicking the tray icon opens the settings");
    s.into_iter().for_each(support::close);
    thread::sleep(Duration::from_millis(400));
    let tabs =
        |f: &dyn Fn(&Value) -> bool| saved(&data)["fences"].as_array().map_or(0, |all| all.iter().filter(|x| f(&x["tabs"][0])).count());
    let shows = |t: &Value| t["portal"] == json!(portal) && t["title"] == "Projects";
    let slides = |t: &Value| t["media"]["from"].to_string().contains("Projects");
    let camera = |t: &Value| t["media"]["from"].to_string().contains("rtsp://127.0.0.1:9/cam");
    let written = |text: &'static str| move |t: &Value| t["note"] == json!(text);
    tray_menu(pid, &["New fence", "Icons and files"]);
    check(wait(3, || fences(pid).len() == 2), "New fence → Icons and files creates a fence");
    let named = |name: &'static str| move |t: &Value| t["title"] == name;
    let field = || windows(pid, "Edit").len();
    let asked = wait(2, || field() == 1);
    type_text("Games");
    chord(&[VK_RETURN]);
    check(asked && wait(4, || tabs(&named("Games")) == 1 && field() == 0), "its name is ready to be typed at once, Enter keeps it");
    tray_menu(pid, &["New fence", "Folder contents"]);
    check(wait(3, || tabs(&shows) == 1 && fences(pid).len() == 3), "New fence → Folder contents… shows the picked folder");
    tray_menu(pid, &["New fence", "Note"]);
    thread::sleep(Duration::from_millis(500));
    type_text("Milk");
    chord(&[VK_ESCAPE]);
    check(wait(4, || tabs(&written("Milk")) == 1), "New fence → Note opens a note ready to type");
    tray_menu(pid, &["New fence", "Slideshow of a folder"]);
    check(wait(5, || tabs(&slides) == 1), "New fence → Slideshow of a folder… shows its photos");
    tray_menu(pid, &["New fence", "Photos and videos"]);
    check(wait(5, || tabs(&slides) == 2), "New fence → Photos and videos… shows the picked files");
    tray_menu(pid, &["New fence", "Camera or online video"]);
    let asked = wait(3, || !support::dialogs(pid).is_empty());
    type_text("rtsp://127.0.0.1:9/cam");
    chord(&[VK_RETURN]);
    check(asked && wait(5, || tabs(&camera) == 1), "New fence → Camera or online video… asks for an address and connects to it");
    let run = |args: &[&str]| _ = app(&root, &[], args).wait();
    run(&["--portal"]);
    check(wait(3, || tabs(&shows) == 2), "the entry of an older version (--portal) still works");
    run(&["--new", "folder"]);
    check(wait(3, || tabs(&shows) == 3), "the desktop menu (--new folder) asks the running app for the contents of a folder");
    run(&["--new", "note"]);
    thread::sleep(Duration::from_millis(500));
    type_text("Bread");
    chord(&[VK_ESCAPE]);
    check(wait(4, || tabs(&written("Bread")) == 1), "the desktop menu (--new note) opens a note ready to type");
    let spot = (w.left + (w.right - w.left) / 3, w.top + (w.bottom - w.top) / 3);
    point(spot);
    run(&["--new", "ask", "C:\\New Rust Desktop Icons fence.rdizone"]);
    let kinds = if menu::open() { menu::level(0) } else { vec![] };
    let six = ["Icons and files", "Folder contents…", "Note", "Photos and videos…", "Slideshow of a folder…", "Camera or online video…"];
    let before = fences(pid);
    let picked = menu::pick(&["Icons and files"]);
    let made = poll(3, || fences(pid).into_iter().find(|r| !before.contains(r)));
    let there = made.is_some_and(|r| (r.left..r.right).contains(&spot.0) && (r.top..r.bottom).contains(&spot.1));
    check(kinds == six && picked && there, &format!("Windows' New menu (--new ask) lists the six kinds and makes one there ({kinds:?})"));
    tray_menu(pid, &["About"]);
    let soft = support::poll(3, || windows(pid, support::MESSAGE).first().copied()).is_some_and(|m| support::wait(2, || support::drawn(m)));
    check(soft, "About opens a message drawn in the app's own style, not a Windows box");
    let about = support::answer(pid, &[VK_RETURN]);
    check(about && wait(3, || support::dialogs(pid).is_empty()), "About shows the version, OK closes it");
    tray_menu(pid, &["Quit"]);
    let mut quit = false;
    for _ in 0..50 {
        if child.try_wait().ok().flatten().is_some() {
            quit = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    check(quit, "Quit closes the app");
    if !quit {
        support::quit(&mut child);
    }
    let mut kept = saved(&data);
    kept["hide_tray"] = json!(true);
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&kept).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_TOP", "1")], &["--settings"]);
    let pid = child.id();
    let settings = |secs: u64| poll(secs, || windows(pid, "RustDesktopIcons.Settings").first().copied());
    let first = settings(10);
    check(first.is_some(), "--settings (the desktop menu) starts the app on its settings");
    first.into_iter().for_each(support::close);
    let closed = wait(3, || windows(pid, "RustDesktopIcons.Settings").is_empty());
    let hidden = !fences(pid).is_empty() && !wait(3, || support::tray_icon(pid));
    check(hidden, "with its tray icon hidden the app starts without it, its fences shown");
    run(&[]);
    check(closed && settings(3).is_some(), "and starting it again opens the settings");
    support::quit(&mut child);
    let _ = fs::remove_dir_all(&root);
    if fails.is_empty() {
        println!("TRAY E2E OK");
    } else {
        println!("{} check(s) failed", fails.len());
        std::process::exit(1);
    }
}
