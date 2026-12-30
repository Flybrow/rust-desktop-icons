use super::{
    desktop::safe,
    meanwhile::{aged, aside, panel, tab, unmovable},
    *,
};
use std::os::windows::fs::OpenOptionsExt;
use support::{MESSAGE, answer, poll, reserve, right_click, settings, type_text};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_KEYDOWN},
};

pub fn body_menu(h: HWND, path: &[&str]) -> bool {
    let b = rect(h);
    right_click((b.right - scale(30), b.bottom - scale(30)));
    menu::open() && menu::pick(path)
}

pub fn undo_with_an_alert(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (60, 120), (360, 240), tab(1, "Stays"), json!({}))]});
    let mut r = Run::new("again", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let all =
        |r: &Run| support::saved(&r.data)["fences"].as_array().map_or(vec![], |v| v.iter().filter_map(|f| f["id"].as_u64()).collect());
    let made = body_menu(r.hwnd(1), &["New fence", "Icons and files"]) && wait(4, || all(&r).len() == 2);
    let id = all(&r).into_iter().find(|i| *i != 1).unwrap_or_default();
    let new = support::saved(&r.data)["fences"][1]["tabs"][0]["id"].as_u64().unwrap_or_default();
    let dir = r.data.join("fences").join(new.to_string());
    fs::create_dir_all(&dir).unwrap();
    let held = fs::File::options().write(true).create(true).truncate(true).share_mode(0).open(dir.join("held.txt")).unwrap();
    sleep(1500);
    let undone = body_menu(r.hwnd(1), &["Undo"]) && wait(4, || all(&r) == [1]);
    let told = wait(5, || !windows(pid, MESSAGE).is_empty());
    windows(pid, MESSAGE).first().copied().into_iter().for_each(aside);
    click(title(r.hwnd(1)));
    sleep(500);
    answer(pid, &[VK_RETURN]);
    sleep(500);
    click(title(r.hwnd(1)));
    chord(&[VK_CONTROL, VK_Z]);
    sleep(1500);
    let left = all(&r);
    check(
        f,
        made && id != 0 && undone && told && left == [1],
        &format!("an undo that shows an alert is not undone by the next one ({made} {undone} {told}, fences {left:?})"),
    );
    drop(held);
    r.quit();
}

pub fn prompt_under_a_message(f: &mut Fails) {
    let mut r = aged("field", &[]);
    let pid = r.start();
    unmovable(&r);
    let asked = body_menu(r.hwnd(2), &["Filter files…"]);
    let first = poll(3, || windows(pid, MESSAGE).first().copied()).unwrap_or_default();
    let field = || windows(pid, "Edit").len();
    let typing = wait(2, || field() == 1);
    let second = poll(20, || windows(pid, MESSAGE).into_iter().find(|h| *h != first)).unwrap_or_default();
    aside(second);
    let _ = unsafe { PostMessageW(Some(first), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)) };
    sleep(800);
    let _ = unsafe { PostMessageW(Some(first), WM_DISPLAYCHANGE, WPARAM(0), LPARAM(0)) };
    sleep(500);
    let left = (windows(pid, MESSAGE).len(), field());
    check(
        f,
        asked && typing && !second.is_invalid() && left == (1, 0),
        &format!("a prompt answered under a newer message takes its field away ({asked} {typing}, left {left:?})"),
    );
    answer(pid, &[VK_RETURN]);
    r.quit();
}

pub fn apps_under_a_message(f: &mut Fails) {
    let mut r = aged("appslate", &[("RDI_SLOW_APPS", "12000")]);
    let pid = r.start();
    unmovable(&r);
    right_click(icon(r.hwnd(2), 0));
    let hovered = menu::open() && menu::hover(&["Open with"]);
    let told = wait(20, || !windows(pid, MESSAGE).is_empty());
    sleep(1000);
    let hidden = menu::drawn_windows().is_empty();
    let back = wait(10, || !menu::drawn_windows().is_empty());
    check(
        f,
        hovered && told && hidden && !back,
        &format!("apps found after a message has closed the menu do not open it again ({hovered} {told} {hidden}, back {back})"),
    );
    answer(pid, &[VK_RETURN]);
    r.quit();
}

