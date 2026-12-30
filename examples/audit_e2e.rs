#[path = "support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, thread, time::Duration};
use support::{app, chord, click, clip, menu, point, quit, rect, right_click, scale, type_text, wait, windows, work};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::SetForegroundWindow},
};

fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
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

    fn fence(&self, id: u64) -> Value {
        support::fence_cfg(&self.data, id)
    }

    fn hwnd(&self, id: u64) -> HWND {
        let f = self.fence(id);
        let (x, y) = (f["x"].as_i64().unwrap_or(0) as i32, f["y"].as_i64().unwrap_or(0) as i32);
        windows(self.pid, "RustDesktopIcons.Fence")
            .into_iter()
            .find(|h| (rect(*h).left - x).abs() < scale(40) && (rect(*h).top - y).abs() < scale(60))
            .unwrap_or_default()
    }

    fn order(&self) -> Vec<String> {
        let o = &self.fence(1)["tabs"][0]["order"];
        o.as_array().map_or(vec![], |a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
    }

    fn at(&self, name: &str) -> Option<usize> {
        self.order().iter().position(|n| n.starts_with(name))
    }

    fn dir(&self, tab: u64) -> PathBuf {
        self.data.join("fences").join(tab.to_string())
    }
}

const CELL: i32 = 104;
const BIN: &str = "{645FF040-5081-101B-9F08-00AA002F954E}";

fn cell(h: HWND, i: i32) -> (i32, i32) {
    let r = rect(h);
    let cols = ((r.right - r.left - scale(14)) / scale(CELL)).max(1);
    (r.left + scale(56) + (i % cols) * scale(CELL), r.top + scale(support::bar_h()) + scale(36) + (i / cols) * scale(CELL))
}

fn tab(h: HWND, i: i32) -> (i32, i32) {
    let r = rect(h);
    (r.left + (r.right - r.left) * (1 + 2 * i) / 4, r.top + scale(support::bar_h()) / 2)
}

fn focus(h: HWND) {
    let _ = unsafe { SetForegroundWindow(h) };
    sleep(300);
}

fn shot(name: &str) {
    if let Ok(dir) = env::var("SHOTS") {
        let w = work();
        support::capture(&w, &PathBuf::from(dir).join(format!("audit_step_{name}.bmp")));
    }
}

fn copied(h: HWND, at: (i32, i32)) -> Vec<String> {
    click(at);
    sleep(250);
    let _ = unsafe { SetForegroundWindow(h) };
    clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    sleep(300);
    clip::names()
}

fn setup(data: &std::path::Path) {
    let w = work();
    let files = [
        (1u64, vec!["a1.txt", "a2.txt", "a3.txt", "a4.txt"]),
        (3, vec!["b1.txt"]),
        (2, vec!["r1.txt", "r2.txt", "r3.txt"]),
        (5, vec!["s1.txt", "s2.txt"]),
        (7, vec!["d1.txt", "d2.txt"]),
        (8, vec!["e1.txt"]),
    ];
    fs::create_dir_all(data.join("fences").join("5").join("Sub")).unwrap();
    fs::create_dir_all(data.join("fences").join("7").join("Sub")).unwrap();
    fs::write(data.join("fences").join("7").join("Sub").join("inside.txt"), "x").unwrap();
    for (tab, names) in files {
        let dir = data.join("fences").join(tab.to_string());
        fs::create_dir_all(&dir).unwrap();
        names.iter().for_each(|n| fs::write(dir.join(n), "x").unwrap());
    }
    let tabs = json!({"id": 1, "x": w.left + scale(60), "y": w.top + scale(200), "w": scale(440), "h": scale(320), "auto_height": false,
        "tabs": [{"id": 1, "title": "A", "sort": "Custom", "order": ["a1.txt", "a2.txt", "a3.txt", "a4.txt"]}, {"id": 3, "title": "B"}]});
    let bin = json!({"id": 2, "x": w.left + scale(600), "y": w.top + scale(200), "w": scale(340), "h": scale(260), "auto_height": false,
        "tabs": [{"id": 2, "title": "Bin", "system": ["RecycleBin"], "sort": "Custom",
            "order": ["r1.txt", format!("::{BIN}"), "r2.txt", "r3.txt"]}]});
    let portal = data.parent().unwrap().join("portal");
    fs::create_dir_all(&portal).unwrap();
    fs::write(portal.join("p.txt.rdi.part"), "half").unwrap();
    let bare = json!({"id": 5, "x": w.left + scale(60), "y": w.top + scale(600), "w": scale(440), "h": scale(220), "auto_height": false,
        "borderless": true, "custom": ["Borderless"], "tabs": [{"id": 5, "title": "Bare"}, {"id": 6, "title": "P", "portal": portal}]});
    let note = json!({"id": 4, "x": w.left + scale(600), "y": w.top + scale(600), "w": scale(340), "h": scale(220), "auto_height": false,
        "tabs": [{"id": 4, "title": "Note", "note": "hello world"}]});
    let details = json!({"id": 7, "x": w.left + scale(1000), "y": w.top + scale(200), "w": scale(420), "h": scale(230), "auto_height": false,
        "browse": true, "custom": ["Browse"],
        "tabs": [{"id": 7, "title": "D1", "view": "Details"}, {"id": 8, "title": "D2", "view": "Details"}]});
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"),
        "peek_key": {"mods": 7, "vk": 122}, "search_key": null, "short": {"on": true, "pins": [{"verb": "rdi-none", "path": ["Nope"]}]},
        "fences": [tabs, bin, bare, note, details]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
}

