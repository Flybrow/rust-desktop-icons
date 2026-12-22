#[path = "support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, thread, time::Duration};
use support::{app, chord, clip, drag, menu, point, press, quit, rect, right_click, saved, type_text, wait, windows, work};
use windows::Win32::{
    Foundation::HWND,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*},
};

fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

fn click_at(p: (i32, i32)) {
    point(p);
    sleep(150);
    press(true);
    press(false);
    sleep(700);
}

fn double_at(p: (i32, i32)) {
    support::double_click(p);
    sleep(900);
}

fn k(h: HWND) -> i32 {
    unsafe { GetDpiForWindow(h) as i32 }
}

fn icon(h: HWND) -> (i32, i32) {
    let r = rect(h);
    (r.left + 60 * k(h) / 96, r.top + 70 * k(h) / 96)
}

fn label(h: HWND) -> (i32, i32) {
    let r = rect(h);
    (r.left + 60 * k(h) / 96, r.top + 108 * k(h) / 96)
}

fn empty(h: HWND) -> (i32, i32) {
    let r = rect(h);
    (r.right - 20, r.bottom - 20)
}

fn shown(h: HWND) -> Vec<String> {
    clip::clear();
    click_at(empty(h));
    chord(&[VK_CONTROL, VK_A]);
    chord(&[VK_CONTROL, VK_C]);
    sleep(300);
    clip::names()
}

fn copied() -> Vec<String> {
    clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    sleep(300);
    clip::names()
}

fn editing(pid: u32) -> bool {
    !windows(pid, "Edit").is_empty()
}

fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

struct Run {
    pid: u32,
    data: PathBuf,
    fails: Vec<String>,
}

impl Run {
    fn check(&mut self, ok: bool, what: &str) {
        support::verdict(ok, what, &mut self.fails);
    }

    fn dir(&self, id: u64) -> PathBuf {
        self.data.join("fences").join(id.to_string())
    }

    fn fence(&self, id: u64) -> Value {
        saved(&self.data)["fences"].as_array().and_then(|a| a.iter().find(|f| f["id"] == id).cloned()).unwrap_or_default()
    }

    fn hwnd(&self, id: u64) -> Option<HWND> {
        let f = self.fence(id);
        support::windows(self.pid, "RustDesktopIcons.Fence").into_iter().find(|h| {
            let r = rect(*h);
            (r.left as i64 - f["x"].as_i64().unwrap_or(0)).abs() < 40 && (r.top as i64 - f["y"].as_i64().unwrap_or(0)).abs() < 40
        })
    }
}

fn setup(data: &std::path::Path, dir: impl Fn(u64) -> PathBuf) {
    let w = work();
    fs::create_dir_all(dir(1).join("Inside").join("Deeper")).unwrap();
    fs::write(dir(1).join("Inside").join("Deeper").join("z.txt"), "x").unwrap();
    fs::create_dir_all(dir(2).join("Name")).unwrap();
    fs::write(dir(2).join("Name").join("in.txt"), "x").unwrap();
    fs::create_dir_all(dir(3)).unwrap();
    fs::write(dir(3).join("keep.txt"), "x").unwrap();
    fs::create_dir_all(dir(4)).unwrap();
    fs::write(dir(4).join("incoming.txt"), "x").unwrap();
    let fence = |id: u64, col: i32, title: &str| {
        json!({"id": id, "x": w.left + 40 + col * 340, "y": w.top + 80, "w": 300, "h": 220, "auto_height": false,
               "tabs": [{"id": id, "title": title}]})
    };
    let mut single = fence(1, 0, "Single");
    single["click"] = json!("Single");
    let mut double = fence(2, 1, "Double");
    double["click"] = json!("Double");
    let mut locked = fence(3, 2, "Locked");
    locked["lock_items"] = json!(true);
    locked["click"] = json!("Double");
    let mut other = fence(4, 0, "Other");
    other["y"] = json!(w.top + 400);
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"),
        "fences": [single, double, locked, other]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
}

fn single(t: &mut Run, h: HWND) {
    click_at(icon(h));
    t.check(shown(h) == names(&["Deeper"]), "single click: one click opens a folder in the fence");
    chord(&[VK_BACK]);
    sleep(600);
    point(icon(h));
    sleep(150);
    support::hold(VK_CONTROL, true);
    press(true);
    press(false);
    support::hold(VK_CONTROL, false);
    sleep(600);
    t.check(copied() == names(&["Inside"]), "single click: Ctrl+click only selects");
    double_at(icon(h));
    t.check(shown(h) == names(&["Deeper"]), "single click: a double click opens the folder once, not the item under it next");
    chord(&[VK_BACK]);
    sleep(600);
}