pub fn order_of_a_missing_portal(f: &mut Fails) {
    let gone = env::temp_dir().join(format!("rdi-a21-absent-{}", std::process::id()));
    let _ = fs::remove_dir_all(&gone);
    let order = ["c.txt", "a.txt", "b.txt"];
    let tabs = json!([{"id": 1, "title": "Drive", "portal": gone, "sort": "Custom", "order": order}]);
    let mut r = Run::new("absent", json!({"fences": [fence(1, (300, 160), (380, 240), tabs, json!({}))]}), &[], &[]);
    r.start();
    sleep(1500);
    let picked = body_menu(r.hwnd(1), &["Sort by", "Custom order"]);
    sleep(800);
    let b = rect(r.hwnd(1));
    right_click((b.right - scale(30), b.bottom - scale(30)));
    let entries = if menu::open() { menu::entries() } else { vec![] };
    menu::close();
    r.quit();
    let now = r.cfg(1)["tabs"][0]["order"].clone();
    check(
        f,
        picked && now == json!(order) && !entries.is_empty() && !entries.iter().any(|e| e == "Separator"),
        &format!("the order of a portal whose folder is not there is kept (picked {picked}, {now})"),
    );
}

pub fn pass_during_a_column_drag(f: &mut Fails) {
    let old = json!([{"id": 1, "title": "New", "view": "Details", "expire": {"days": 30, "fence": 2, "tab": 2}}]);
    let cfg = json!({"fences": [
        fence(1, (60, 120), (640, 240), old, json!({})),
        fence(2, (60, 440), (340, 200), tab(2, "Old"), json!({}))]});
    let mut r = Run::new("columns", cfg, &[("1/old.txt", "x"), ("1/new.txt", "x")], &[("RDI_AGE_MS", "7000")]);
    meanwhile::age(&r, "1/old.txt");
    r.start();
    let b = rect(r.hwnd(1));
    let head = b.top + scale(support::bar_h()) + scale(17);
    let edge = b.right - scale(76 + 120);
    let columns = || r.cfg(1)["tabs"][0]["columns"].clone();
    let before = columns();
    point((edge, head));
    sleep(150);
    press(true);
    sleep(150);
    glide((edge, head), (edge - scale(30), head));
    sleep(9000);
    glide((edge - scale(30), head), (edge - scale(60), head));
    press(false);
    let resized = wait(3, || columns() != before);
    let moved = wait(15, || files_of(&r, 2) == ["old.txt"]);
    sleep(800);
    for _ in 0..2 {
        focus(r.hwnd(1));
        chord(&[VK_CONTROL, VK_Z]);
        sleep(1200);
    }
    let (now, back) = (columns(), files_of(&r, 1) == ["new.txt", "old.txt"]);
    check(
        f,
        resized && moved && now == before && back,
        &format!("a column resized while a rule moves a file is undone cleanly ({resized} {moved}, back {back}, {now} for {before})"),
    );
    r.quit();
}

pub fn area_changed_during_a_drag(f: &mut Fails) {
    if !safe() {
        return;
    }
    let cfg = json!({"fences": [
        fence(1, (300, 200), (340, 240), tab(1, "Go"), json!({})),
        fence(2, (700, 10), (300, 200), tab(2, "Top"), json!({"rolled": true}))]});
    let mut r = Run::new("reshaped", cfg, &[("1/a.txt", "x")], &[]);
    r.start();
    let (h, was) = (r.hwnd(1), rect(r.hwnd(1)));
    let at = title(h);
    let mid = (at.0 + scale(100), at.1 + scale(60));
    point(at);
    sleep(150);
    press(true);
    sleep(150);
    glide(at, mid);
    let area = work().top;
    let bar = reserve(130);
    sleep(3500);
    let meanwhile = (work().top > area, r.cfg(2)["y"].as_i64().unwrap_or(-1), rect(h).left - was.left);
    let to = (mid.0 + scale(80), mid.1 + scale(40));
    glide(mid, to);
    press(false);
    sleep(3000);
    let now = r.cfg(1);
    let pushed = r.cfg(2)["y"].as_i64().unwrap_or(-1);
    let off =
        (now["x"].as_i64().unwrap_or(0) as i32 - was.left - (to.0 - at.0), now["y"].as_i64().unwrap_or(0) as i32 - was.top - (to.1 - at.1));
    drop(bar);
    sleep(2500);
    r.quit();
    check(
        f,
        off.0.abs() <= scale(12) && off.1.abs() <= scale(12),
        &format!(
            "a fence held while the work area changes lands where it is let go (off by {off:?}, area changed, other fence, drawn at {meanwhile:?})"
        ),
    );
    check(f, pushed >= (area + scale(130)) as i64, &format!("and the other fences leave the reserved area all the same (top at {pushed})"));
}