fn across_tabs(t: &mut Run, h: HWND) {
    let from = cell(h, 0);
    point(from);
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(from, tab(h, 1));
    sleep(900);
    let r = rect(h);
    support::glide(tab(h, 1), ((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    sleep(300);
    support::press(false);
    let moved = wait(5, || t.dir(3).join("a1.txt").exists() && !t.dir(1).join("a1.txt").exists());
    t.check(moved, "an icon dragged over another tab's header and dropped in its body moves into that tab");
    click(tab(h, 0));
    sleep(800);
}

fn line(t: &mut Run, h: HWND) {
    if t.at("|line|") == Some(0) {
        return;
    }
    right_click(cell(h, 0));
    let added = menu::open() && menu::pick(&["Insert", "Separator"]);
    t.check(added && wait(3, || t.at("|line|") == Some(0)), "a separator is inserted first");
    sleep(800);
}

fn sep_undo(t: &mut Run, h: HWND) {
    line(t, h);
    support::drag(cell(h, 0), cell(h, 2));
    let moved = wait(3, || t.at("|line|") == Some(2));
    sleep(500);
    let _ = unsafe { SetForegroundWindow(h) };
    chord(&[VK_CONTROL, VK_Z]);
    let back = wait(3, || t.at("|line|") == Some(0));
    t.check(moved && back, &format!("Ctrl+Z undoes a separator move, not the step before it ({:?})", t.order()));
    sleep(800);
}

fn sep_escape(t: &mut Run, h: HWND) {
    line(t, h);
    focus(h);
    point(cell(h, 0));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(cell(h, 0), cell(h, 2));
    chord(&[VK_ESCAPE]);
    sleep(300);
    support::press(false);
    sleep(800);
    t.check(t.at("|line|") == Some(0), &format!("Escape cancels a separator drag ({:?})", t.order()));
}

fn rename(t: &mut Run, h: HWND) {
    let before = t.at("a3");
    click(cell(h, before.unwrap_or(0) as i32));
    focus(h);
    chord(&[VK_F2]);
    sleep(500);
    chord(&[VK_CONTROL, VK_A]);
    type_text("zz.txt");
    chord(&[VK_RETURN]);
    let renamed = wait(3, || t.dir(1).join("zz.txt").exists());
    t.check(renamed && before.is_some() && wait(3, || t.at("zz") == before), &format!("a renamed icon keeps its place ({:?})", t.order()));
}

fn altgr(t: &mut Run, h: HWND) {
    right_click(cell(h, 1));
    let added = menu::open() && menu::pick(&["Insert", "Empty space"]) && wait(3, || t.at("|space|").is_some());
    sleep(800);
    let _ = unsafe { SetForegroundWindow(h) };
    sleep(300);
    chord(&[VK_CONTROL, VK_MENU, VK_Z]);
    sleep(1500);
    t.check(added && t.at("|space|").is_some(), "AltGr+Z (Polish ż) types, it does not undo the last action");
}

fn keyboard_menu(t: &mut Run, h: HWND) {
    let target = copied(h, cell(h, 2));
    click(cell(h, 1));
    focus(h);
    chord(&[VK_RIGHT]);
    sleep(300);
    point(cell(h, 1));
    sleep(300);
    clip::clear();
    chord(&[VK_SHIFT, VK_F10]);
    shot("f10_menu");
    let open = menu::open();
    let short = menu::entries().iter().any(|e| e.starts_with("More options"));
    t.check(open && short, "Shift+F10 opens the short menu when it is on, like a right click");
    let copy = if menu::entries().iter().any(|e| e.replace('&', "") == "Copier") { "Copier" } else { "Copy" };
    let picked = open && menu::pick(&[copy]);
    sleep(400);
    let got = clip::names();
    t.check(
        picked && !target.is_empty() && got == target,
        &format!("Shift+F10 opens the menu of the selection, not of the icon under the mouse ({got:?} vs {target:?})"),
    );
    chord(&[VK_ESCAPE]);
}

fn tab_during_gap_drag(t: &mut Run, h: HWND) {
    line(t, h);
    point(cell(h, 0));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(cell(h, 0), cell(h, 2));
    chord(&[VK_CONTROL, VK_TAB]);
    sleep(500);
    support::press(false);
    sleep(800);
    let other: Vec<String> =
        t.fence(1)["tabs"][1]["order"].as_array().map_or(vec![], |a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect());
    t.check(
        !other.iter().any(|n| n.starts_with('|')),
        &format!("switching tabs during a separator drag leaves the other tab alone ({other:?})"),
    );
    click(tab(h, 0));
    sleep(800);
}

fn bin_after_reorder(t: &mut Run, h: HWND) {
    sleep(500);
    let at_one = copied(h, cell(h, 1)).is_empty();
    t.check(at_one, "the Recycle Bin is second in its fence");
    point(cell(h, 3));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(cell(h, 3), cell(h, 0));
    sleep(500);
    support::glide(cell(h, 0), cell(h, 2));
    sleep(400);
    shot("bin_live_over");
    support::press(false);
    sleep(800);
    shot("bin_live_dropped");
    let _ = support::answer(t.pid, &[VK_RETURN]);
    t.check(
        at_one && wait(5, || !t.dir(2).join("r3.txt").exists()),
        "an icon dropped on the Recycle Bin where the live reorder shows it is deleted",
    );
    sleep(800);
}

fn bare_filter(t: &mut Run, h: HWND) {
    let r = rect(h);
    click((r.right - scale(20), r.bottom - scale(20)));
    sleep(600);
    let bar = scale(support::bar_h());
    let band = RECT { left: r.left, top: r.top, right: r.right, bottom: r.top + bar };
    let below = RECT { left: r.left, top: r.top + bar + scale(4), right: r.right, bottom: r.top + 2 * bar };
    let (before, under) = (support::grab(&band).2, support::grab(&below).2);
    chord(&[VK_CONTROL, VK_F]);
    sleep(600);
    let after = support::grab(&band).2;
    t.check(before != after, "Ctrl+F on a fence without a title area shows the search field");
    t.check(support::grab(&below).2 != under, "the search field pushes the icons down instead of covering the first row");
    chord(&[VK_ESCAPE]);
    sleep(300);
}

fn note_toolbar(t: &mut Run, h: HWND) {
    let r = rect(h);
    let bar = scale(support::bar_h());
    click((r.left + scale(30), r.top + bar + scale(22)));
    sleep(800);
    shot("note_editing");
    right_click((r.right - scale(14), r.top + bar + scale(14)));
    let open = menu::open();
    let entries = menu::entries();
    menu::close();
    chord(&[VK_ESCAPE]);
    let columns = ["Date modified", "Type", "Size"].iter().any(|c| entries.iter().any(|e| e.replace('&', "").starts_with(c)));
    t.check(open && !columns, &format!("a right click on the note toolbar opens the fence menu, not the column menu ({entries:?})"));
}

fn resize_tab(t: &mut Run, h: HWND) {
    let r = rect(h);
    let head = r.top + scale(support::bar_h()) + scale(4) + scale(13);
    let edge = r.right - scale(76 + 120);
    focus(h);
    point((edge, head));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide((edge, head), (edge - scale(30), head));
    chord(&[VK_CONTROL, VK_TAB]);
    sleep(400);
    support::glide((edge - scale(30), head), (edge - scale(60), head));
    support::press(false);
    sleep(800);
    let other = t.fence(7)["tabs"][1]["columns"].clone();
    t.check(other.is_null(), &format!("switching tabs while resizing a column leaves the other tab's columns alone ({other})"));
    let changed = !t.fence(7)["tabs"][0]["columns"].is_null();
    focus(h);
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(3, || t.fence(7)["tabs"][0]["columns"].is_null());
    t.check(changed && undone, &format!("a column resize cut short by a tab switch is saved and undone by Ctrl+Z (changed {changed})"));
}

fn note_sys(t: &mut Run, f: &Fences) {
    let bin = (0..4).find(|i| copied(f.bin, cell(f.bin, *i)).is_empty());
    let Some(i) = bin else { return t.check(false, "the Recycle Bin is found (setup)") };
    let r = rect(f.note);
    support::drag(cell(f.bin, i), ((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    sleep(1500);
    let held = |id: u64| t.fence(id)["tabs"][0]["system"].to_string().contains("RecycleBin");
    t.check(held(2) && !held(4), "a system icon dropped on a note tab stays where it was");
}

fn ctrl_band(t: &mut Run, h: HWND) {
    click(cell(h, 0));
    let r = rect(h);
    let (x, top) = cell(h, 2);
    support::hold(VK_CONTROL, true);
    support::drag((x + scale(20), r.bottom - scale(20)), (x - scale(10), top));
    support::hold(VK_CONTROL, false);
    sleep(300);
    focus(h);
    clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    sleep(300);
    let mut got = clip::names();
    got.sort();
    t.check(got == ["a1.txt", "a3.txt"], &format!("Ctrl + rubber band adds to the selection ({got:?})"));
}

fn bare_rename(t: &mut Run, h: HWND) {
    let r = rect(h);
    let band = RECT { left: r.left, top: r.top, right: r.right, bottom: r.top + scale(support::bar_h()) };
    click(cell(h, 0));
    focus(h);
    point((r.right + scale(50), r.top + scale(60)));
    sleep(900);
    let (w, _, before) = support::grab(&band);
    chord(&[VK_F2]);
    let boxed = wait(3, || !support::windows(t.pid, "Edit").is_empty());
    sleep(600);
    let after = support::grab(&band).2;
    chord(&[VK_ESCAPE]);
    let line = w as usize * 4;
    let rows: Vec<usize> = before.chunks(line).zip(after.chunks(line)).enumerate().filter(|(_, (a, b))| a != b).map(|(y, _)| y).collect();
    t.check(
        boxed && rows.is_empty(),
        &format!(
            "renaming an icon in a fence without a title area does not draw the bar over the first row (box {boxed}, {} rows changed, {:?})",
            rows.len(),
            rows.first().zip(rows.last())
        ),
    );
}

fn browse_in(h: HWND) -> bool {
    let r = rect(h);
    point((r.right - scale(30), r.bottom - scale(30)));
    focus(h);
    chord(&[VK_CONTROL, VK_F]);
    sleep(300);
    type_text("Sub");
    sleep(500);
    chord(&[VK_RETURN]);
    wait(3, || {
        clip::clear();
        focus(h);
        chord(&[VK_CONTROL, VK_A]);
        chord(&[VK_CONTROL, VK_C]);
        sleep(200);
        clip::names() == ["inside.txt"]
    })
}

fn browse_open(t: &mut Run, h: HWND) {
    let inside = browse_in(h);
    let r = rect(h);
    right_click((r.left + (r.right - r.left) / 4, r.top + scale(support::bar_h()) / 2));
    let picked = menu::open() && menu::pick(&["Show the fence in File Explorer"]);
    let opened = support::poll(5, || support::explorer("Sub")).is_some();
    t.check(inside && picked && opened, &format!("Open folder in a folder opened inside the fence opens that folder (inside {inside})"));
    if let Some(w) = support::explorer("Sub") {
        support::close(w);
    }
}

fn browse_sort(t: &mut Run, h: HWND) {
    let inside = browse_in(h);
    let before = t.fence(7)["tabs"][0].clone();
    let r = rect(h);
    let head = r.top + scale(support::bar_h()) + scale(4) + scale(13);
    click((r.left + scale(60), head));
    sleep(800);
    let after = t.fence(7)["tabs"][0].clone();
    t.check(
        inside && before["sort"] == after["sort"] && before["desc"] == after["desc"],
        &format!("a header click in a folder opened inside the fence leaves the tab's own sort ({} {})", after["sort"], after["desc"]),
    );
}

fn rename_reopen(t: &mut Run, h: HWND) {
    click(cell(h, 1));
    focus(h);
    chord(&[VK_F2]);
    sleep(500);
    chord(&[VK_CONTROL, VK_A]);
    type_text("kept.txt");
    support::explorer_restarted(t.pid);
    t.check(wait(5, || t.dir(1).join("kept.txt").exists()), "a name typed when Explorer restarts is kept");
}

fn shells() -> Vec<String> {
    let out = std::process::Command::new("tasklist").args(["/fi", "imagename eq powershell.exe", "/fo", "csv", "/nh"]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    text.lines().filter(|l| l.contains("powershell")).filter_map(|l| l.split(',').nth(1).map(|p| p.trim_matches('"').to_string())).collect()
}

fn shift_pin(t: &mut Run, h: HWND) {
    let sub = (0..3).find(|i| copied(h, cell(h, *i)) == ["Sub"]);
    let Some(i) = sub else { return t.check(false, "the Sub folder is found (setup)") };
    support::hold(VK_SHIFT, true);
    right_click(cell(h, i));
    support::hold(VK_SHIFT, false);
    let open = menu::open();
    let entry = menu::entries().into_iter().find(|e| e.replace('&', "").contains("PowerShell"));
    let Some(entry) = entry.filter(|_| open) else {
        let all = menu::entries();
        menu::close();
        return t.check(false, &format!("the Shift menu of a folder offers PowerShell (setup: {all:?})"));
    };
    let pinned = menu::right_pick(&entry) && menu::pick(&["Pin to the short menu"]);
    let label = entry.replace('&', "");
    let saved = wait(3, || support::saved(&t.data)["short"]["pins"].to_string().contains("PowerShell"));
    let before = shells();
    right_click(cell(h, i));
    let ran = menu::open() && menu::pick(&[label.as_str()]);
    let started = wait(8, || shells().len() > before.len());
    let quiet = support::dialog_text(t.pid).is_empty();
    t.check(
        pinned && saved && ran && started && quiet,
        &format!("a command pinned from the Shift menu runs from the short menu ({label}, started {started})"),
    );
    for pid in shells().into_iter().filter(|p| !before.contains(p)) {
        let _ = std::process::Command::new("taskkill").args(["/f", "/pid", &pid]).output();
    }
    let _ = support::answer(t.pid, &[VK_RETURN]);
}

fn portal_parts(t: &mut Run) {
    let portal = t.data.parent().unwrap().join("portal");
    t.check(wait(3, || !portal.join("p.txt.rdi.part").exists()), "an interrupted copy left in a portal folder is removed at start");
}

fn bin(t: &mut Run, h: HWND) {
    sleep(500);
    let (file, sys) = if copied(h, cell(h, 0)) == ["r1.txt"] { (0, 1) } else { (1, 0) };
    support::drag(cell(h, file), cell(h, sys));
    sleep(800);
    shot("bin_dropped");
    let _ = support::answer(t.pid, &[VK_RETURN]);
    t.check(wait(5, || !t.dir(2).join("r1.txt").exists()), "an icon dropped on the Recycle Bin of its own fence is deleted");
}

fn peek_notice(t: &mut Run, h: HWND) {
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F11]);
    let peeking = wait(3, || !windows(t.pid, "RustDesktopIcons.Overlay").is_empty());
    right_click(cell(h, 1));
    shot("peek_menu");
    let picked = menu::open() && menu::pick(&["Nope"]);
    let ended = wait(3, || windows(t.pid, "RustDesktopIcons.Overlay").is_empty());
    shot("peek_notice");
    let answered = support::answer(t.pid, &[VK_RETURN]);
    t.check(peeking && picked && ended && answered, &format!("a notice shown while peeking ends the peek (peek {peeking}, ended {ended})"));
    sleep(500);
}

fn customize(t: &mut Run, h: HWND) {
    let r = rect(h);
    let spot = (r.right - scale(20), r.bottom - scale(20));
    right_click(spot);
    let opened = menu::open() && menu::pick(&["Customize…"]);
    let window = wait(3, || !windows(t.pid, "RustDesktopIcons.Settings").is_empty());
    shot("customize_open");
    right_click(spot);
    shot("customize_menu");
    let deleted = menu::open() && menu::pick(&["Delete fence"]);
    let _ = support::answer(t.pid, &[VK_RETURN]);
    let gone = wait(5, || support::fences(t.pid).len() == 4);
    let closed = wait(3, || windows(t.pid, "RustDesktopIcons.Settings").is_empty());
    t.check(opened && window && deleted && gone && closed, "Customize of a fence closes when that fence is deleted");
}

fn crash(t: &mut Run) {
    let root = env::temp_dir().join(format!("rdi-audit-crash-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(&data).unwrap();
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"),
        "hide_key": {"mods": 7, "vk": 120}, "fences": []});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_CRASH_MS", "8000")], &[]);
    let lv = support::desk::listview();
    let visible = || unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(lv) }.as_bool();
    sleep(3000);
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F9]);
    let hidden = wait(3, || !visible());
    let died = wait(15, || child.try_wait().is_ok_and(|s| s.is_some()));
    let back = wait(3, visible);
    t.check(hidden && died && back, &format!("a crash during Hide all shows the desktop icons again (hidden {hidden}, crashed {died})"));
    if !back {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::ShowWindow(lv, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNA) };
    }
    let _ = child.kill();
    let _ = fs::remove_dir_all(&root);
}

fn stack(t: &mut Run) {
    let tag = std::process::id();
    let root = env::temp_dir().join(format!("rdi-audit-stack-{tag}"));
    let data = root.join("RustDesktopIcons");
    let dir = data.join("fences").join("1");
    fs::create_dir_all(&dir).unwrap();
    let names: Vec<String> = (1..=3).map(|i| format!("stack-{tag}-{i}.rdie2e")).collect();
    names.iter().for_each(|n| fs::write(dir.join(n), "x").unwrap());
    let w = work();
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "keep_on_desktop": true,
        "faces": [{"path": dir.join(&names[0]), "file": "C:\\Windows\\System32\\shell32.dll", "index": 3}],
        "fences": [{"id": 1, "x": w.left + scale(200), "y": w.top + scale(200), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Stack"}]}]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let desk = support::desk::desktop();
    let flags = support::desk::flags();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_NO_HOOK", "1")], &[]);
    support::desk::follow(child.id());
    let moved = wait(15, || names.iter().all(|n| desk.join(n).exists()));
    let face = || support::saved(&data)["faces"][0]["path"].as_str().map(String::from).unwrap_or_default();
    t.check(
        moved && wait(5, || face().ends_with(&format!("Desktop\\{}", names[0]))),
        &format!("a custom icon follows its file to the desktop ({})", face()),
    );
    let at = |n: &str| support::desk::positions().into_iter().find(|(p, _)| p.ends_with(n)).map(|(_, pt)| (pt.x, pt.y));
    let stacked = wait(10, || {
        support::desk::cover().is_some() && names.iter().filter_map(|n| at(n)).collect::<std::collections::HashSet<_>>().len() == 1
    });
    shot("stacked");
    println!("      stack: cover {:?}, spots {:?}", support::desk::cover(), names.iter().map(|n| at(n)).collect::<Vec<_>>());
    let fence = windows(child.id(), "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    let r = rect(fence);
    right_click((r.right - scale(20), r.bottom - scale(20)));
    let picked = menu::open() && menu::pick(&["Lock position"]);
    let locked = || support::saved(&data)["fences"][0]["locked"] == true;
    let renamed = format!("stack-{tag}-renamed.rdie2e");
    let _ = fs::rename(desk.join(&names[1]), desk.join(&renamed));
    let pins = || support::saved(&data)["fences"][0]["tabs"][0]["pins"].to_string();
    let followed = wait(15, || pins().contains(&renamed));
    sleep(5000);
    let _ = unsafe { SetForegroundWindow(fence) };
    sleep(300);
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(3, || !locked());
    t.check(
        picked && followed && undone,
        &format!("Ctrl+Z after a pin followed a rename undoes the user's last action (followed {followed}, undone {undone})"),
    );
    let _ = fs::rename(desk.join(&renamed), desk.join(&names[1]));
    sleep(3000);
    quit(&mut child);
    sleep(1500);
    let restored = support::desk::flags() == flags && support::saved(&data)["desk_flags"].is_null() && support::desk::cover().is_none();
    println!("      after quit: spots {:?}", names.iter().map(|n| at(n)).collect::<Vec<_>>());
    t.check(
        stacked && restored,
        &format!("quitting puts the desktop back as it was before the stack (stacked {stacked}, restored {restored})"),
    );
    names.iter().for_each(|n| _ = fs::remove_file(desk.join(n)));
    let _ = fs::remove_dir_all(&root);
}

fn separate(tag: &str, cfg: Value, files: &[(u64, &str)]) -> (PathBuf, PathBuf) {
    let root = env::temp_dir().join(format!("rdi-audit-{tag}-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    for (tab, name) in files {
        let dir = data.join("fences").join(tab.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), "x").unwrap();
    }
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    (root, data)
}

fn base(fences: Value) -> Value {
    json!({"lang": "en", "auto_update": false, "version": env!("CARGO_PKG_VERSION"), "peek_key": null, "search_key": null, "fences": fences})
}

fn cut_paste(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("cut-{tag}.rdie2e");
    let w = work();
    let mut cfg = base(
        json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Cut"}]}]),
    );
    cfg["auto_sort"] = json!(true);
    cfg["name_rules"] = json!([{"pattern": "cut-*", "fence": 1, "tab": 1}]);
    let (root, data) = separate("cut", cfg, &[(1, &name)]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let desk = support::desk::desktop();
    let fence = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(fence);
    click((r.left + scale(56), r.top + scale(support::bar_h()) + scale(36)));
    focus(fence);
    chord(&[VK_CONTROL, VK_X]);
    sleep(400);
    let other = desk.join(format!("other-{tag}.rdie2e"));
    let _ = fs::write(&other, "x");
    sleep(5000);
    let spot = support::free_desktop_spot(&[r]);
    if let Some(s) = spot {
        click(s);
        sleep(500);
        chord(&[VK_CONTROL, VK_V]);
    }
    let pasted = wait(10, || desk.join(&name).exists());
    let _ = fs::remove_file(&other);
    sleep(15000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("1").join(&name).exists();
    t.check(
        spot.is_some() && pasted && stayed,
        &format!("a file cut from a fence and pasted on the desktop stays there (pasted {pasted})"),
    );
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn aged_face(t: &mut Run) {
    let w = work();
    let cfg = base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240,
        "tabs": [{"id": 1, "title": "New", "expire": {"days": 30, "fence": 1, "tab": 2}}, {"id": 2, "title": "Old"}]}]));
    let (root, data) = separate("aged", cfg, &[(1, "old.txt")]);
    let old = data.join("fences").join("1").join("old.txt");
    let past = std::time::SystemTime::now() - Duration::from_secs(40 * 86_400);
    fs::File::options().write(true).open(&old).unwrap().set_times(fs::FileTimes::new().set_modified(past)).unwrap();
    let mut c = support::saved(&data);
    c["faces"] = json!([{"path": old, "file": "C:\\Windows\\System32\\shell32.dll", "index": 3}]);
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&c).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_AGE_MS", "3000")], &[]);
    let moved = wait(20, || data.join("fences").join("2").join("old.txt").exists());
    let face = || support::saved(&data)["faces"][0]["path"].as_str().map(String::from).unwrap_or_default();
    let follows = wait(5, || face().ends_with("fences\\2\\old.txt"));
    t.check(moved && follows, &format!("a custom icon follows a file an age rule moved ({})", face()));
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn public_off(t: &mut Run) {
    let public = PathBuf::from(r"C:\Users\Public\Desktop");
    let name = format!("pub-{}.rdie2e", std::process::id());
    let file = public.join(&name);
    if fs::write(&file, "x").is_err() {
        return t.check(false, "the Public desktop is writable (setup)");
    }
    let w = work();
    let cfg = base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240,
        "tabs": [{"id": 1, "title": "Pub", "pins": [{"path": file, "id": 0}]}]}]));
    let (root, data) = separate("public", cfg, &[]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1")], &[]);
    let unpinned = wait(15, || support::saved(&data)["fences"][0]["tabs"][0]["pins"].as_array().is_none_or(|a| a.is_empty()));
    sleep(1000);
    t.check(unpinned && file.exists(), "turning keep mode off unpins Public desktop items and leaves them for every user");
    quit(&mut child);
    let _ = fs::remove_file(&file);
    let _ = fs::remove_dir_all(&root);
}