fn double(t: &mut Run, h: HWND) {
    click_at(label(h));
    sleep(800);
    t.check(!editing(t.pid), "double click: a first click on a name only selects it");
    click_at(label(h));
    t.check(wait(3, || editing(t.pid)), "double click: a second click on the selected name starts a rename");
    type_text("Renamed");
    chord(&[VK_RETURN]);
    t.check(wait(3, || t.dir(2).join("Renamed").is_dir()), "the slow-click rename renames the folder");
    sleep(800);
    click_at(empty(h));
    click_at(label(h));
    sleep(800);
    double_at(label(h));
    sleep(600);
    t.check(!editing(t.pid), "a double click on the selected name opens it instead of renaming it");
    t.check(shown(h) == names(&["in.txt"]), "double click on the name opens the folder in the fence");
    chord(&[VK_BACK]);
    sleep(600);
    click_at(label(h));
    sleep(800);
    point(label(h));
    press(true);
    press(false);
    chord(&[VK_RETURN]);
    sleep(1200);
    t.check(!editing(t.pid), "Enter right after a slow click opens the item and cancels the rename");
    t.check(shown(h) == names(&["in.txt"]), "Enter opens the selected folder in the fence");
    chord(&[VK_BACK]);
    sleep(600);
}

fn locked(t: &mut Run, h: HWND, other: HWND) {
    let file = t.dir(3).join("keep.txt");
    click_at(label(h));
    sleep(800);
    click_at(label(h));
    sleep(1000);
    t.check(!editing(t.pid), "locked icons: a slow second click does not rename");
    chord(&[VK_F2]);
    sleep(800);
    t.check(!editing(t.pid), "locked icons: F2 does not rename");
    chord(&[VK_DELETE]);
    sleep(1500);
    t.check(file.exists() && support::dialog_text(t.pid).is_empty(), "locked icons: Delete does nothing");
    clip::clear();
    chord(&[VK_CONTROL, VK_X]);
    sleep(300);
    t.check(clip::names().is_empty(), "locked icons: Ctrl+X cuts nothing");
    let r = rect(other);
    drag(icon(h), ((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    sleep(1500);
    t.check(file.exists() && !t.dir(4).join("keep.txt").exists(), "locked icons: dragging an icon out does nothing");
    right_click(icon(h));
    let open = menu::open();
    let entries: Vec<String> = menu::entries().iter().map(|e| e.replace('&', "").to_lowercase()).collect();
    menu::close();
    let banned = ["move to", "delete", "supprimer", "rename", "renommer", "cut", "couper"];
    let gone = entries.iter().all(|e| !banned.iter().any(|b| e.split('\t').next().unwrap_or("").trim() == *b));
    t.check(open && !entries.is_empty() && gone, "locked icons: the item menu has no Move to, Delete, Rename or Cut");
    if !gone {
        println!("      entries: {entries:?}");
    }
    drag(icon(other), ((rect(h).left + rect(h).right) / 2, rect(h).bottom - 30));
    t.check(wait(5, || t.dir(3).join("incoming.txt").exists()), "locked icons: new files can still be dropped in");
    right_click(empty(h));
    let off = menu::open() && menu::pick(&["Lock icons"]);
    t.check(off && wait(3, || t.fence(3)["lock_items"] == false), "Lock icons turns the lock off");
}

fn menus(t: &mut Run, other: HWND) {
    right_click(empty(other));
    let picked = menu::open()
        && menu::pick(&["Customize"])
        && support::settings::set(t.pid, &t.data, ("Opening", "Open items"), Some("Single click"));
    t.check(picked && wait(3, || t.fence(4)["click"] == "Single"), "Customize… → Open items → Single click is saved per fence");
    right_click(empty(other));
    let picked = menu::open() && menu::pick(&["Lock icons"]);
    t.check(picked && wait(3, || t.fence(4)["lock_items"] == true), "Lock icons is saved per fence");
}

fn main() {
    let root = env::temp_dir().join(format!("rdi-click-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    let mut t = Run { pid: 0, data: data.clone(), fails: vec![] };
    setup(&data, |id| t.dir(id));
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    t.pid = child.id();
    t.check(wait(10, || support::fences(t.pid).len() == 4), "four fences shown");
    sleep(1000);
    let hs: Vec<Option<HWND>> = (1..=4).map(|id| t.hwnd(id)).collect();
    let [Some(s), Some(d), Some(l), Some(o)] = hs[..] else {
        t.check(false, "fences found");
        quit(&mut child);
        std::process::exit(1);
    };
    single(&mut t, s);
    double(&mut t, d);
    locked(&mut t, l, o);
    menus(&mut t, o);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
    if t.fails.is_empty() {
        println!("CLICK E2E OK");
    } else {
        println!("{} check(s) failed", t.fails.len());
        std::process::exit(1);
    }
}