pub fn rule_of_a_deleted_fence(f: &mut Fails) {
    let rule = json!([{"id": 1, "title": "Docs", "expire": {"days": 30, "fence": 2, "tab": 2}}]);
    let cfg = json!({"fences": [
        fence(1, (20, 40), (260, 200), rule, json!({})),
        fence(2, (20, 420), (260, 200), tab(2, "Archive"), json!({}))]});
    let mut r = Run::new("rulegone", cfg, &[("2/a.txt", "x")], &[]);
    let pid = r.start();
    let set = panel(pid);
    let shown = || settings::labels(&r.data).iter().any(|l| l.contains("Older"));
    let listed = settings::page(set, &r.data, "Sorting rules") && wait(3, shown);
    let asked = body_menu(r.hwnd(1), &["Delete fence"]) && wait(3, || !windows(pid, MESSAGE).is_empty());
    point((work().right - scale(12), work().bottom - scale(12)));
    if asked {
        answer(pid, &[VK_RETURN]);
    }
    let gone = wait(4, || support::saved(&r.data)["fences"].as_array().is_some_and(|v| v.len() == 1));
    sleep(800);
    let left = shown();
    check(
        f,
        listed && gone && !left,
        &format!("the settings forget the rules of a fence that is deleted (listed {listed}, asked {asked}, gone {gone}, left {left})"),
    );
    r.quit();
}

pub fn name_typed_during_a_pass(f: &mut Fails) {
    let mut r = aged("typing", &[]);
    let pid = r.start();
    click(icon(r.hwnd(1), 0));
    sleep(700);
    chord(&[VK_F2]);
    let boxed = wait(3, || !windows(pid, "Edit").is_empty());
    type_text("kept");
    sleep(9000);
    let still = !windows(pid, "Edit").is_empty();
    chord(&[VK_RETURN]);
    sleep(1500);
    let told = windows(pid, MESSAGE).len();
    let files = || files_of(&r, 1).into_iter().chain(files_of(&r, 2)).collect::<Vec<_>>();
    let named = wait(12, || files().iter().any(|n| n.starts_with("kept")));
    check(
        f,
        boxed && told == 0 && named,
        &format!("a name typed while a rule wants the file is kept (box {boxed} {still}, {told} alerts, {:?})", files()),
    );
    r.quit();
}

pub fn logoff_with_a_refused_name(f: &mut Fails) {
    let mut r = Run::new("logoff", json!({"fences": [fence(1, (300, 160), (380, 240), tab(1, "L"), json!({}))]}), &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    click(icon(r.hwnd(1), 0));
    sleep(700);
    chord(&[VK_F2]);
    let boxed = wait(3, || !windows(pid, "Edit").is_empty());
    type_text("con");
    sleep(200);
    support::trays(pid).into_iter().for_each(|t| _ = unsafe { PostMessageW(Some(t), WM_ENDSESSION, WPARAM(1), LPARAM(0)) });
    let left = wait(5, || r.child.as_mut().is_none_or(|c| c.try_wait().is_ok_and(|s| s.is_some())));
    let told = windows(pid, MESSAGE).len();
    check(
        f,
        boxed && left && told == 0,
        &format!("a refused name never holds the end of the session (box {boxed}, closed {left}, {told} alerts)"),
    );
    r.quit();
}
