use super::*;
use support::{MESSAGE, answer, dialog_text, dialogs, explorer_restarted, poll, saved, settings, tray};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WM_KEYDOWN, WM_LBUTTONDBLCLK},
};

pub(super) fn aside(h: HWND) {
    let w = work();
    let _ = unsafe { SetWindowPos(h, None, w.right - scale(120), w.bottom - scale(80), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    sleep(300);
}

pub(super) fn tab(id: u64, title: &str) -> Value {
    json!([{"id": id, "title": title}])
}

pub(super) fn panel(pid: u32) -> HWND {
    tray(pid, WM_LBUTTONDBLCLK);
    let set = poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()).unwrap_or_default();
    focus(set);
    sleep(300);
    set
}

pub(super) fn age(r: &Run, path: &str) {
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    let file = fs::File::options().write(true).open(r.data.join("fences").join(path)).unwrap();
    file.set_times(fs::FileTimes::new().set_modified(past)).unwrap();
}

pub(super) fn aged(tag: &str, env: &[(&str, &str)]) -> Run {
    let old = json!([{"id": 1, "title": "New", "expire": {"days": 30, "fence": 1, "tab": 2}}, {"id": 2, "title": "Old"}]);
    let cfg = json!({"short": {"on": true}, "fences": [
        fence(1, (60, 440), (340, 200), old, json!({})),
        fence(2, (60, 120), (340, 240), tab(3, "Here"), json!({}))]});
    let env = [&[("RDI_AGE_MS", "9000")], env].concat();
    let r = Run::new(tag, cfg, &[("1/old.txt", "x"), ("3/a.txt", "x")], &env);
    age(&r, "1/old.txt");
    r
}

pub(super) fn unmovable(r: &Run) {
    let dir = r.data.join("fences").join("2");
    let _ = fs::remove_dir(&dir);
    fs::write(&dir, "a file where the folder of the tab should be").unwrap();
}

pub fn cloud_answered_late(f: &mut Fails) {
    let home = env::var("USERPROFILE").unwrap_or_default();
    let cfg = json!({"cloud_asked": false, "fences": [fence(1, (40, 520), (300, 160), tab(1, "Docs"), json!({}))]});
    let mut r = Run::new("offer", cfg, &[], &[("RDI_CLOUD", &home)]);
    let pid = r.start();
    let asked = dialog_text(pid).contains("OneDrive");
    windows(pid, MESSAGE).first().copied().into_iter().for_each(aside);
    let set = panel(pid);
    let on = settings::page(set, &r.data, "Desktop") && settings::row(set, &r.data, "Keep files on the desktop*", false);
    let kept = |r: &Run| saved(&r.data)["keep_on_desktop"] == true;
    let turned = wait(4, || kept(&r));
    answer(pid, &[VK_RETURN]);
    let noted = wait(5, || saved(&r.data)["cloud_asked"] == true);
    sleep(1000);
    check(
        f,
        asked && on && turned && noted && kept(&r),
        &format!("answering Yes to the OneDrive question never turns the mode off ({asked} {on} {turned} {noted}, on {})", kept(&r)),
    );
    r.quit();
}

pub fn quit_during_an_import(f: &mut Fails) {
    let export = env::temp_dir().join(format!("rdi-a21-old-export-{}.json", std::process::id()));
    let pick = export.to_string_lossy().into_owned();
    let cfg = json!({"fences": [fence(1, (40, 520), (300, 160), tab(1, "Mine"), json!({}))]});
    let mut r = Run::new("leaving", cfg, &[("1/a.txt", "x")], &[("RDI_PICK", &pick)]);
    let pid = r.start();
    let mut other = saved(&r.data);
    other.as_object_mut().unwrap().remove("machine");
    other["fences"][0]["tabs"] = tab(7, "Theirs");
    fs::write(&export, serde_json::to_vec(&other).unwrap()).unwrap();
    let set = panel(pid);
    let row = settings::page(set, &r.data, "General") && settings::row(set, &r.data, "Import a configuration", false);
    let first = dialog_text(pid);
    answer(pid, &[VK_RETURN]);
    sleep(700);
    let second = dialog_text(pid);
    let asked = !dialogs(pid).is_empty() && first != second;
    r.quit();
    sleep(500);
    let tabs = saved(&r.data)["fences"].to_string();
    check(
        f,
        row && asked && tabs.contains("Mine") && !tabs.contains("Theirs"),
        &format!("quitting while an import asks a question imports nothing ({row} {asked} {second:?}, {tabs})"),
    );
    let _ = fs::remove_file(&export);
}

pub fn undo_under_a_message(f: &mut Fails) {
    use std::os::windows::fs::OpenOptionsExt;
    let cfg = json!({"fences": [
        fence(1, (60, 120), (360, 240), tab(1, "From"), json!({})),
        fence(2, (60, 440), (360, 240), tab(2, "To"), json!({}))]});
    let mut r = Run::new("under", cfg, &[("1/a.txt", "x"), ("1/b.txt", "x")], &[]);
    let pid = r.start();
    let lock = fs::File::options().read(true).share_mode(0).open(r.data.join("fences").join("1").join("b.txt")).unwrap();
    let (from, to) = (r.hwnd(1), r.hwnd(2));
    focus(from);
    chord(&[VK_CONTROL, VK_A]);
    sleep(300);
    let b = rect(to);
    support::drag(icon(from, 0), ((b.left + b.right) / 2, (b.top + b.bottom) / 2));
    let told = wait(8, || !windows(pid, MESSAGE).is_empty());
    windows(pid, MESSAGE).first().copied().into_iter().for_each(aside);
    let x = |r: &Run| r.cfg(2)["x"].as_i64().unwrap_or(-1);
    let was = x(&r);
    let at = title(to);
    support::drag(at, (at.0 + scale(500), at.1));
    let dragged = wait(4, || x(&r) > was + 100);
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(4, || x(&r) == was);
    let stayed = files_of(&r, 2) == ["a.txt"];
    check(
        f,
        told && dragged && undone && stayed,
        &format!("Ctrl+Z while a message is up undoes what was just done ({told} {dragged}, back {undone}, the drop stays {stayed})"),
    );
    click(title(r.hwnd(2)));
    chord(&[VK_CONTROL, VK_Z]);
    let back = wait(4, || files_of(&r, 1) == ["a.txt", "b.txt"] && files_of(&r, 2).is_empty());
    check(f, back, &format!("and the next one the drop it is about ({:?} {:?})", files_of(&r, 1), files_of(&r, 2)));
    drop(lock);
    answer(pid, &[VK_RETURN]);
    r.quit();
}

pub fn menu_over_new_fences(f: &mut Fails) {
    let cfg = json!({"short": {"on": true}, "fences": [fence(1, (300, 200), (360, 240), tab(1, "Menu"), json!({}))]});
    let mut r = Run::new("rebuilt", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let was = r.hwnd(1);
    let b = rect(was);
    support::right_click((b.right - scale(30), b.bottom - scale(30)));
    let opened = menu::open();
    explorer_restarted(pid);
    let other = r.hwnd(1) != was;
    let picked = menu::pick(&["Lock position"]);
    let locked = wait(3, || r.cfg(1)["locked"] == true);
    check(
        f,
        opened && other && picked && locked,
        &format!("a menu entry still works when the fences were rebuilt under it ({opened} {other} {picked}, locked {locked})"),
    );
    let was = r.hwnd(1);
    support::right_click(icon(was, 0));
    let opened = menu::open();
    explorer_restarted(pid);
    let other = r.hwnd(1) != was;
    let picked = menu::pick(&["Rename"]);
    let boxed = wait(3, || !windows(pid, "Edit").is_empty());
    check(f, opened && other && picked && boxed, &format!("and so does one of an icon's menu ({opened} {other} {picked}, box {boxed})"));
    chord(&[VK_ESCAPE]);
    r.quit();
}

pub fn answered_under_another(f: &mut Fails) {
    let mut r = aged("older", &[]);
    let pid = r.start();
    unmovable(&r);
    let set = panel(pid);
    let asked = settings::page(set, &r.data, "Fences") && settings::row(set, &r.data, "Reset all fences*", false);
    let first = poll(3, || windows(pid, MESSAGE).first().copied()).unwrap_or_default();
    let newer = || windows(pid, MESSAGE).into_iter().find(|h| *h != first);
    let second = poll(20, newer).unwrap_or_default();
    aside(second);
    let _ = unsafe { PostMessageW(Some(first), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)) };
    sleep(800);
    let left = windows(pid, MESSAGE);
    check(
        f,
        asked && !first.is_invalid() && left == [second],
        &format!("a question answered under a newer message closes at once (asked {asked}, {} left)", left.len()),
    );
    answer(pid, &[VK_RETURN]);
    r.quit();
}

pub fn list_under_a_message(f: &mut Fails) {
    let mut r = aged("listed", &[]);
    let pid = r.start();
    unmovable(&r);
    let set = panel(pid);
    let list = || !windows(pid, "RustDesktopIcons.Drop").is_empty();
    let opened = settings::page(set, &r.data, "Sorting rules") && settings::row(set, &r.data, "New › New · Older*", false) && wait(4, list);
    let told = wait(20, || !windows(pid, MESSAGE).is_empty());
    sleep(600);
    let left = list();
    check(f, opened && told && !left, &format!("a list left open under a message closes ({opened} {told}, still there {left})"));
    answer(pid, &[VK_RETURN]);
    r.quit();
}
