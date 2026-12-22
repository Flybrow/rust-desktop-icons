use super::{
    desktop::{REAL, safe},
    *,
};
use std::path::PathBuf;
use support::{answer, desk, dialogs, explorer_restarted, perf, saved, settings, type_text};
use windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDBLCLK;

fn half(h: HWND, right: bool) -> (i32, i32) {
    let (b, y) = (rect(h), title(h).1);
    (b.left + (b.right - b.left) * if right { 3 } else { 1 } / 4, y)
}

fn files_tab(id: u64, title: &str) -> Value {
    json!({"id": id, "title": title})
}

pub fn drive_late(f: &mut Fails) {
    let gone = env::temp_dir().join(format!("rdi-a21-drive-{}", std::process::id()));
    let _ = fs::remove_dir_all(&gone);
    let tabs = json!([files_tab(1, "Files"), {"id": 2, "title": "Drive", "portal": gone}]);
    let cfg = json!({"fences": [fence(1, (120, 160), (380, 240), tabs, json!({}))]});
    let mut r = Run::new("drive", cfg, &[("1/a.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    fs::create_dir_all(&gone).unwrap();
    fs::write(gone.join("back.txt"), "x").unwrap();
    click(half(h, true));
    let seen = wait(6, || shown(h) == ["back.txt"]);
    sleep(2000);
    fs::write(gone.join("new.txt"), "x").unwrap();
    let live = wait(8, || shown(h) == ["back.txt", "new.txt"]);
    check(f, seen && live, &format!("a portal whose drive came late follows its folder (seen {seen}, new file shown {live})"));
    r.quit();
    let _ = fs::remove_dir_all(&gone);
}

fn sorted_by(r: &mut Run, act: impl FnOnce(&Run, HWND)) -> Value {
    r.start();
    let h = r.hwnd(1);
    act(r, h);
    sleep(1200);
    r.quit();
    r.cfg(1)["tabs"][0]["sort"].clone()
}

fn three(tag: &str) -> Run {
    let cfg = json!({"fences": [fence(1, (120, 160), (440, 240), json!([files_tab(1, "Names")]), json!({}))]});
    Run::new(tag, cfg, &[("1/a.txt", "x"), ("1/b.txt", "x"), ("1/c.txt", "x")], &[])
}

pub fn slipped_click(f: &mut Fails) {
    let mut r = three("slip");
    let sort = sorted_by(&mut r, |_, h| {
        let b = rect(h);
        click((b.right - scale(20), b.bottom - scale(20)));
        chord(&[VK_CONTROL, VK_F]);
        type_text("txt");
        sleep(500);
        let (x, y) = icon(h, 0);
        support::drag((x, y), (x + scale(10), y + scale(6)));
    });
    check(f, sort != "Custom", &format!("an icon let go on itself in a filtered fence keeps the sort ({sort})"));
}

pub fn file_during_a_drag(f: &mut Fails) {
    let mut r = three("landing");
    let sort = sorted_by(&mut r, |r, h| {
        let (x, y) = icon(h, 0);
        point((x, y));
        sleep(150);
        press(true);
        sleep(150);
        glide((x, y), (x + scale(12), y));
        fs::write(r.data.join("fences").join("1").join("z.txt"), "x").unwrap();
        sleep(2500);
        glide((x + scale(12), y), (x + scale(2), y));
        press(false);
    });
    check(f, sort != "Custom", &format!("a file that lands during a drag does not change the sort ({sort})"));
}

pub fn flicked_right_click(f: &mut Fails) {
    let tabs = json!([files_tab(1, "One"), files_tab(2, "Two")]);
    let cfg = json!({"short": {"on": true}, "fences": [fence(1, (120, 160), (440, 240), tabs, json!({}))]});
    let mut r = Run::new("flick", cfg, &[("1/a.txt", "x"), ("1/b.txt", "x"), ("2/z.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    clip::clear();
    support::right_flick(icon(h, 0), icon(h, 1));
    let copied = menu::open() && menu::pick(&["Copy"]);
    sleep(500);
    let names = clip::names();
    check(f, copied && names == ["a.txt"], &format!("a right click acts on the icon it was made on ({copied}, {names:?})"));
    support::right_flick(half(h, true), (half(h, false).0, icon(h, 0).1));
    let opened = menu::open();
    menu::close();
    let tab = shown(h);
    check(f, opened && tab == ["z.txt"], &format!("and on the tab it was made on ({opened}, {tab:?})"));
    r.quit();
}

pub fn held_arrow(f: &mut Fails) {
    let extra = json!({"browse": true, "custom": ["Browse", "AutoHeight"]});
    let tabs = json!([files_tab(1, "One"), files_tab(2, "Two")]);
    let cfg = json!({"fences": [fence(1, (120, 160), (440, 240), tabs, extra)]});
    let mut r = Run::new("held", cfg, &[("1/box/in.txt", "x"), ("2/z.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    support::double_click(icon(h, 0));
    let inside = wait(5, || shown(h) == ["in.txt"]);
    let b = rect(h);
    point((b.left + scale(30), title(h).1));
    sleep(300);
    press(true);
    sleep(900);
    press(false);
    let back = wait(4, || shown(h) == ["box"]);
    let at = rect(h);
    check(
        f,
        inside && back && at == b,
        &format!("a slow press on the back arrow goes back (inside {inside}, back {back}, moved {})", at != b),
    );
    r.quit();
}

pub fn alert_after_the_fences(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mark = env::temp_dir().join(format!("rdi-a21-mark-{}", std::process::id()));
    let cfg = json!({"auto_sort": true, "keep_on_desktop": false, "fences": [fence(1, (300, 200), (340, 240), json!([files_tab(1, "F")]), json!({}))]});
    let mut r = Run::new("alert", cfg, &[("1/a.txt", "x")], &[REAL[0], ("RDI_BLIND", mark.to_str().unwrap())]);
    let pid = r.start();
    let before = r.hwnd(1);
    fs::write(&mark, "x").unwrap();
    explorer_restarted(pid);
    let told = wait(8, || !dialogs(pid).is_empty());
    let now = r.hwnd(1);
    check(
        f,
        told && !now.is_invalid() && now != before,
        &format!("the fences are placed again before a message asks for a click (message {told}, rebuilt {})", now != before),
    );
    answer(pid, &[VK_RETURN]);
    let _ = fs::remove_file(&mark);
    r.quit();
}

pub fn area_reserved_for_a_while(f: &mut Fails) {
    if !safe() {
        return;
    }
    let w = work();
    let at = |id: u64, y: i32| fence(id, (300, y), (300, 240), json!([files_tab(id, &format!("R{id}"))]), json!({"rolled": true}));
    let mut r = Run::new("reserved", json!({"fences": [at(1, 10), at(2, 50), at(3, 90)]}), &[("1/a.txt", "x")], &[]);
    r.start();
    point((w.right - scale(40), w.bottom - scale(40)));
    let tops = |r: &Run| [1, 2, 3].map(|id| r.cfg(id)["y"].as_i64().unwrap_or(-1));
    let start = tops(&r);
    let bar = support::reserve(130);
    let reserved = wait(6, || work().top > w.top);
    sleep(4000);
    let (during, low) = (tops(&r), work().top as i64);
    drop(bar);
    let freed = wait(6, || work().top == w.top);
    sleep(4000);
    r.quit();
    let after = tops(&r);
    check(
        f,
        reserved && freed && after == start,
        &format!("an edge reserved for a while moves no fence for good ({reserved} {freed}, {start:?} then {during:?} then {after:?})"),
    );
    check(f, during.iter().all(|y| *y >= low), &format!("and no title stays under it meanwhile ({during:?}, free from {low})"));
}

fn old_desktop(tag: &str, n: usize) -> (PathBuf, Vec<PathBuf>, Vec<Value>) {
    let old = env::temp_dir().join(format!("rdi-a21-{tag}-{}", std::process::id()));
    fs::create_dir_all(&old).unwrap();
    let files: Vec<PathBuf> = (0..n).map(|i| old.join(format!("rdie2e-{tag}{i}-{}.rdie2e", std::process::id()))).collect();
    files.iter().for_each(|p| fs::write(p, "x").unwrap());
    let pins = files.iter().map(|p| json!({"path": p, "id": 0})).collect();
    (old, files, pins)
}

pub fn old_pin_to_a_portal(f: &mut Fails) {
    if !safe() {
        return;
    }
    let (old, files, pins) = old_desktop("portal", 2);
    let far = old.join("far");
    fs::create_dir_all(&far).unwrap();
    let of = |id: u64, x: i32, tab: Value| fence(id, (x, 200), (380, 260), json!([tab]), json!({}));
    let from = of(1, 700, json!({"id": 1, "title": "Pins", "pins": pins}));
    let to = of(2, 260, json!({"id": 2, "title": "Far", "portal": far}));
    let mut r = Run::new("oldpin", json!({"keep_on_desktop": true, "fences": [from, to]}), &[], &REAL);
    r.start();
    sleep(1500);
    let b = rect(r.hwnd(2));
    support::drag(icon(r.hwnd(1), 0), (b.right - scale(60), b.bottom - scale(60)));
    let names = || fs::read_dir(&far).map_or(vec![], |d| d.flatten().map(|e| e.path()).collect::<Vec<_>>());
    let moved = wait(6, || names().len() == 1 && !files[0].exists());
    sleep(5000);
    let pins = r.cfg(1)["tabs"][0]["pins"].as_array().map_or(0, |a| a.len());
    check(
        f,
        moved && pins == 1,
        &format!("a file of the old Desktop dropped on a portal moves there (moved {moved}, {pins} pins, {:?})", names()),
    );
    r.quit();
    let _ = fs::remove_dir_all(old);
}

pub fn import_without_the_old_pins(f: &mut Fails) {
    if !safe() {
        return;
    }
    let (old, files, pins) = old_desktop("import", 2);
    let export = old.join("export.json");
    let pick = export.to_string_lossy().into_owned();
    let of = |id: u64, x: i32, pins: &[Value]| {
        fence(id, (x, 300), (300, 200), json!([{"id": id, "title": format!("I{id}"), "pins": pins}]), json!({}))
    };
    let cfg = json!({"keep_on_desktop": true, "fences": [of(1, 40, &pins[..1]), of(2, 380, &pins[1..])]});
    let mut r = Run::new("adopt", cfg, &[], &[REAL[0], ("RDI_PICK", &pick)]);
    let pid = r.start();
    let mut other = saved(&r.data);
    other["fences"].as_array_mut().unwrap().truncate(1);
    fs::write(&export, serde_json::to_vec(&other).unwrap()).unwrap();
    support::tray(pid, WM_LBUTTONDBLCLK);
    let set = support::poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()).unwrap_or_default();
    focus(set);
    let row = settings::page(set, &r.data, "General") && settings::row(set, &r.data, "Import a configuration", false);
    for _ in 0..2 {
        answer(pid, &[VK_RETURN]);
        sleep(700);
    }
    let desk = |i: usize| desk::desktop().join(files[i].file_name().unwrap());
    let back = wait(8, || desk(1).exists());
    let kept = files[0].exists() && !desk(0).exists();
    check(
        f,
        row && back && kept,
        &format!("an import that drops a fence brings its old Desktop files back (asked {row}, back {back}, the other kept {kept})"),
    );
    r.quit();
    (0..2).for_each(|i| _ = fs::remove_file(desk(i)));
    let _ = fs::remove_dir_all(old);
}

pub fn held_icon(f: &mut Fails) {
    let mut r = three("holdicon");
    r.env.push(("RDI_PERF".into(), "1".into()));
    r.start();
    let t0 = perf::now();
    point(icon(r.hwnd(1), 0));
    sleep(200);
    press(true);
    sleep(1200);
    press(false);
    sleep(800);
    let span = (t0, perf::now());
    r.quit();
    sleep(300);
    let drags = perf::count(&perf::log(&r.data), "drag.enter", None, span);
    check(f, drags == 0, &format!("an icon held without moving is not a drag ({drags} drags)"));
}
