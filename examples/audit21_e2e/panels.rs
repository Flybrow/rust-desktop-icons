use super::*;
use support::{answer, dialog_items, dialog_text, dialogs, fences, right_click, settings, type_text};
use windows::Win32::{
    Foundation::{LPARAM, RECT, WPARAM},
    UI::WindowsAndMessaging::*,
};

fn body_menu(r: &Run, path: &[&str]) -> bool {
    let b = rect(r.hwnd(1));
    right_click((b.right - scale(30), b.bottom - scale(30)));
    menu::open() && menu::pick(path)
}

fn plain(tag: &str, extra: Value) -> Run {
    let mut cfg = json!({"fences": [fence(1, (200, 160), (340, 240), json!([{"id": 1, "title": "A"}]), json!({}))]});
    cfg.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Run::new(tag, cfg, &[("1/a.txt", "x")], &[])
}

pub fn keys_on_a_question(f: &mut Fails) {
    let mut r = plain("question", json!({}));
    let pid = r.start();
    let asked = body_menu(&r, &["Delete fence"]) && wait(3, || !dialogs(pid).is_empty());
    sleep(400);
    let open = || !dialogs(pid).is_empty();
    for k in [VK_C, VK_V, VK_D, VK_Y, VK_O, VK_N] {
        chord(&[VK_CONTROL, k]);
    }
    sleep(300);
    let ctrl = open();
    chord(&[VK_MENU, VK_SPACE]);
    sleep(400);
    let space = open();
    chord(&[VK_MENU, VK_RETURN]);
    sleep(400);
    let enter = open();
    let kept = fences(pid).len() == 1 && files_of(&r, 1) == ["a.txt"];
    (0..2).filter(|_| open()).for_each(|_| {
        chord(&[VK_ESCAPE]);
        sleep(400);
    });
    check(
        f,
        asked && ctrl && space && enter && kept && !open(),
        &format!("Ctrl and Alt keys never answer a question (open after Ctrl {ctrl}, Alt+Space {space}, Alt+Enter {enter}, kept {kept})"),
    );
    r.quit();
}