fn public_game(t: &mut Run) {
    let tag = std::process::id();
    let public = PathBuf::from(r"C:\Users\Public\Desktop");
    let exe_dir = env::temp_dir().join(format!("rdi-pg-{tag}"));
    fs::create_dir_all(&exe_dir).unwrap();
    let exe = exe_dir.join("pg.exe");
    fs::write(&exe, "x").unwrap();
    let link = public.join(format!("pg-{tag}.rdie2e.lnk"));
    let w = work();
    let mut cfg = base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240,
        "tabs": [{"id": 1, "title": "Games", "kinds": ["Games"]}]}]));
    cfg["keep_on_desktop"] = json!(true);
    cfg["auto_sort"] = json!(true);
    cfg["settings_key"] = json!({"mods": 7, "vk": 121});
    let (root, data) = separate("pubgame", cfg, &[]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_AGE_MS", "4000")], &[]);
    sleep(3000);
    support::shortcut(&exe, &link);
    let past = std::time::SystemTime::now() - Duration::from_secs(120);
    let _ = fs::File::options().write(true).open(&link).and_then(|f| {
        use std::os::windows::fs::FileTimesExt;
        f.set_times(fs::FileTimes::new().set_modified(past).set_created(past))
    });
    sleep(6000);
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F10]);
    let off = support::settings::set(child.id(), &data, ("Desktop", "Keep files on the desktop (visible in Explorer)"), None);
    sleep(500);
    let _ = support::answer(child.id(), &[VK_RETURN]);
    let keep_off = wait(10, || support::saved(&data)["keep_on_desktop"] == json!(false));
    let key = format!(r"HKCU\System\GameConfigStore\Children\rdie2e-{tag}");
    let reg = std::process::Command::new("reg")
        .args(["add", &key, "/v", "MatchedExeFullPath", "/t", "REG_SZ", "/d"])
        .arg(&exe)
        .arg("/f")
        .status();
    sleep(12000);
    t.check(
        link.exists() && off && keep_off && reg.is_ok_and(|s| s.success()),
        &format!("a Public shortcut that becomes a game is left on the Public desktop once keep mode is off (keep off {keep_off}, still there {})", link.exists()),
    );
    quit(&mut child);
    let _ = std::process::Command::new("reg").args(["delete", &key, "/f"]).status();
    let _ = fs::remove_file(&link);
    for d in [root.clone(), exe_dir] {
        let _ = fs::remove_dir_all(d);
    }
}

fn run(name: &str) -> bool {
    let only: Vec<String> = env::args().skip_while(|a| a != "--only").skip(1).collect();
    only.is_empty() || only.iter().any(|o| o == name)
}

