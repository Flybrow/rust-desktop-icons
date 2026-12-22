use super::{
    focus::{SEARCH, one},
    meanwhile::tab,
    *,
};
use std::{
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use support::{double_click, dump, type_text};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{DBT_DEVICEARRIVAL, DBT_DEVICEREMOVECOMPLETE, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_DEVICECHANGE},
};

fn slow(tag: &str, var: &str, ms: u32, tabs: Value, extra: Value, files: &[(&str, &str)]) -> Run {
    let mut cfg = json!({"fences": [fence(1, (60, 120), (360, 240), tabs, json!({}))]});
    cfg.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Run::new(tag, cfg, files, &[(var, &ms.to_string())])
}

fn beside(portal: &Path) -> Value {
    json!([{"id": 1, "title": "Zone"}, {"id": 2, "title": "Portal", "portal": portal}])
}

fn second(h: HWND) -> (i32, i32) {
    let r = rect(h);
    (r.right - (r.right - r.left) / 4, title(h).1)
}

fn folder(tag: &str) -> PathBuf {
    let d = env::temp_dir().join(format!("rdi-portal-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn has(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n == name)
}

fn appears(h: HWND, name: &str) -> Vec<String> {
    let mut names = vec![];
    wait(9, || {
        names = shown(h);
        has(&names, name)
    });
    names
}

pub fn slow_folder(f: &mut Fails) {
    let mut r = slow("slowdir", "RDI_SLOW_LOAD", 2500, tab(1, "Zone"), json!({}), &[("1/a.txt", "x")]);
    r.start();
    sleep(2500);
    let dir = r.data.join("fences").join("1");
    let writer = thread::spawn(move || {
        let t = Instant::now();
        let mut i = 0;
        while t.elapsed() < Duration::from_secs(16) {
            fs::write(dir.join(format!("n{i:02}.txt")), "x").unwrap();
            i += 1;
            sleep(350);
        }
    });
    sleep(10_000);
    let during = shown(r.hwnd(1));
    let writing = !writer.is_finished();
    check(
        f,
        writing && during.len() > 3,
        &format!("a slow folder shows its files while others keep arriving ({writing}, {} shown)", during.len()),
    );
    let _ = writer.join();
    r.quit();
}

pub fn slow_share(f: &mut Fails) {
    let tabs = beside(Path::new(r"\\localhost\C$\rdi-none"));
    let mut r = slow("lanes", "RDI_SLOW_SHARE", 20_000, tabs, json!({"still": ["Tabs"]}), &[("1/a.txt", "x"), ("1/c.txt", "x")]);
    r.start();
    fs::write(r.data.join("fences").join("1").join("b.txt"), "x").unwrap();
    sleep(4000);
    let names = shown(r.hwnd(1));
    check(f, has(&names, "b.txt"), &format!("a slow share does not hold back the other tab of its fence ({names:?})"));
    let h = r.hwnd(1);
    let ink = |r: &Run| {
        let (x0, x1, top) = (scale(12), rect(h).right - rect(h).left - scale(12), scale(support::bar_h()) + scale(6));
        dump::dump(&r.dumps, 1).map_or(0, |d| dump::edges(&d, (x0, top, x1, d.1 - scale(12))))
    };
    away();
    let before = ink(&r);
    click(second(h));
    sleep(900);
    let after = ink(&r);
    check(
        f,
        before > 100 && after < before / 4,
        &format!("the icons of the other tab leave as soon as a slow tab is chosen, animations off ({before} then {after})"),
    );
    r.quit();
}

pub fn portal_reborn(f: &mut Fails) {
    let dir = folder("reborn");
    fs::write(dir.join("first.txt"), "x").unwrap();
    let mut cfg = json!({"fences": [fence(1, (60, 120), (360, 240), beside(&dir), json!({}))]});
    cfg["short"] = json!({"on": true});
    let mut r = Run::new("reborn", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let h = r.hwnd(1);
    fs::remove_dir_all(&dir).unwrap();
    sleep(2500);
    fs::create_dir_all(&dir).unwrap();
    sleep(1000);
    click(second(h));
    sleep(1500);
    fs::write(dir.join("later.txt"), "x").unwrap();
    let names = appears(h, "later.txt");
    check(f, has(&names, "later.txt"), &format!("a portal whose folder was deleted and made again is followed again ({names:?})"));
    fs::write(dir.join("old.txt"), "x").unwrap();
    sleep(1500);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    sleep(2500);
    fs::write(dir.join("soon.txt"), "x").unwrap();
    let names = appears(h, "soon.txt");
    check(f, has(&names, "soon.txt"), &format!("and so is one replaced in an instant ({names:?})"));
    fs::remove_file(dir.join("soon.txt")).unwrap();
    sleep(1500);
    let drive = |event: u32| {
        for t in support::trays(pid) {
            unsafe { SendMessageTimeoutW(t, WM_DEVICECHANGE, WPARAM(event as usize), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None) };
        }
        sleep(2000);
    };
    fs::remove_dir(&dir).unwrap();
    drive(DBT_DEVICEREMOVECOMPLETE);
    fs::create_dir_all(&dir).unwrap();
    drive(DBT_DEVICEARRIVAL);
    fs::write(dir.join("back.txt"), "x").unwrap();
    let names = appears(h, "back.txt");
    check(f, has(&names, "back.txt"), &format!("a portal to a drive taken out and plugged in again is followed again ({names:?})"));
    r.quit();
    let _ = fs::remove_dir_all(&dir);
}

pub fn folder_opened_twice(f: &mut Fails) {
    let files = [("1/d/in.txt", "x"), ("1/e/out.txt", "x"), ("1/z.txt", "x")];
    let mut r = slow("twicein", "RDI_SLOW_LOAD", 1500, tab(1, "Zone"), json!({}), &files);
    r.start();
    sleep(1500);
    let h = r.hwnd(1);
    let mut round = |second: i32, inside: &str, what: &str| {
        double_click(icon(h, 0));
        sleep(600);
        double_click(icon(h, second));
        sleep(6000);
        let open = shown(h);
        chord(&[VK_BACK]);
        sleep(4500);
        let back = shown(h);
        check(f, open == [inside] && back.len() == 3, &format!("{what}: one Backspace comes back ({open:?} then {back:?})"));
        if back.len() != 3 {
            chord(&[VK_BACK]);
            sleep(4500);
        }
    };
    round(0, "in.txt", "a folder opened twice while it loads");
    round(1, "out.txt", "another folder opened while the first one loads");
    r.quit();
}

pub fn searched_under_a_folder(f: &mut Fails) {
    let mut r = one("beneath", json!({}), json!({}), &[("1/d/in.txt", "x"), ("1/z.txt", "x")]);
    let pid = r.start();
    let h = r.hwnd(1);
    double_click(icon(h, 0));
    sleep(1200);
    let open = shown(h);
    r.script("1/newtool.cmd", "new");
    sleep(2500);
    chord(&SEARCH);
    let searching = wait(3, || !windows(pid, "RustDesktopIcons.Search").is_empty());
    type_text("newtool");
    sleep(600);
    chord(&[VK_RETURN]);
    let ran = wait(6, || r.ran("new"));
    check(
        f,
        open == ["in.txt"] && searching && ran,
        &format!("the search finds a file added to a tab whose folder is open inside the fence ({open:?} {searching} {ran})"),
    );
    r.quit();
}
