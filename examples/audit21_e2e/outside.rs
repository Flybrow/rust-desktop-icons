use super::{
    desktop::{REAL, pinned, safe},
    *,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use support::{answer, desk, dialogs, fences, right_click};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Shell::{ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub(super) fn on_desk(n: &str) -> PathBuf {
    desk::desktop().join(format!("rdie2e-{n}-{}.rdie2e", std::process::id()))
}

pub(super) fn spot(p: &str) -> Option<(i32, i32)> {
    let find = || desk::positions().into_iter().find(|(q, _)| q.ends_with(p)).map(|(_, at)| desk::screen(at));
    let at = support::poll(10, find)?;
    Some((at.0 + scale(24), at.1 + scale(24)))
}

fn name(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

pub fn onto_desktop_icons(f: &mut Fails) {
    if !safe() {
        return;
    }
    let (into, bin, text, plain) = (on_desk("a"), on_desk("b"), on_desk("c"), on_desk("plain"));
    let folder = desk::desktop().join(format!("rdie2e-box-{}", std::process::id()));
    let (dir, link) = (folder.with_extension("dir"), folder.with_extension("lnk"));
    [&folder, &dir].iter().for_each(|d| fs::create_dir_all(d).unwrap());
    support::link::to_the_bin(&link);
    [&into, &bin, &text, &plain].iter().for_each(|p| fs::write(p, "x").unwrap());
    let pins: Vec<Value> = [&into, &bin, &text, &dir].iter().map(|p| json!({"path": p, "id": 0})).collect();
    let order = [&into, &bin, &text, &dir].map(|p| name(p));
    let tabs = json!([{"id": 1, "title": "Pins", "pins": pins, "sort": "Custom", "order": order}]);
    let cfg = json!({"keep_on_desktop": true, "fences": [fence(1, (700, 200), (440, 260), tabs, json!({}))]});
    let mut r = Run::new("onto", cfg, &[], &REAL);
    r.start();
    sleep(1500);
    let left = |n: usize| wait(12, || pinned(&r).len() == n + 1);
    let (box_at, bin_at, plain_at) = (spot(&name(&folder)), spot("{645FF040-5081-101B-9F08-00AA002F954E}"), spot(&name(&plain)));
    let h = r.hwnd(1);
    support::drag(icon(h, 0), box_at.unwrap_or_default());
    let moved = wait(6, || folder.join(name(&into)).exists() && !into.exists());
    check(f, left(2) && moved, &format!("an icon dropped on a folder of the desktop goes into it (moved {moved}, pins {:?})", pinned(&r)));
    sleep(800);
    support::drag(icon(h, 0), bin_at.unwrap_or_default());
    let gone = wait(6, || !bin.exists());
    check(f, left(1) && gone, &format!("and one dropped on the Recycle Bin goes to it (gone {gone}, pins {:?})", pinned(&r)));
    sleep(800);
    support::drag(icon(h, 0), plain_at.unwrap_or_default());
    let out = wait(6, || pinned(&r).len() == 1) && wait(6, || spot(&name(&text)).is_some());
    check(f, out && text.exists() && plain.exists(), "one dropped on a plain file leaves the fence and stays on the desktop");
    sleep(800);
    let link_at = spot(&name(&link)).or_else(|| spot(&name(&folder.with_extension(""))));
    support::drag(icon(h, 0), link_at.unwrap_or_default());
    let binned = wait(6, || !dir.exists());
    check(f, binned, &format!("a folder dropped on a shortcut to the Recycle Bin goes to it too ({link_at:?}, gone {binned})"));
    r.quit();
    [&folder, &dir].iter().for_each(|d| _ = fs::remove_dir_all(d));
    [into, bin, text, plain, link].iter().for_each(|p| _ = fs::remove_file(p));
}

pub fn pins_of_an_old_desktop(f: &mut Fails) {
    if !safe() {
        return;
    }
    let old = env::temp_dir().join(format!("rdi-a21-old-{}", std::process::id()));
    fs::create_dir_all(&old).unwrap();
    let files = ["a", "b", "c"].map(|n| old.join(format!("rdie2e-{n}-{}.rdie2e", std::process::id())));
    files.iter().for_each(|p| fs::write(p, "x").unwrap());
    let pins: Vec<Value> = files.iter().map(|p| json!({"path": p, "id": 0})).collect();
    let of = |id: u64, x: i32, pins: Vec<Value>| {
        fence(id, (x, 200), (380, 260), json!([{"id": id, "title": format!("P{id}"), "pins": pins}]), json!({}))
    };
    let cfg = json!({"keep_on_desktop": true, "fences": [of(1, 700, pins), of(2, 260, vec![])]});
    let mut r = Run::new("moved", cfg, &[], &REAL);
    let pid = r.start();
    sleep(1500);
    let pins = |id: u64| support::fence_cfg(&r.data, id)["tabs"][0]["pins"].as_array().map_or(0, |a| a.len());
    let to = |path: &[&str]| {
        right_click(icon(r.hwnd(1), 0));
        menu::open() && menu::pick(path)
    };
    let here = |i: usize| desk::desktop().join(files[i].file_name().unwrap()).exists();
    let out = to(&["Move to", "Desktop"]) && wait(5, || here(0));
    sleep(5000);
    check(f, out && pins(1) == 2, &format!("a file still in the old Desktop folder leaves its fence for good ({out}, {} pins)", pins(1)));
    let other = to(&["Move to", "P2"]);
    sleep(5000);
    let split = (pins(1), pins(2));
    check(f, other && split == (1, 1), &format!("and moves to another fence without staying in the first ({split:?})"));
    let b = rect(r.hwnd(1));
    right_click((b.right - scale(30), b.bottom - scale(30)));
    let asked = menu::open() && menu::pick(&["Delete fence"]);
    answer(pid, &[VK_RETURN]);
    let back = wait(5, || here(2));
    check(f, asked && back, &format!("deleting its fence brings it back to the desktop (deleted {asked}, back {back})"));
    r.quit();
    files.iter().for_each(|p| _ = fs::remove_file(desk::desktop().join(p.file_name().unwrap())));
    let _ = fs::remove_dir_all(old);
}

fn stop_explorer() {
    let _ = Command::new("taskkill").args(["/f", "/im", "explorer.exe"]).output();
}

fn explorer_back() -> bool {
    let up = || wait(20, || !desk::listview().is_invalid());
    if up() {
        return true;
    }
    let _ = Command::new("explorer.exe").spawn();
    up()
}

fn listed() -> bool {
    unsafe { IsWindowVisible(desk::listview()) }.as_bool()
}

fn alone(tag: &str, extra: Value, env: &[(&str, &str)]) -> Run {
    let one = fence(1, (300, 200), (340, 240), json!([{"id": 1, "title": "F"}]), json!({}));
    let mut cfg = json!({"fences": [one]});
    cfg.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Run::new(tag, cfg, &[("1/a.txt", "x")], env)
}

pub fn hidden_while_explorer_restarts(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mut r = alone("hidden", json!({"hide_key": {"mods": 7, "vk": 120}, "hide_desktop": true}), &REAL);
    let pid = r.start();
    let hide = || chord(&[VK_CONTROL, VK_MENU, VK_SHIFT, VK_F9]);
    hide();
    let hidden = wait(3, || !listed() && fences(pid).is_empty());
    let after: Vec<(bool, bool, usize)> = (0..4)
        .map(|_| {
            stop_explorer();
            let up = explorer_back();
            sleep(1500);
            wait(20, || !listed());
            sleep(1500);
            (up, listed(), fences(pid).len())
        })
        .collect();
    check(
        f,
        hidden && after.iter().all(|a| *a == (true, false, 0)),
        &format!("Hide all still hides everything after Explorer restarts 4 times (hidden {hidden}, then up/icons/fences {after:?})"),
    );
    hide();
    check(f, wait(4, || listed() && fences(pid).len() == 1), "and shows it again");
    r.quit();
}

pub fn started_before_explorer(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mut r = alone("late", json!({}), &[REAL[0], ("RDI_PERF", "1")]);
    let without = (0..8).any(|_| {
        stop_explorer();
        sleep(300);
        desk::listview().is_invalid()
    });
    let pid = r.start();
    let still = desk::listview().is_invalid();
    let _ = Command::new("explorer.exe").spawn();
    let up = explorer_back();
    sleep(5000);
    let there = fences(pid).len() == 1;
    r.quit();
    sleep(300);
    let bound = support::perf::count(&support::perf::log(&r.data), "owner.bind", None, (0., f64::MAX));
    check(
        f,
        without && up && there && bound >= 1,
        &format!("started before Explorer, the fences follow its desktop ({without} {still}, shown {there}, {bound} bindings)"),
    );
}

fn auto_hide(on: bool) -> i32 {
    let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or_default();
    let state = if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP };
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar, lParam: LPARAM(state as isize), ..Default::default() };
    let before = work().bottom;
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    wait(5, || work().bottom != before);
    work().bottom
}

pub fn taskbar_hides(f: &mut Fails) {
    if !safe() {
        return;
    }
    let w = work();
    let mut low = fence(1, (300, 0), (300, 240), json!([{"id": 1, "title": "Low"}]), json!({"rolled": true}));
    low["y"] = json!(w.bottom - scale(support::bar_h()));
    let mut r = Run::new("taskbar", json!({"fences": [low]}), &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    point((w.left + scale(40), w.top + scale(300)));
    sleep(700);
    let at = |b: i32| fences(pid).first().is_some_and(|r| (r.bottom - b).abs() <= 2);
    let start = at(w.bottom);
    let low_at = auto_hide(true);
    let down = low_at > w.bottom && wait(8, || at(low_at));
    let what = |b: i32| format!("{:?}, area ends at {b}", fences(pid));
    check(f, start && down, &format!("a fence at the bottom follows a taskbar set to hide itself ({start}, {})", what(low_at)));
    let high_at = auto_hide(false);
    let up = high_at < low_at && wait(8, || at(high_at));
    check(f, up, &format!("and goes back above it when it stays shown ({})", what(high_at)));
    r.quit();
}

fn light(on: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let value = if on { "1" } else { "0" };
    let _ = Command::new("reg").args(["add", key, "/v", "AppsUseLightTheme", "/t", "REG_DWORD", "/d", value, "/f"]).output();
    let text = LPARAM(w!("ImmersiveColorSet").as_ptr() as isize);
    let _ = unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), text, SMTO_ABORTIFHUNG, 500, None) };
}

pub fn theme_under_a_question(f: &mut Fails) {
    if !safe() {
        return;
    }
    light(true);
    let mut r = alone("dusk", json!({"theme": "Auto"}), &[]);
    let pid = r.start();
    let b = rect(r.hwnd(1));
    right_click((b.right - scale(30), b.bottom - scale(30)));
    let asked = menu::open() && menu::pick(&["Filter files…"]) && wait(3, || !dialogs(pid).is_empty());
    away();
    let shade = || dialogs(pid).first().map_or(0, |h| support::brightness(*h));
    let day = shade();
    light(false);
    let night = wait(4, || shade() < day / 2);
    check(f, asked && night, &format!("an open prompt follows the Windows theme (asked {asked}, {day} then {})", shade()));
    answer(pid, &[VK_ESCAPE]);
    light(true);
    r.quit();
}