type Check = fn(&mut Run, &Fences);

struct Fences {
    tabs: HWND,
    bin: HWND,
    bare: HWND,
    note: HWND,
    details: HWND,
}

const IN_FENCES: [(&str, Check); 26] = [
    ("portal", |t, _| portal_parts(t)),
    ("tabs", |t, f| across_tabs(t, f.tabs)),
    ("sep_undo", |t, f| sep_undo(t, f.tabs)),
    ("sep_escape", |t, f| sep_escape(t, f.tabs)),
    ("sep_tab", |t, f| tab_during_gap_drag(t, f.tabs)),
    ("rename", |t, f| rename(t, f.tabs)),
    ("altgr", |t, f| altgr(t, f.tabs)),
    ("f10", |t, f| keyboard_menu(t, f.tabs)),
    ("peek", |t, f| peek_notice(t, f.tabs)),
    ("bare", |t, f| bare_filter(t, f.bare)),
    ("shift_pin", |t, f| shift_pin(t, f.bare)),
    ("resize_tab", |t, f| resize_tab(t, f.details)),
    ("note", |t, f| note_toolbar(t, f.note)),
    ("bin_live", |t, f| bin_after_reorder(t, f.bin)),
    ("bin", |t, f| bin(t, f.bin)),
    ("customize", |t, f| customize(t, f.bin)),
    ("note_sys", note_sys),
    ("ctrl_band", |t, f| ctrl_band(t, f.tabs)),
    ("bare_rename", |t, f| bare_rename(t, f.bare)),
    ("browse_open", |t, f| browse_open(t, f.details)),
    ("browse_sort", |t, f| browse_sort(t, f.details)),
    ("rename_reopen", |t, f| rename_reopen(t, f.tabs)),
    ("peek_filter", |t, f| peek_filter(t, f.tabs)),
    ("search_browse", |t, f| search_browse(t, f.details)),
    ("explorer_move", |t, f| explorer_move(t, f.bare)),
    ("drag_bar_browse", drag_bar_browse),
];

fn one_fence(tag: &str, extra: Value, files: &[&str]) -> (PathBuf, PathBuf) {
    let w = work();
    let mut f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false,
        "tabs": [{"id": 1, "title": "One"}]});
    f.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
    let names: Vec<(u64, &str)> = files.iter().map(|n| (1, *n)).collect();
    separate(tag, base(json!([f])), &names)
}

fn clip_exit(t: &mut Run) {
    let (root, _) = one_fence("clip", json!({}), &["keep-me.txt"]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let copied = copied(h, cell(h, 0)) == ["keep-me.txt"];
    quit(&mut child);
    sleep(800);
    t.check(copied && clip::names() == ["keep-me.txt"], "files copied in a fence can still be pasted after the app quits");
    let _ = fs::remove_dir_all(&root);
}

fn unc_portal(t: &mut Run) {
    let (root, data) = one_fence("unc", json!({"tabs": [{"id": 1, "title": "NAS", "portal": r"\\10.255.255.1\share"}]}), &[]);
    let started = std::time::Instant::now();
    let mut child = app(&root, &[], &[]);
    let shown = wait(30, || !support::fences(child.id()).is_empty());
    let first = started.elapsed().as_secs();
    let tray = support::poll(5, || support::trays(child.id()).first().copied()).unwrap_or_default();
    let mut stalls = 0;
    for _ in 0..25 {
        let mut out = 0usize;
        let ok = unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageTimeoutW(
                tray,
                windows::Win32::UI::WindowsAndMessaging::WM_NULL,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
                windows::Win32::UI::WindowsAndMessaging::SMTO_ABORTIFHUNG,
                1500,
                Some(&mut out),
            )
        };
        stalls += usize::from(ok.0 == 0);
        sleep(1000);
    }
    t.check(
        shown && stalls == 0,
        &format!("an offline network portal does not freeze the app (shown after {first} s, {stalls} stalls in 25 s)"),
    );
    quit(&mut child);
    let _ = data;
    let _ = fs::remove_dir_all(&root);
}

fn quit_migration(t: &mut Run) {
    let tag = std::process::id();
    let names: Vec<String> = (0..400).map(|i| format!("mig-{tag}-{i}.rdie2e")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (root, data) = one_fence("mig", json!({}), &refs);
    let mut c = support::saved(&data);
    c["keep_on_desktop"] = json!(true);
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&c).unwrap()).unwrap();
    let desk = support::desk::desktop();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1")], &[]);
    let started = wait(10, || names.iter().any(|n| desk.join(n).exists()));
    if let Some(tray) = support::trays(child.id()).first() {
        support::close(*tray);
    }
    let _ = wait(40, || child.try_wait().is_ok_and(|s| s.is_some()));
    let _ = child.kill();
    let on_desk: Vec<&String> = names.iter().filter(|n| desk.join(n).exists()).collect();
    let pins = support::saved(&data)["fences"][0]["tabs"][0]["pins"].to_string();
    let lost = on_desk.iter().filter(|n| !pins.contains(n.as_str())).count();
    t.check(
        started && !on_desk.is_empty() && lost == 0,
        &format!("quitting during the keep-mode move pins every file already moved ({lost} of {} lost)", on_desk.len()),
    );
    names.iter().for_each(|n| _ = fs::remove_file(desk.join(n)));
    let _ = fs::remove_dir_all(&root);
}

fn move_drag(t: &mut Run) {
    let (root, data) = one_fence("move", json!({"rolled": true}), &["m1.txt", "m2.txt"]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(h);
    let bar = ((r.left + r.right) / 2, r.top + scale(support::bar_h()) / 2);
    let x0 = support::fence_cfg(&data, 1)["x"].as_i64().unwrap_or(0);
    point((bar.0, bar.1 - scale(60)));
    sleep(300);
    point(bar);
    sleep(60);
    support::press(true);
    support::glide(bar, (bar.0 + scale(200), bar.1));
    sleep(400);
    support::press(false);
    let x = || support::fence_cfg(&data, 1)["x"].as_i64().unwrap_or(0);
    let moved = wait(3, || (x() - x0 - scale(200) as i64).abs() <= scale(20) as i64);
    t.check(moved, &format!("a fence dragged while it unrolls ends where it was dropped ({} -> {})", x0, x()));
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn dup_desktop(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("dup-{tag}.rdie2e");
    let desk = support::desk::desktop();
    let _ = fs::write(desk.join(&name), "old");
    let root = env::temp_dir().join(format!("rdi-audit-dup-{tag}"));
    let (data, portal) = (root.join("RustDesktopIcons"), root.join("portal"));
    fs::create_dir_all(&portal).unwrap();
    fs::write(portal.join(&name), "new").unwrap();
    let w = work();
    let f = json!({"id": 1, "x": w.left, "y": w.top, "w": scale(500), "h": scale(600), "auto_height": false,
        "tabs": [{"id": 1, "title": "Over", "portal": portal}]});
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&base(json!([f]))).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    support::desk::follow(child.id());
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(2000);
    right_click(cell(h, 0));
    let picked = menu::open() && menu::pick(&["Move to", "Desktop"]);
    let second = format!("dup-{tag} (2).rdie2e");
    let moved = wait(5, || desk.join(&second).exists());
    sleep(6000);
    let r = rect(h);
    let spot = support::desk::positions().into_iter().find(|(p, _)| p.ends_with(&second)).map(|(_, pt)| support::desk::screen(pt));
    let under = spot.is_some_and(|(x, y)| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
    t.check(
        picked && moved && spot.is_some() && !under,
        &format!("Move to > Desktop uncovers the file it moved, not its namesake ({spot:?})"),
    );
    quit(&mut child);
    for n in [&name, &second] {
        let _ = fs::remove_file(desk.join(n));
    }
    let _ = fs::remove_dir_all(&root);
}

fn peek_filter(t: &mut Run, h: HWND) {
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F11]);
    let peeking = wait(3, || !windows(t.pid, "RustDesktopIcons.Overlay").is_empty());
    focus(h);
    chord(&[VK_CONTROL, VK_F]);
    sleep(300);
    type_text("a1");
    sleep(800);
    let search = !windows(t.pid, "RustDesktopIcons.Search").is_empty();
    chord(&[VK_ESCAPE]);
    sleep(500);
    let still = !windows(t.pid, "RustDesktopIcons.Overlay").is_empty();
    t.check(
        peeking && !search && still,
        &format!("typing in a fence's filter while peeking filters the fence (search opened {search}, peek kept {still})"),
    );
    chord(&[VK_ESCAPE]);
}

fn private(tag: &str, reveal: &str) -> (PathBuf, PathBuf, PathBuf) {
    let w = work();
    let f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false,
        "tabs": [{"id": 1, "title": "Private"}]});
    let mut cfg = base(json!([f]));
    cfg["privacy"] = json!({"on": true, "names": true, "icons": true, "reveal": reveal});
    cfg["peek_key"] = json!({"mods": 7, "vk": 122});
    let names = ["secret-report.txt", "salary-2026.txt", "medical.txt"];
    let (root, data) = separate(tag, cfg, &names.map(|n| (1u64, n)));
    let dumps = root.join("dumps");
    fs::create_dir_all(&dumps).unwrap();
    (root, data, dumps)
}

fn ink(dumps: &std::path::Path) -> usize {
    let d = support::poll(3, || support::dump::dump(dumps, 1)).unwrap_or_default();
    let body = (scale(8), scale(support::bar_h()) + scale(4), d.0 - scale(8), d.1 - scale(8));
    support::dump::edges(&d, body)
}

