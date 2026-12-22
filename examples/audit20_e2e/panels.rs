use super::*;
use std::{path::PathBuf, time::Duration};
use support::{answer, dialog_items, right_click, type_text, wheel};
use windows::Win32::Foundation::HWND;

fn prompt(r: &Run) -> Option<HWND> {
    let b = rect(r.hwnd(1));
    right_click((b.right - scale(30), b.bottom - scale(30)));
    let picked = menu::open() && menu::pick(&["Filter files"]);
    let shown = picked && wait(4, || !windows(r.pid(), support::MESSAGE).is_empty());
    sleep(600);
    windows(r.pid(), support::MESSAGE).first().copied().filter(|_| shown)
}

fn filtered(tag: &str, filter: &str) -> (Run, PathBuf) {
    let folder = env::temp_dir().join(format!("rdi-a20-{tag}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let tabs = json!([{"id": 1, "title": "P", "portal": folder, "filter": filter}]);
    let cfg = json!({"fences": [fence(1, (80, 420), (340, 200), tabs, json!({}))]});
    (Run::new(tag, cfg, &[], &[]), folder)
}

pub fn many_chips(f: &mut Fails) {
    let patterns: Vec<String> = (0..90).map(|i| format!("*.long-extension-{i:02}")).collect();
    let (mut r, folder) = filtered("chips", &patterns.join(";"));
    let pid = r.start();
    let win = prompt(&r);
    let (area, b) = (work(), win.map(rect).unwrap_or_default());
    let inside = height(b) > 0 && b.top >= area.top && b.bottom <= area.bottom;
    check(f, inside && !support::fences(pid).is_empty(), &format!("ninety active filters fit in a window of the screen ({b:?})"));
    let texts = || dialog_items().into_iter().map(|i| i.1).collect::<Vec<_>>();
    let first = texts();
    point(((b.left + b.right) / 2, (b.top + b.bottom) / 2));
    wheel(false);
    sleep(400);
    let down = texts();
    check(f, !first.is_empty() && down != first && !down.is_empty(), "the wheel scrolls the active filters");
    chord(&[VK_BACK]);
    sleep(300);
    chord(&[VK_RETURN]);
    let left = || r.cfg(1)["tabs"][0]["filter"].as_str().map_or(0, |s| s.split(';').count());
    check(f, wait(4, || left() == 89), &format!("Backspace in the empty field removes the last filter ({} left)", left()));
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}

pub fn alt_f4(f: &mut Fails) {
    let (mut r, folder) = filtered("altf4", "*.aa;*.bb");
    let pid = r.start();
    let open = prompt(&r).is_some();
    type_text("*.cc");
    chord(&[VK_MENU, VK_F4]);
    let closed = wait(3, || windows(pid, support::MESSAGE).is_empty());
    let again = prompt(&r).is_some() && dialog_items().len() == 2 && !windows(pid, "Edit").is_empty();
    check(f, open && closed && again, "Alt+F4 in a prompt cancels it and the next one opens as usual");
    chord(&[VK_ESCAPE]);
    sleep(400);
    focus(r.hwnd(1));
    let renaming = keyed("Rename") && wait(3, || !windows(pid, "Edit").is_empty());
    chord(&[VK_CONTROL, VK_A]);
    type_text("Wrong");
    chord(&[VK_MENU, VK_F4]);
    let gone = wait(3, || windows(pid, "Edit").is_empty());
    sleep(500);
    let alive = support::fences(pid).len() == 1;
    let title = r.cfg(1)["tabs"][0]["title"].clone();
    check(
        f,
        renaming && gone && alive && title == "P",
        &format!("Alt+F4 in a rename box cancels the rename ({title}, fence still there {alive})"),
    );
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}

fn aged(tag: &str) -> Run {
    let old = json!([{"id": 1, "title": "New", "expire": {"days": 30, "fence": 1, "tab": 2}}, {"id": 2, "title": "Old"}]);
    let cfg = json!({"fences": [
        fence(1, (80, 480), (340, 200), old, json!({})),
        fence(2, (80, 120), (340, 240), json!([{"id": 3, "title": "Here"}]), json!({}))]});
    let r = Run::new(tag, cfg, &[("1/old.txt", "x"), ("3/a.txt", "x")], &[("RDI_AGE_MS", "9000")]);
    let past = std::time::SystemTime::now() - Duration::from_secs(40 * 86_400);
    let file = fs::File::options().write(true).open(r.data.join("fences").join("1").join("old.txt")).unwrap();
    file.set_times(fs::FileTimes::new().set_modified(past)).unwrap();
    r
}

fn ok_button(h: HWND) -> (i32, i32) {
    let b = rect(h);
    (b.right - scale(24 + 40), b.bottom - scale(20 + 16))
}

fn unmovable(data: &std::path::Path) {
    let dir = data.join("fences").join("2");
    let _ = fs::remove_dir(&dir);
    fs::write(&dir, "a file where the folder of the tab should be").unwrap();
}

pub fn message_over_menu(f: &mut Fails) {
    let mut r = aged("message");
    let pid = r.start();
    unmovable(&r.data);
    let b = rect(r.hwnd(2));
    right_click((b.right - scale(30), b.bottom - scale(30)));
    let opened = menu::open();
    let told = wait(25, || !windows(pid, support::MESSAGE).is_empty());
    sleep(800);
    let still = !menu::drawn_windows().is_empty();
    if let Some(m) = windows(pid, support::MESSAGE).first() {
        click(ok_button(*m));
    }
    let closed = wait(2, || windows(pid, support::MESSAGE).is_empty());
    check(f, opened && told && closed, "a message shown over an open menu answers to the mouse");
    check(f, !still, "and the menu does not stay behind it");
    menu::close();
    r.quit();
}

pub fn escape_before_message(f: &mut Fails) {
    let mut r = aged("escape");
    let pid = r.start();
    unmovable(&r.data);
    click(icon(r.hwnd(2), 0));
    sleep(700);
    chord(&[VK_F2]);
    let boxed = || !windows(pid, "Edit").is_empty();
    let told = |s| wait(s, || !windows(pid, support::MESSAGE).is_empty());
    let open = wait(3, boxed);
    chord(&[VK_CONTROL, VK_A]);
    type_text("wrong");
    let early = told(10);
    let still = boxed();
    chord(&[VK_ESCAPE]);
    let cancelled = wait(2, || !boxed());
    let after = told(8);
    answer(pid, &[VK_RETURN]);
    sleep(800);
    let kept = r.data.join("fences").join("3").join("a.txt").exists();
    check(
        f,
        open && !early && still && cancelled && after && kept,
        &format!(
            "a rule waits while a name is typed, Escape cancels it and the message comes after \
             (box {open} {still}, early {early}, cancelled {cancelled}, after {after}, name kept {kept})"
        ),
    );
    r.quit();
}

pub fn apps_arrive(f: &mut Fails) {
    let other = "Choose another app…";
    let cfg = json!({"short": {"on": true}, "fences": [fence(1, (80, 120), (340, 240), json!([{"id": 1, "title": "Open"}]), json!({}))]});
    let fake = support::apps::Apps::new();
    let mut r = Run::new("apps", cfg, &[("1/a.txt", "x")], &[("RDI_SLOW_APPS", "3500")]);
    r.start();
    let opened = || support::titled("a.txt").len();
    let before = opened();
    right_click(icon(r.hwnd(1), 0));
    let hovered = menu::open() && menu::hover(&["Open with", other]);
    let early = menu::level(1);
    let arrived = wait(12, || menu::level(1).first().is_some_and(|l| l != "…"));
    sleep(100);
    let lit: Vec<String> = menu::lit().into_iter().filter(|l| l.0 == 1).map(|l| l.1).collect();
    check(
        f,
        hovered && arrived && lit == [other],
        &format!("the entry under the mouse stays the chosen one when the apps arrive ({early:?}, then {:?}, lit {lit:?})", menu::level(1)),
    );
    let (x, y) = support::cursor();
    support::hop(&[(x + 1, y), (x + 3, y + 1)], 20);
    support::press(true);
    support::press(false);
    sleep(2500);
    let started = fake.ran() || opened() > before;
    check(f, arrived && !started && !menu::drawn_windows().is_empty(), "a click made while the list grows under the mouse starts no app");
    support::titled("a.txt").into_iter().for_each(support::close);
    menu::close();
    r.quit();
}