fn portal(tag: &str) -> std::path::PathBuf {
    let folder = env::temp_dir().join(format!("rdi-a21-{tag}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("mine.txt"), "x").unwrap();
    folder
}

pub fn held_backspace(f: &mut Fails) {
    let folder = portal("held");
    let tabs = json!([{"id": 1, "title": "P", "portal": folder, "filter": "*.aa;*.bb;*.cc"}]);
    let mut r = Run::new("held", json!({"fences": [fence(1, (200, 420), (340, 200), tabs, json!({}))]}), &[], &[]);
    let pid = r.start();
    let open = body_menu(&r, &["Filter files"]) && wait(4, || !windows(pid, support::MESSAGE).is_empty());
    sleep(600);
    type_text("*.dd");
    for _ in 0..25 {
        support::hold(VK_BACK, true);
        sleep(30);
    }
    support::hold(VK_BACK, false);
    sleep(300);
    let left = dialog_items().len();
    chord(&[VK_BACK]);
    sleep(300);
    let one = dialog_items().len();
    check(
        f,
        open && left == 3 && one == 2,
        &format!("Backspace held down empties the field but keeps the active filters ({left} left, {one} after a new press)"),
    );
    chord(&[VK_ESCAPE]);
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}

pub fn portal_deleted(f: &mut Fails) {
    let folder = portal("portal");
    let cfg = json!({"fences": [fence(1, (200, 160), (340, 240), json!([{"id": 1, "title": "P", "portal": folder}]), json!({})),
        fence(2, (640, 160), (340, 240), json!([{"id": 2, "title": "Other"}]), json!({}))]});
    let mut r = Run::new("portal", cfg, &[("2/b.txt", "x")], &[]);
    let pid = r.start();
    let picked = body_menu(&r, &["Delete fence"]);
    let gone = wait(3, || fences(pid).len() == 1);
    let asked = !dialogs(pid).is_empty();
    check(
        f,
        picked && gone && !asked && folder.join("mine.txt").exists(),
        &format!("a fence that only shows a folder is deleted without a question about its files (asked {asked})"),
    );
    if asked {
        answer(pid, &[VK_ESCAPE]);
    }
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}

pub fn rule_without_tab(f: &mut Fails) {
    let folder = portal("rule");
    let cfg = json!({"fences": [fence(1, (200, 160), (340, 240), json!([{"id": 1, "title": "P", "portal": folder}]), json!({}))]});
    let mut r = Run::new("rule", cfg, &[], &[]);
    let pid = r.start();
    support::tray(pid, WM_LBUTTONDBLCLK);
    let panel = || windows(pid, "RustDesktopIcons.Settings").first().copied();
    let shown = wait(4, || panel().is_some());
    sleep(500);
    let h = panel().unwrap_or_default();
    let clicked = support::settings::page(h, &r.data, "Sorting rules") && support::settings::row(h, &r.data, "Add a rule by age", false);
    let told = wait(3, || !dialogs(pid).is_empty());
    let text = if told { dialog_text(pid) } else { String::new() };
    check(f, shown && clicked && told && !text.is_empty(), &format!("a rule that has no tab to use says so ({text:?})"));
    if told {
        answer(pid, &[VK_RETURN]);
    }
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}

fn tray_menu(pid: u32) -> bool {
    let w = work();
    point(((w.left + w.right) / 2, (w.top + w.bottom) / 2));
    support::tray(pid, WM_RBUTTONUP);
    menu::open()
}

pub fn eleventh_layout(f: &mut Fails) {
    let saved: Vec<Value> =
        (0..10).map(|i| json!({"name": format!("L{i}"), "screens": [], "fences": [[1, [100, 100, 300, 200]]]})).collect();
    let mut r = plain("layouts", json!({"snapshots": saved}));
    let pid = r.start();
    let picked = tray_menu(pid) && menu::pick(&["Layouts", "Save current layout"]);
    let told = wait(3, || !dialogs(pid).is_empty());
    let text = if told { dialog_text(pid) } else { String::new() };
    if told {
        answer(pid, &[VK_RETURN]);
    }
    sleep(1000);
    let names = support::saved(&r.data)["snapshots"].clone();
    let count = names.as_array().map_or(0, Vec::len);
    check(
        f,
        picked && told && names[0]["name"] == "L0" && count == 10,
        &format!("an eleventh layout is refused with a message, the first one is kept ({text:?}, first {}, {count})", names[0]["name"]),
    );
    r.quit();
}

pub fn close_on_the_tray(f: &mut Fails) {
    let mut r = plain("trayf4", json!({}));
    let pid = r.start();
    let opened = tray_menu(pid);
    menu::close();
    for t in support::trays(pid) {
        let _ = unsafe { PostMessageW(Some(t), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)) };
    }
    sleep(1500);
    let alive = r.child.as_mut().is_some_and(|c| c.try_wait().is_ok_and(|s| s.is_none()));
    check(f, opened && alive && fences(pid).len() == 1, "Alt+F4 after the tray menu does not close the program");
    r.quit();
}

pub fn settings_follow(f: &mut Fails) {
    let mut r = plain("follow", json!({}));
    let pid = r.start();
    let set = body_menu(&r, &["Customize…"])
        .then(|| support::poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()))
        .flatten()
        .unwrap_or_default();
    focus(set);
    let paged = settings::page(set, &r.data, "Fences#2");
    let line = support::poll(4, || settings::spot(set, &r.data, "Lock position", settings::scrolled(&r.data))).unwrap_or_default();
    let b = rect(r.hwnd(1));
    let toggle = || {
        let (right, y) = (rect(set).right, line.1);
        let px = support::grab(&RECT { left: right - scale(76), top: y - scale(5), right: right - scale(42), bottom: y + scale(5) }).2;
        px.chunks(4).map(|p| p[0] as i64 - p[2] as i64).sum::<i64>() / (px.len() as i64 / 4).max(1)
    };
    let park = || {
        point((b.left + scale(20), b.bottom - scale(20)));
        sleep(900);
    };
    park();
    let before = toggle();
    let locked = settings::row(set, &r.data, "Lock position", false) && wait(3, || r.cfg(1)["locked"] == true);
    park();
    let on = toggle();
    click((b.left + scale(20), b.bottom - scale(20)));
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(3, || r.cfg(1)["locked"] != true);
    let took = support::waited(8, || (toggle() - before).abs() < 10);
    let drawn = toggle();
    check(
        f,
        paged && line.0 > 0 && locked && undone && on > before + 40 && (drawn - before).abs() < 10,
        &format!(
            "the settings window follows Ctrl+Z on a fence (page {paged} {line:?}, locked {locked}, undone {undone}, switch {before}, {on} then {drawn} after {took:?} ms)"
        ),
    );
    support::perf::log(&r.data);
    r.quit();
}