fn privacy_peek(t: &mut Run) {
    let (root, _, dumps) = private("ppeek", "Hover");
    let mut child = app(&root, &[("RDI_DUMP", dumps.to_str().unwrap())], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(h);
    let (inside, away) = ((r.right - scale(20), r.bottom - scale(20)), (r.right + scale(200), r.bottom + scale(150)));
    point(away);
    sleep(800);
    let masked = ink(&dumps);
    point(inside);
    sleep(800);
    let shown = ink(&dumps);
    point(away);
    sleep(800);
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F11]);
    sleep(600);
    point(inside);
    sleep(500);
    point(away);
    sleep(500);
    chord(&[VK_ESCAPE]);
    sleep(1200);
    let after = ink(&dumps);
    t.check(
        shown > masked * 2 && after * 3 < shown * 2,
        &format!("names are masked again once a peek ends ({after} edges, {masked} masked, {shown} shown)"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn privacy_menu(t: &mut Run) {
    let (root, _, dumps) = private("pmenu", "Desktop");
    let mut child = app(&root, &[("RDI_DUMP", dumps.to_str().unwrap())], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(h);
    let spot = support::free_desktop_spot(&[r]);
    if let Some(s) = spot {
        click(s);
    }
    sleep(1000);
    let shown = ink(&dumps);
    right_click((r.right - scale(20), r.bottom - scale(20)));
    let open = menu::open();
    sleep(500);
    chord(&[VK_ESCAPE]);
    sleep(1200);
    let after = ink(&dumps);
    t.check(
        spot.is_some() && open && after * 3 > shown * 2,
        &format!("a menu of the app does not mask the names while the desktop is in use ({after} edges, {shown} shown)"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn private_rename(t: &mut Run) {
    let (root, _, _) = private("prename", "Never");
    let mut child = app(&root, &[], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    click(cell(h, 0));
    focus(h);
    sleep(300);
    chord(&[VK_F2]);
    let shown = wait(2, || !windows(child.id(), "Edit").is_empty());
    chord(&[VK_ESCAPE]);
    t.check(!shown, "F2 on a masked icon opens no rename box showing its real name");
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn pick_hover(t: &mut Run) {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CANCELMODE};
    let w = work();
    let cfg = base(json!([{"id": 1, "x": w.left + scale(40), "y": w.top + scale(60), "w": scale(360), "h": scale(240),
        "tabs": [{"id": 1, "title": "Memo", "note": "Hello"}]}]));
    let (root, data) = separate("pickhover", cfg, &[]);
    let mut child = app(&root, &[("RDI_TOP", "1"), ("RDI_PERF", "1")], &[]);
    sleep(2500);
    let memo = rect(windows(child.id(), "RustDesktopIcons.Fence").first().copied().unwrap_or_default());
    click(((memo.left + memo.right) / 2, memo.bottom - scale(30)));
    sleep(500);
    click((memo.left + scale(65), memo.top + scale(86)));
    let pick = support::poll(3, || unsafe { FindWindowW(windows::core::w!("RdiNotePick"), None) }.ok());
    let r = pick.map(rect).unwrap_or_default();
    let row = (r.left + scale(60), r.top + scale(6) + scale(28) * 3 + scale(8));
    let wiggle = |t0: f64| {
        (0..8).for_each(|i| {
            support::point((row.0 + i % 2, row.1 + i % 3));
            sleep(60);
        });
        sleep(400);
        (t0, support::perf::now())
    };
    support::point(row);
    sleep(400);
    let still = wiggle(support::perf::now());
    support::point((r.right - scale(5), r.top + scale(12)));
    sleep(200);
    support::press(true);
    sleep(200);
    if let Some(p) = pick {
        let _ = unsafe { PostMessageW(Some(p), WM_CANCELMODE, Default::default(), Default::default()) };
    }
    sleep(200);
    support::point((r.right + scale(200), r.top + scale(100)));
    support::press(false);
    sleep(300);
    support::point(row);
    sleep(400);
    let lost = wiggle(support::perf::now());
    chord(&[VK_ESCAPE]);
    chord(&[VK_ESCAPE]);
    quit(&mut child);
    let log = support::perf::log(&data);
    let h = pick.map(|p| p.0 as isize);
    let (a, b) = (support::perf::count(&log, "pick", h, still), support::perf::count(&log, "pick", h, lost));
    t.check(pick.is_some() && a == 0, &format!("the font list draws nothing while the mouse stays on one row ({a} renders)"));
    t.check(pick.is_some() && b == 0, &format!("a scrollbar drag cut short (lost capture) stops scrolling the font list ({b} renders)"));
    let _ = fs::remove_dir_all(&root);
}

fn keyboard_fence_menu(t: &mut Run) {
    let w = work();
    let cfg =
        base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false,
        "tabs": [{"id": 1, "title": "Keys"}]}]));
    let (root, _) = separate("keymenu", cfg, &[(1, "k1.txt"), (1, "k2.txt")]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    sleep(2500);
    let h = windows(child.id(), "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    let r = rect(h);
    click(((r.left + r.right) / 2, r.bottom - scale(20)));
    focus(h);
    support::point(cell(h, 0));
    sleep(400);
    chord(&[VK_SHIFT, VK_F10]);
    let open = menu::open();
    let items = menu::entries();
    menu::close();
    t.check(
        open && items.iter().any(|e| e.starts_with("Customize")),
        &format!("Shift+F10 with nothing selected opens the fence menu, whatever icon the mouse is on ({items:?})"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn bare_auto(t: &mut Run) {
    let w = work();
    let f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(340), "h": scale(200), "auto_height": true,
        "borderless": true, "custom": ["Borderless"], "tabs": [{"id": 1, "title": "Bare"}]});
    let names: Vec<String> = (1..=6).map(|i| format!("f{i}.txt")).collect();
    let files: Vec<(u64, &str)> = names.iter().map(|n| (1, n.as_str())).collect();
    let (root, _) = separate("bareauto", base(json!([f])), &files);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let tall = |h: HWND| rect(h).bottom - rect(h).top;
    let before = tall(h);
    click((rect(h).right - scale(20), rect(h).bottom - scale(10)));
    focus(h);
    chord(&[VK_CONTROL, VK_F]);
    sleep(800);
    let after = tall(h);
    t.check(
        after >= before + scale(support::bar_h()) - scale(4),
        &format!("an auto-height fence without a title area grows by the search field ({before} -> {after})"),
    );
    chord(&[VK_ESCAPE]);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn unc(p: &std::path::Path) -> PathBuf {
    let s = p.to_string_lossy().replacen(':', "$", 1);
    PathBuf::from(format!(r"\\localhost\{s}"))
}

fn browse_remote(t: &mut Run) {
    let tag = std::process::id();
    let root = env::temp_dir().join(format!("rdi-audit-netb-{tag}"));
    let share = root.join("net");
    fs::create_dir_all(&share).unwrap();
    fs::write(share.join("first.txt"), "x").unwrap();
    let reachable = fs::read_dir(unc(&share)).is_ok();
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(data.join("fences").join("1")).unwrap();
    support::shortcut(&unc(&share), &data.join("fences").join("1").join("Net.lnk"));
    let w = work();
    let f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false,
        "browse": true, "custom": ["Browse"], "tabs": [{"id": 1, "title": "Net"}]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&base(json!([f]))).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    focus(h);
    click(cell(h, 0));
    focus(h);
    chord(&[VK_RETURN]);
    let names = |h: HWND| {
        focus(h);
        clip::clear();
        chord(&[VK_CONTROL, VK_A]);
        chord(&[VK_CONTROL, VK_C]);
        sleep(300);
        clip::names()
    };
    let inside = wait(5, || names(h) == ["first.txt"]);
    fs::write(share.join("second.txt"), "x").unwrap();
    let seen = wait(40, || names(h).len() == 2);
    t.check(
        reachable && inside && seen,
        &format!("a network folder opened inside a fence shows new files (reachable {reachable}, inside {inside})"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn reveal_filter(t: &mut Run) {
    let w = work();
    let f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(340), "h": scale(200), "auto_height": true,
        "borderless": true, "custom": ["Borderless"], "tabs": [{"id": 1, "title": "Bare"}]});
    let names: Vec<String> = (1..=6).map(|i| format!("f{i}.txt")).collect();
    let files: Vec<(u64, &str)> = names.iter().map(|n| (1, n.as_str())).collect();
    let (root, _) = separate("revealf", base(json!([f])), &files);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let tall = |h: HWND| rect(h).bottom - rect(h).top;
    let before = tall(h);
    let r = rect(h);
    point(((r.left + r.right) / 2, r.top + scale(2)));
    let out = wait(3, || tall(h) > before);
    let _ = unsafe { SetForegroundWindow(h) };
    chord(&[VK_CONTROL, VK_F]);
    sleep(800);
    point(((r.left + r.right) / 2, r.bottom - scale(20)));
    sleep(800);
    let after = tall(h);
    let bar = scale(support::bar_h());
    t.check(
        out && after <= before + bar + scale(4),
        &format!("the search field of a fence whose bar shows outside takes one bar, not two ({before} -> {after}, bar {bar})"),
    );
    chord(&[VK_ESCAPE]);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn cut_unpasted(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("un-{tag}.rdie2e");
    let w = work();
    let mut cfg =
        base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Un"}]}]));
    cfg["auto_sort"] = json!(true);
    cfg["name_rules"] = json!([{"pattern": "un-*", "fence": 1, "tab": 1}]);
    let (root, data) = separate("unpasted", cfg, &[(1, &name)]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let desk = support::desk::desktop();
    let fence = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(fence);
    click((r.left + scale(56), r.top + scale(support::bar_h()) + scale(36)));
    focus(fence);
    chord(&[VK_CONTROL, VK_X]);
    sleep(1500);
    fs::write(desk.join(&name), "another program saved this one").unwrap();
    let sorted = wait(30, || !desk.join(&name).exists());
    t.check(sorted, "a file cut but never pasted does not stop a new desktop file with its name from being sorted");
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = data;
    let _ = fs::remove_dir_all(&root);
}

fn privacy_settings(t: &mut Run) {
    let (root, data, dumps) = private("pset", "Desktop");
    let mut c = support::saved(&data);
    c["settings_key"] = json!({"mods": 7, "vk": 121});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&c).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_DUMP", dumps.to_str().unwrap())], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let spot = support::free_desktop_spot(&[rect(h)]);
    if let Some(s) = spot {
        click(s);
    }
    sleep(1000);
    let shown = ink(&dumps);
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F10]);
    let open = wait(3, || !windows(child.id(), "RustDesktopIcons.Settings").is_empty());
    sleep(1200);
    let after = ink(&dumps);
    t.check(
        spot.is_some() && open && after * 3 < shown,
        &format!("the Settings window in front keeps the names masked ({after} edges, {shown} shown)"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn sharp(px: &[u8], w: i32) -> usize {
    let at = |i: usize| px.get(i * 4..i * 4 + 3).map_or(0, |c| c.iter().map(|v| *v as i32).sum::<i32>());
    (1..px.len() / 4).filter(|i| (*i as i32) % w != 0 && (at(*i) - at(*i - 1)).abs() > 120).count()
}

fn drag_image(reveal: Option<&str>) -> usize {
    let (root, data, _) = private(&format!("ghost{}", reveal.unwrap_or("off")), reveal.unwrap_or("Never"));
    let mut c = support::saved(&data);
    c["fences"][0]["h"] = json!(scale(420));
    c["privacy"]["on"] = json!(reveal.is_some());
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&c).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let from = cell(h, 0);
    let to = ((rect(h).left + rect(h).right) / 2, rect(h).bottom - scale(90));
    point(from);
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(from, to);
    sleep(600);
    let around = RECT { left: to.0 - scale(70), top: to.1 - scale(70), right: to.0 + scale(70), bottom: to.1 + scale(70) };
    let (w, _, px) = support::grab(&around);
    chord(&[VK_ESCAPE]);
    sleep(300);
    support::press(false);
    sleep(500);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
    sharp(&px, w)
}

fn ghost_private(t: &mut Run) {
    let (plain, hidden) = (drag_image(None), drag_image(Some("Never")));
    t.check(
        plain > 30 && hidden + 100 < plain,
        &format!("the drag image hides names and icons privacy masks ({hidden} edges, {plain} without privacy)"),
    );
}

fn note_masked(t: &mut Run) {
    let w = work();
    let f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(340), "h": scale(220), "auto_height": false,
        "tabs": [{"id": 1, "title": "Note", "note": "hello world"}]});
    let mut cfg = base(json!([f]));
    cfg["privacy"] = json!({"on": true, "names": true, "icons": true, "reveal": "Never"});
    let (root, data) = separate("notemask", cfg, &[]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(h);
    click((r.left + scale(30), r.top + scale(support::bar_h()) + scale(22)));
    sleep(600);
    type_text("zz");
    chord(&[VK_ESCAPE]);
    sleep(2500);
    let text = support::fence_cfg(&data, 1)["tabs"][0]["note"].as_str().unwrap_or_default().to_string();
    t.check(!text.contains("zz"), &format!("a note hidden by privacy cannot be edited blind ({text:?})"));
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn field_tail(t: &mut Run) {
    let w = work();
    let f = json!({"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 120, "h": scale(220), "auto_height": false,
        "tabs": [{"id": 1, "title": "Tiny"}]});
    let (root, _) = separate("fieldtail", base(json!([f])), &[(1, "a.txt")]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    focus(h);
    chord(&[VK_CONTROL, VK_F]);
    sleep(300);
    type_text("abcdefghijklmnopqrstu");
    sleep(600);
    let r = rect(h);
    let band = RECT { left: r.left + scale(30), top: r.top, right: r.right - scale(30), bottom: r.top + scale(support::bar_h()) };
    let before = support::grab(&band).2;
    type_text("W");
    sleep(600);
    let after = support::grab(&band).2;
    t.check(before != after, "the end of a long filter text stays visible while typing");
    chord(&[VK_ESCAPE]);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn search_browse(t: &mut Run, h: HWND) {
    let inside = browse_in(h);
    chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F11]);
    sleep(600);
    focus(h);
    type_text("d1");
    let open = wait(3, || !windows(t.pid, "RustDesktopIcons.Search").is_empty());
    sleep(800);
    let pads = || {
        let out = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh"]).output();
        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default();
        text.lines().filter(|l| l.contains("notepad") || l.contains("openwith")).count()
    };
    let before = pads();
    chord(&[VK_RETURN]);
    let launched = wait(8, || pads() > before);
    t.check(
        inside && open && launched,
        &format!("search finds a tab's files while a folder is open inside its fence (inside {inside}, opened {launched})"),
    );
    for im in ["notepad.exe", "OpenWith.exe"] {
        let _ = std::process::Command::new("taskkill").args(["/f", "/im", im]).output();
    }
}

fn menu_cut(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("mc-{tag}.rdie2e");
    let w = work();
    let mut cfg = base(
        json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Cut"}]}]),
    );
    cfg["auto_sort"] = json!(true);
    cfg["name_rules"] = json!([{"pattern": "mc-*", "fence": 1, "tab": 1}]);
    let (root, data) = separate("menucut", cfg, &[(1, &name)]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let desk = support::desk::desktop();
    let fence = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(fence);
    right_click((r.left + scale(56), r.top + scale(support::bar_h()) + scale(36)));
    let open = menu::open();
    let cut = if menu::entries().iter().any(|e| e.replace('&', "") == "Couper") { "Couper" } else { "Cut" };
    let picked = open && menu::pick(&[cut]);
    sleep(400);
    let spot = support::free_desktop_spot(&[r]);
    if let Some(s) = spot {
        click(s);
        sleep(500);
        chord(&[VK_CONTROL, VK_V]);
    }
    let pasted = wait(10, || desk.join(&name).exists());
    sleep(15000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("1").join(&name).exists();
    t.check(
        picked && pasted && stayed,
        &format!("a file cut with the Windows menu and pasted on the desktop stays there (pasted {pasted})"),
    );
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn new_note_private(t: &mut Run) {
    let mut cfg = base(json!([]));
    cfg["privacy"] = json!({"on": true, "names": true, "icons": true, "reveal": "Never"});
    let (root, data) = separate("newnote", cfg, &[]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    sleep(2000);
    support::tray(child.id(), 0x0205);
    let picked = menu::open() && menu::pick(&["New fence", "Note"]);
    let shown = wait(5, || !windows(child.id(), "RustDesktopIcons.Fence").is_empty());
    sleep(800);
    type_text("typed");
    sleep(3000);
    let notes = support::saved(&data)["fences"].to_string();
    t.check(picked && shown && notes.contains("typed"), "a new note from the tray takes the typed text even with privacy on");
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn explorer_move(t: &mut Run, h: HWND) {
    let find = |name: &str| (0..4).find(|i| copied(h, cell(h, *i)) == [name]);
    right_click(cell(h, 0));
    let added = menu::open() && menu::pick(&["Insert", "Separator"]);
    let line = wait(3, || t.fence(5)["tabs"][0]["order"].to_string().contains("|line|"));
    sleep(800);
    let (file, sub) = (find("s1.txt"), find("Sub"));
    let (Some(file), Some(sub)) = (file, sub) else { return t.check(false, "s1.txt and Sub are found (setup)") };
    support::drag(cell(h, file), cell(h, sub));
    let moved = wait(5, || t.dir(5).join("Sub").join("s1.txt").exists());
    sleep(800);
    focus(h);
    chord(&[VK_CONTROL, VK_Z]);
    sleep(1500);
    let kept = t.fence(5)["tabs"][0]["order"].to_string().contains("|line|");
    t.check(
        added && line && moved && kept,
        &format!("Ctrl+Z after a move File Explorer made does not undo an older action (moved {moved})"),
    );
}

fn drag_bar_browse(t: &mut Run, f: &Fences) {
    let inside = browse_in(f.details);
    let from = cell(f.tabs, 0);
    let r = rect(f.details);
    let bar = (r.left + (r.right - r.left) * 3 / 4, r.top + scale(support::bar_h()) / 2);
    point(from);
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(from, bar);
    sleep(900);
    support::glide(bar, ((r.left + r.right) / 2, r.bottom - scale(20)));
    sleep(300);
    support::press(false);
    let landed = wait(5, || t.dir(7).join("Sub").join("a1.txt").exists());
    support::drag(cell(f.tabs, 0), bar);
    let on_bar = wait(5, || t.dir(7).join("Sub").join("a2.txt").exists());
    t.check(
        inside && on_bar,
        &format!(
            "a file dropped on the bar of a fence showing a folder lands in that folder (in tab 8: {})",
            t.dir(8).join("a2.txt").exists()
        ),
    );
    t.check(
        inside && landed,
        &format!(
            "a file dragged across the bar of a fence showing a folder lands in that folder (in tab 8: {})",
            t.dir(8).join("a1.txt").exists()
        ),
    );
}

fn desk_portal(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("dp-{tag}.rdie2e");
    let desk = support::desk::desktop();
    let w = work();
    let mut cfg = base(json!([
        {"id": 1, "x": w.left + scale(200), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 1, "title": "Desk", "portal": desk}]},
        {"id": 2, "x": w.left + scale(700), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 2, "title": "Inbox", "kinds": ["Other"]}]}
    ]));
    cfg["auto_sort"] = json!(true);
    let (root, data) = separate("deskportal", cfg, &[(2, &name)]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    sleep(2500);
    let fences = windows(child.id(), "RustDesktopIcons.Fence");
    let by = |x: i32| fences.iter().copied().find(|h| (rect(*h).left - x).abs() < scale(40)).unwrap_or_default();
    let (portal, inbox) = (by(w.left + scale(200)), by(w.left + scale(700)));
    let r = rect(portal);
    support::drag(cell(inbox, 0), ((r.left + r.right) / 2, r.bottom - scale(30)));
    let there = wait(5, || desk.join(&name).exists());
    sleep(15000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("2").join(&name).exists();
    t.check(there && stayed, &format!("a file put in a portal tab showing the desktop stays there with auto-sort on (moved {there})"));
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn shell_windows(pid: u32) -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, lp: windows::Win32::Foundation::LPARAM) -> windows::core::BOOL {
        let (pid, out) = unsafe { &mut *(lp.0 as *mut (u32, Vec<HWND>)) };
        let mut p = 0;
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, Some(&mut p)) };
        let shown = unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(h) }.as_bool();
        if p == *pid && shown && !support::class(h).starts_with("RustDesktopIcons") {
            out.push(h);
        }
        true.into()
    }
    let mut st = (pid, Vec::<HWND>::new());
    let _ = unsafe {
        windows::Win32::UI::WindowsAndMessaging::EnumWindows(Some(each), windows::Win32::Foundation::LPARAM(&mut st as *mut _ as isize))
    };
    st.1
}

fn paste_partial(t: &mut Run) {
    let tag = std::process::id();
    let w = work();
    let mut cfg = base(
        json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "tabs": [{"id": 1, "title": "Keep"}]}]),
    );
    cfg["keep_on_desktop"] = json!(true);
    let (root, data) = separate("partial", cfg, &[]);
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let (free, held) = (src.join(format!("pp-{tag}-a.rdie2e")), src.join(format!("pp-{tag}-b.rdie2e")));
    fs::write(&free, "a").unwrap();
    fs::write(&held, "b").unwrap();
    let lock = locked(&held);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(2000);
    clip::set_files(&[free.as_path(), held.as_path()]);
    let r = rect(h);
    click((r.right - scale(20), r.bottom - scale(20)));
    sleep(300);
    chord(&[VK_CONTROL, VK_V]);
    sleep(2500);
    for _ in 0..3 {
        for w in shell_windows(child.id()) {
            let _ = unsafe { SetForegroundWindow(w) };
            sleep(300);
            chord(&[VK_ESCAPE]);
        }
        sleep(1000);
    }
    let desk = support::desk::desktop();
    let copied = desk.join(free.file_name().unwrap());
    let pinned = wait(5, || support::saved(&data)["fences"][0]["tabs"][0]["pins"].to_string().contains(&format!("pp-{tag}-a")));
    t.check(
        copied.exists() && pinned,
        &format!("files a stopped paste already put on the desktop are pinned to the fence (copied {})", copied.exists()),
    );
    let listed = wait(5, || {
        focus(h);
        clip::clear();
        chord(&[VK_CONTROL, VK_A]);
        chord(&[VK_CONTROL, VK_C]);
        sleep(300);
        clip::names().iter().any(|n| n.starts_with(&format!("pp-{tag}-a")))
    });
    t.check(listed, "and the fence shows them right away");
    focus(h);
    chord(&[VK_CONTROL, VK_Z]);
    sleep(1500);
    let still = support::saved(&data)["fences"][0]["tabs"][0]["pins"].to_string().contains(&format!("pp-{tag}-a"));
    t.check(still, "Ctrl+Z after a stopped paste does not unpin files Windows already moved");
    drop(lock);
    quit(&mut child);
    for n in ["a", "b"] {
        let _ = fs::remove_file(desk.join(format!("pp-{tag}-{n}.rdie2e")));
    }
    let _ = fs::remove_dir_all(&root);
}

fn short_cut(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("sc-{tag}.rdie2e");
    let w = work();
    let mut cfg = base(
        json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Short"}]}]),
    );
    cfg["auto_sort"] = json!(true);
    cfg["name_rules"] = json!([{"pattern": "sc-*", "fence": 1, "tab": 1}]);
    cfg["short"] = json!({"on": true, "pins": [{"verb": "cut", "path": ["Pinned cut"]}]});
    let (root, data) = separate("shortcut", cfg, &[(1, &name)]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let desk = support::desk::desktop();
    let fence = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(fence);
    right_click((r.left + scale(56), r.top + scale(support::bar_h()) + scale(36)));
    let picked = menu::open() && menu::pick(&["Pinned cut"]);
    sleep(400);
    if let Some(s) = support::free_desktop_spot(&[r]) {
        click(s);
        sleep(500);
        chord(&[VK_CONTROL, VK_V]);
    }
    let pasted = wait(10, || desk.join(&name).exists());
    sleep(15000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("1").join(&name).exists();
    t.check(
        picked && pasted && stayed,
        &format!("a file cut with a pinned short-menu command and pasted on the desktop stays there (pasted {pasted})"),
    );
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn public_portal(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("pub-{tag}.rdie2e");
    let (desk, public) = (support::desk::desktop(), PathBuf::from(r"C:\Users\Public\Desktop"));
    if fs::write(public.join(&name), "x").is_err() {
        return t.check(false, "the Public desktop is writable (setup)");
    }
    let w = work();
    let mut cfg = base(json!([
        {"id": 1, "x": w.left + scale(200), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 1, "title": "Desk", "portal": desk}]},
        {"id": 2, "x": w.left + scale(700), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 2, "title": "Public", "portal": public}]},
        {"id": 3, "x": w.left + scale(700), "y": w.top + scale(650), "w": scale(300), "h": scale(150), "auto_height": false, "tabs": [{"id": 3, "title": "Inbox", "kinds": ["Other"]}]}
    ]));
    cfg["auto_sort"] = json!(true);
    let (root, data) = separate("pubportal", cfg, &[]);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    sleep(2500);
    let fences = windows(child.id(), "RustDesktopIcons.Fence");
    let by = |x: i32, y: i32| {
        fences.iter().copied().find(|h| (rect(*h).left - x).abs() < scale(40) && (rect(*h).top - y).abs() < scale(60)).unwrap_or_default()
    };
    let (mine, theirs) = (by(w.left + scale(200), w.top + scale(300)), by(w.left + scale(700), w.top + scale(300)));
    let at = (0..6).find(|i| copied(theirs, cell(theirs, *i)) == [name.clone()]);
    let r = rect(mine);
    if let Some(i) = at {
        support::drag(cell(theirs, i), ((r.left + r.right) / 2, r.bottom - scale(30)));
    }
    let moved = wait(5, || desk.join(&name).exists());
    sleep(15000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("3").join(&name).exists();
    t.check(
        at.is_some() && moved && stayed,
        &format!("a Public desktop icon put in a portal on the user's desktop stays there (moved {moved})"),
    );
    quit(&mut child);
    for d in [&desk, &public] {
        let _ = fs::remove_file(d.join(&name));
    }
    let _ = fs::remove_dir_all(&root);
}

fn explorer_desktop(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("ed-{tag}.rdie2e");
    let w = work();
    let mut cfg =
        base(json!([{"id": 1, "x": w.left + scale(60), "y": w.top + scale(300), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Out"}]}]));
    cfg["auto_sort"] = json!(true);
    cfg["name_rules"] = json!([{"pattern": "ed-*", "fence": 1, "tab": 1}]);
    let (root, data) = separate("expdesk", cfg, &[(1, &name)]);
    let desk = support::desk::desktop();
    let before = windows(0, "CabinetWClass");
    let _ = std::process::Command::new("explorer.exe").arg(&desk).spawn();
    let win = support::poll(10, || windows(0, "CabinetWClass").into_iter().find(|h| !before.contains(h)));
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let fence = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let target = win.map(|h| {
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                h,
                None,
                w.left + scale(500),
                w.top + scale(150),
                scale(700),
                scale(500),
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            )
        };
        sleep(800);
        let r = rect(h);
        ((r.left + r.right) / 2 + scale(100), (r.top + r.bottom) / 2 + scale(60))
    });
    if let Some(to) = target {
        let r = rect(fence);
        support::drag((r.left + scale(56), r.top + scale(support::bar_h()) + scale(36)), to);
    }
    let moved = wait(10, || desk.join(&name).exists());
    sleep(15000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("1").join(&name).exists();
    t.check(
        win.is_some() && moved && stayed,
        &format!("a file dragged from a fence to the Desktop folder in File Explorer stays there (moved {moved})"),
    );
    windows(0, "CabinetWClass").into_iter().filter(|h| !before.contains(h)).for_each(support::close);
    sleep(800);
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn locked(p: &std::path::Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap()
}

fn answer_box(pid: u32) -> bool {
    let Some(b) = support::poll(10, || [support::dialogs(pid), shell_windows(pid)].concat().first().copied()) else { return false };
    let r = rect(b);
    point(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    focus(b);
    chord(&[VK_RETURN]);
    sleep(800);
    true
}

fn drag_locked(t: &mut Run) {
    let w = work();
    let cfg = base(json!([
        {"id": 1, "x": w.left + scale(120), "y": w.top + scale(120), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 1, "title": "From"}]},
        {"id": 2, "x": w.left + scale(120), "y": w.top + scale(480), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 2, "title": "To"}]}
    ]));
    let (root, data) = separate("draglock", cfg, &[(1, "dl1.txt"), (1, "dl2.txt")]);
    let (from_dir, to_dir) = (data.join("fences").join("1"), data.join("fences").join("2"));
    let lock = locked(&from_dir.join("dl2.txt"));
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    sleep(2500);
    let fences = windows(child.id(), "RustDesktopIcons.Fence");
    let by = |y: i32| fences.iter().copied().find(|h| (rect(*h).top - y).abs() < scale(60)).unwrap_or_default();
    let (from, to) = (by(w.top + scale(120)), by(w.top + scale(480)));
    focus(from);
    chord(&[VK_CONTROL, VK_A]);
    sleep(300);
    let r = rect(to);
    support::drag(cell(from, 0), ((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    let boxed = answer_box(child.id());
    let moved = wait(5, || to_dir.join("dl1.txt").exists());
    focus(to);
    chord(&[VK_CONTROL, VK_Z]);
    let back = wait(5, || from_dir.join("dl1.txt").exists() && !to_dir.join("dl1.txt").exists());
    t.check(
        boxed && moved && back,
        &format!("Ctrl+Z undoes a drag between fences whose error message was closed elsewhere (error {boxed}, moved {moved})"),
    );
    drop(lock);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn close_rename(t: &mut Run) {
    let w = work();
    let cfg = base(json!([{"id": 1, "x": w.left + scale(200), "y": w.top + scale(200), "w": scale(360), "h": scale(240),
        "auto_height": false, "tabs": [{"id": 1, "title": "Before"}]}]));
    let (root, data) = separate("closerename", cfg, &[(1, "before-close.txt")]);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    sleep(2500);
    let h = windows(child.id(), "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    click(cell(h, 0));
    focus(h);
    sleep(300);
    chord(&[VK_F2]);
    let editing = wait(3, || !windows(child.id(), "Edit").is_empty());
    chord(&[VK_CONTROL, VK_A]);
    type_text("kept-on-close.txt");
    sleep(300);
    quit(&mut child);
    let kept = data.join("fences").join("1").join("kept-on-close.txt").exists();
    t.check(editing && kept, &format!("a rename box left open is kept when the app is closed (WM_CLOSE) (editing {editing})"));
    let _ = fs::remove_dir_all(&root);
}

fn paste_noop(t: &mut Run) {
    let tag = std::process::id();
    let w = work();
    let mut cfg = base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": scale(360), "h": scale(240),
        "auto_height": false, "tabs": [{"id": 1, "title": "Keep"}]}]));
    cfg["keep_on_desktop"] = json!(true);
    let (root, data) = separate("noop", cfg, &[]);
    let gone = root.join(format!("gone-{tag}.rdie2e"));
    fs::write(&gone, "x").unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(2000);
    let x = || support::fence_cfg(&data, 1)["x"].as_i64().unwrap_or(0);
    let x0 = x();
    let r = rect(h);
    let bar = ((r.left + r.right) / 2, r.top + scale(support::bar_h()) / 2);
    support::drag(bar, (bar.0 + scale(200), bar.1));
    let moved = wait(3, || (x() - x0).abs() > scale(100) as i64);
    clip::set_files(&[gone.as_path()]);
    let _ = fs::remove_file(&gone);
    focus(h);
    chord(&[VK_CONTROL, VK_V]);
    sleep(2500);
    for _ in 0..3 {
        for w in shell_windows(child.id()) {
            let _ = unsafe { SetForegroundWindow(w) };
            sleep(300);
            chord(&[VK_ESCAPE]);
        }
        sleep(1000);
    }
    focus(h);
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(5, || (x() - x0).abs() <= scale(20) as i64);
    t.check(moved && undone, &format!("a paste that brought nothing keeps the undo history (moved {moved}, x {x0} -> {})", x()));
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

fn paste_desk(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("pd-{tag}.rdie2e");
    let desk = support::desk::desktop();
    let w = work();
    let mut cfg = base(json!([
        {"id": 1, "x": w.left + scale(200), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 1, "title": "Desk", "portal": desk}]},
        {"id": 2, "x": w.left + scale(700), "y": w.top + scale(300), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 2, "title": "Inbox", "kinds": ["Other"]}]}
    ]));
    cfg["auto_sort"] = json!(true);
    let (root, data) = separate("pastedesk", cfg, &[]);
    let src = root.join(&name);
    fs::write(&src, "x").unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    sleep(2500);
    let portal = windows(child.id(), "RustDesktopIcons.Fence")
        .into_iter()
        .find(|h| (rect(*h).left - w.left - scale(200)).abs() < scale(40))
        .unwrap_or_default();
    clip::set_files(&[src.as_path()]);
    focus(portal);
    chord(&[VK_CONTROL, VK_V]);
    let there = wait(10, || desk.join(&name).exists());
    sleep(20000);
    let stayed = desk.join(&name).exists() && !data.join("fences").join("2").join(&name).exists();
    t.check(there && stayed, &format!("a file pasted in a portal tab showing the desktop stays there with auto-sort on (pasted {there})"));
    quit(&mut child);
    let _ = fs::remove_file(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn drag_cancel(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("dc-{tag}");
    let w = work();
    let mut cfg =
        base(json!([{"id": 1, "x": w.left + scale(300), "y": w.top + scale(300), "w": 360, "h": 240, "tabs": [{"id": 1, "title": "Dc"}]}]));
    cfg["auto_sort"] = json!(true);
    cfg["name_rules"] = json!([{"pattern": "dc-*", "fence": 1, "tab": 1}]);
    let (root, data) = separate("dragcancel", cfg, &[]);
    let inside = data.join("fences").join("1").join(&name);
    fs::create_dir_all(&inside).unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let desk = support::desk::desktop();
    let fence = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let r = rect(fence);
    let spot = support::free_desktop_spot(&[r]);
    if let Some(s) = spot {
        let from = (r.left + scale(56), r.top + scale(support::bar_h()) + scale(36));
        point(from);
        sleep(150);
        support::press(true);
        sleep(150);
        support::glide(from, s);
        sleep(300);
        chord(&[VK_ESCAPE]);
        sleep(300);
        support::press(false);
    }
    sleep(1000);
    let kept = inside.exists() && !desk.join(&name).exists();
    fs::create_dir_all(desk.join(&name)).unwrap();
    let sorted = wait(40, || !desk.join(&name).exists());
    t.check(
        spot.is_some() && kept && sorted,
        &format!("a folder whose drag out was cancelled does not stop a new desktop folder with its name from being sorted (kept {kept})"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn two(tag: &str, top: Value, files: &[(u64, &str)]) -> (PathBuf, PathBuf, Value) {
    let w = work();
    let mut cfg = base(json!([
        {"id": 1, "x": w.left + scale(120), "y": w.top + scale(120), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [top]},
        {"id": 2, "x": w.left + scale(120), "y": w.top + scale(480), "w": scale(360), "h": scale(240), "auto_height": false, "tabs": [{"id": 2, "title": "Two", "kinds": ["Other"]}]}
    ]));
    cfg["auto_sort"] = json!(true);
    let (root, data) = separate(tag, cfg.clone(), files);
    (root, data, cfg)
}

fn pair(pid: u32) -> (HWND, HWND) {
    let w = work();
    let fences = windows(pid, "RustDesktopIcons.Fence");
    let by = |y: i32| fences.iter().copied().find(|h| (rect(*h).top - y).abs() < scale(60)).unwrap_or_default();
    (by(w.top + scale(120)), by(w.top + scale(480)))
}

fn cut_folder(t: &mut Run) {
    let tag = std::process::id();
    let name = format!("cf-{tag}");
    let (root, data, mut cfg) = two("cutfolder", json!({"id": 1, "title": "One"}), &[]);
    cfg["name_rules"] = json!([{"pattern": "cf-*", "fence": 1, "tab": 1}]);
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let one = data.join("fences").join("1");
    fs::create_dir_all(one.join(&name)).unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    let desk = support::desk::desktop();
    sleep(2500);
    let (a, b) = pair(child.id());
    click(cell(a, 0));
    focus(a);
    chord(&[VK_CONTROL, VK_X]);
    sleep(500);
    focus(b);
    chord(&[VK_CONTROL, VK_V]);
    let pasted = wait(10, || data.join("fences").join("2").join(&name).exists() && !one.join(&name).exists());
    fs::create_dir_all(desk.join(&name)).unwrap();
    let sorted = wait(40, || !desk.join(&name).exists());
    t.check(
        pasted && sorted,
        &format!("a folder cut from a fence and pasted in another does not stop a new desktop folder with its name from being sorted (pasted {pasted})"),
    );
    quit(&mut child);
    let _ = fs::remove_dir_all(desk.join(&name));
    let _ = fs::remove_dir_all(&root);
}

fn paste_dialog(t: &mut Run) {
    let tag = std::process::id();
    let desk = support::desk::desktop();
    let (root, data, _) = two("pastedialog", json!({"id": 1, "title": "Desk", "portal": desk}), &[]);
    let (free, held) = (root.join(format!("pg-{tag}-a.rdie2e")), root.join(format!("pg-{tag}-b.rdie2e")));
    fs::write(&free, "a").unwrap();
    fs::write(&held, "b").unwrap();
    let lock = locked(&held);
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_TOP", "1")], &[]);
    sleep(2500);
    let (portal, _) = pair(child.id());
    clip::set_files(&[free.as_path(), held.as_path()]);
    focus(portal);
    chord(&[VK_CONTROL, VK_V]);
    let copied = desk.join(free.file_name().unwrap());
    let there = wait(10, || copied.exists());
    let asked = support::poll(10, || shell_windows(child.id()).first().copied()).is_some();
    sleep(25000);
    for _ in 0..3 {
        for w in shell_windows(child.id()) {
            let _ = unsafe { SetForegroundWindow(w) };
            sleep(300);
            chord(&[VK_ESCAPE]);
        }
        sleep(1000);
    }
    sleep(15000);
    let stayed = copied.exists() && !data.join("fences").join("2").join(copied.file_name().unwrap()).exists();
    t.check(
        there && asked && stayed,
        &format!(
            "a file pasted in a portal showing the desktop stays there while Windows asks about another one (pasted {there}, asked {asked})"
        ),
    );
    drop(lock);
    quit(&mut child);
    for n in ["a", "b"] {
        let _ = fs::remove_file(desk.join(format!("pg-{tag}-{n}.rdie2e")));
    }
    let _ = fs::remove_dir_all(&root);
}

fn drag_explorer(t: &mut Run) {
    let (root, data) = one_fence("dragexp", json!({"auto_height": false}), &["dx.txt"]);
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();
    let before = windows(0, "CabinetWClass");
    let _ = std::process::Command::new("explorer.exe").arg(&out).spawn();
    let win = support::poll(10, || windows(0, "CabinetWClass").into_iter().find(|h| !before.contains(h)));
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    let h = support::poll(10, || windows(child.id(), "RustDesktopIcons.Fence").first().copied()).unwrap_or_default();
    sleep(1500);
    let w = work();
    let x = || support::fence_cfg(&data, 1)["x"].as_i64().unwrap_or(0);
    let x0 = x();
    let r = rect(h);
    let bar = ((r.left + r.right) / 2, r.top + scale(support::bar_h()) / 2);
    support::drag(bar, (bar.0 + scale(150), bar.1));
    let shifted = wait(3, || (x() - x0).abs() > scale(100) as i64);
    let x1 = x();
    let to = win.map(|e| {
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                e,
                None,
                w.left + scale(700),
                w.top + scale(150),
                scale(600),
                scale(450),
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            )
        };
        sleep(800);
        let r = rect(e);
        ((r.left + r.right) / 2, (r.top + r.bottom) / 2 + scale(60))
    });
    if let Some(to) = to {
        let r = rect(h);
        support::drag((r.left + scale(56), r.top + scale(support::bar_h()) + scale(36)), to);
    }
    let moved = wait(10, || out.join("dx.txt").exists());
    sleep(800);
    focus(h);
    chord(&[VK_CONTROL, VK_Z]);
    sleep(1500);
    t.check(
        win.is_some() && shifted && moved && (x() - x1).abs() <= scale(20) as i64,
        &format!(
            "Ctrl+Z after a file dragged out to a File Explorer window does not undo an older action (moved {moved}, x {x0} -> {x1} -> {})",
            x()
        ),
    );
    windows(0, "CabinetWClass").into_iter().filter(|h| !before.contains(h)).for_each(support::close);
    sleep(800);
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
}

type Alone = fn(&mut Run);

const ALONE: [(&str, Alone); 39] = [
    ("crash", crash),
    ("stack", stack),
    ("cut", cut_paste),
    ("aged", aged_face),
    ("public", public_off),
    ("clip_exit", clip_exit),
    ("unc", unc_portal),
    ("migration", quit_migration),
    ("move_drag", move_drag),
    ("dup_desktop", dup_desktop),
    ("privacy_peek", privacy_peek),
    ("privacy_menu", privacy_menu),
    ("bare_auto", bare_auto),
    ("browse_remote", browse_remote),
    ("reveal_filter", reveal_filter),
    ("cut_unpasted", cut_unpasted),
    ("privacy_settings", privacy_settings),
    ("ghost_private", ghost_private),
    ("note_masked", note_masked),
    ("field_tail", field_tail),
    ("menu_cut", menu_cut),
    ("new_note_private", new_note_private),
    ("desk_portal", desk_portal),
    ("paste_partial", paste_partial),
    ("short_cut", short_cut),
    ("public_portal", public_portal),
    ("explorer_desktop", explorer_desktop),
    ("drag_locked", drag_locked),
    ("close_rename", close_rename),
    ("public_game", public_game),
    ("private_rename", private_rename),
    ("pick_hover", pick_hover),
    ("keyboard_fence_menu", keyboard_fence_menu),
    ("paste_noop", paste_noop),
    ("paste_desk", paste_desk),
    ("drag_cancel", drag_cancel),
    ("cut_folder", cut_folder),
    ("paste_dialog", paste_dialog),
    ("drag_explorer", drag_explorer),
];

fn fresh(t: &mut Run, name: &str, check: Check) {
    let root = env::temp_dir().join(format!("rdi-audit-{name}-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    setup(&data);
    let mut child = app(&root, &[("RDI_TOP", "1")], &[]);
    (t.pid, t.data) = (child.id(), data);
    let shown = wait(10, || support::fences(t.pid).len() == 5);
    sleep(1200);
    let f = Fences { tabs: t.hwnd(1), bin: t.hwnd(2), bare: t.hwnd(5), note: t.hwnd(4), details: t.hwnd(7) };
    if !shown || [f.tabs, f.bin, f.bare, f.note, f.details].iter().any(|h| h.is_invalid()) {
        t.check(false, &format!("{name}: the five fences are shown"));
    } else {
        check(t, &f);
    }
    quit(&mut child);
    sleep(500);
    let _ = fs::remove_dir_all(&root);
}

fn main() {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok().unwrap() };
    let mut t = Run { pid: 0, data: PathBuf::new(), fails: vec![] };
    IN_FENCES.iter().filter(|(n, _)| run(n)).for_each(|(n, c)| fresh(&mut t, n, *c));
    ALONE.iter().filter(|(n, _)| run(n)).for_each(|(_, f)| f(&mut t));
    if t.fails.is_empty() {
        println!("AUDIT E2E OK");
    } else {
        println!("{} check(s) failed", t.fails.len());
        std::process::exit(1);
    }
}
