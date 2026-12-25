use super::{
    desktop::{REAL, safe},
    outside::{on_desk, spot},
    *,
};
use support::{desk, double_click, fling, perf, settings, tray};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WM_LBUTTONDBLCLK};

fn grab(at: (i32, i32), to: (i32, i32), then: (i32, i32)) {
    point(at);
    sleep(150);
    press(true);
    sleep(150);
    glide(at, to);
    fling(to, then);
    sleep(1200);
}

pub fn fence_let_go(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (300, 160), (340, 240), json!([{"id": 1, "title": "Go"}]), json!({}))]});
    let mut r = Run::new("letgo", cfg, &[("1/a.txt", "x")], &[]);
    r.start();
    let (at, was) = (title(r.hwnd(1)), rect(r.hwnd(1)));
    let to = (at.0 + scale(140), at.1 + scale(90));
    grab(at, to, (to.0 + scale(300), to.1 + scale(120)));
    r.quit();
    let (x, y) = (r.cfg(1)["x"].as_i64().unwrap_or(0) as i32, r.cfg(1)["y"].as_i64().unwrap_or(0) as i32);
    let off = (x - was.left - scale(140), y - was.top - scale(90));
    check(f, off.0.abs() <= 2 && off.1.abs() <= 2, &format!("a fence stays where it is let go while the mouse moves on (off by {off:?})"));
}

pub fn gap_let_go(f: &mut Fails) {
    let order = ["a.txt", "b.txt", "|line|1", "c.txt"];
    let tabs = json!([{"id": 1, "title": "Gap", "sort": "Custom", "order": order}]);
    let cfg = json!({"fences": [fence(1, (300, 160), (520, 200), tabs, json!({}))]});
    let mut r = Run::new("gapgo", cfg, &[("1/a.txt", "x"), ("1/b.txt", "x"), ("1/c.txt", "x")], &[]);
    r.start();
    let (h, b) = (r.hwnd(1), rect(r.hwnd(1)));
    let first = icon(h, 0);
    grab(icon(h, 2), first, (first.0, b.bottom + scale(120)));
    r.quit();
    let now = r.cfg(1)["tabs"][0]["order"].clone();
    check(f, now[0] == "|line|1", &format!("a separator goes where it is let go while the mouse leaves the fence ({now})"));
}

pub fn icon_let_go(f: &mut Fails) {
    if !safe() {
        return;
    }
    if support::windows_10() {
        return println!("      skipped: Windows 10 drops where the mouse is now");
    }
    let (into, bin) = (on_desk("a"), on_desk("b"));
    let folder = desk::desktop().join(format!("rdie2e-box-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    [&into, &bin].iter().for_each(|p| fs::write(p, "x").unwrap());
    let name = |p: &std::path::Path| p.file_name().unwrap().to_string_lossy().into_owned();
    let pins: Vec<Value> = [&into, &bin].iter().map(|p| json!({"path": p, "id": 0})).collect();
    let tabs = json!([{"id": 1, "title": "Pins", "pins": pins, "sort": "Custom", "order": [name(&into), name(&bin)]}]);
    let cfg = json!({"keep_on_desktop": true, "fences": [fence(1, (700, 200), (440, 260), tabs, json!({}))]});
    let mut r = Run::new("icongo", cfg, &[], &REAL);
    r.start();
    sleep(1500);
    let (box_at, bin_at) = (spot(&name(&folder)).unwrap_or_default(), spot("{645FF040-5081-101B-9F08-00AA002F954E}").unwrap_or_default());
    let past = |p: (i32, i32)| (p.0 + scale(260), p.1 + scale(40));
    let h = r.hwnd(1);
    grab(icon(h, 0), box_at, past(box_at));
    let moved = wait(6, || folder.join(name(&into)).exists() && !into.exists());
    check(f, moved, &format!("an icon let go on a folder of the desktop goes into it while the mouse moves on ({box_at:?})"));
    sleep(1500);
    grab(icon(h, i32::from(!moved)), bin_at, past(bin_at));
    let gone = wait(6, || !bin.exists());
    check(f, gone, &format!("and one let go on the Recycle Bin goes to it ({bin_at:?})"));
    r.quit();
    let _ = fs::remove_dir_all(&folder);
    [into, bin].iter().for_each(|p| _ = fs::remove_file(p));
}

pub fn bar_during_a_drag(f: &mut Fails) {
    let of = |id: u64, x: i32, auto: bool| {
        let extra = json!({"borderless": true, "auto_height": auto, "custom": ["Borderless", "AutoHeight"]});
        fence(id, (x, 220), (320, 200), json!([{"id": id, "title": format!("B{id}")}]), extra)
    };
    let mut r = Run::new("sprung", json!({"fences": [of(1, 120, true), of(2, 620, false)]}), &[("1/a.txt", "x"), ("2/b.txt", "x")], &[]);
    r.start();
    let drop = |h: HWND, slow: bool| {
        let b = rect(h);
        let edge = ((b.left + b.right) / 2, b.top + 2);
        point((edge.0, b.top - scale(60)));
        sleep(400);
        point(edge);
        sleep(80);
        press(true);
        sleep(if slow { 500 } else { 60 });
        glide(edge, (edge.0, edge.1 + scale(60)));
        press(false);
        sleep(1200);
        away();
        b
    };
    let moved = drop(r.hwnd(1), true);
    let sized = drop(r.hwnd(2), true);
    r.quit();
    let read = |id: u64, k: &str| r.cfg(id)[k].as_i64().unwrap_or(0) as i32;
    let off = read(1, "y") - moved.top;
    check(
        f,
        (off - scale(60)).abs() <= 2 || off == 0,
        &format!("a fence without a title area dragged by its edge lands where it is let go (moved by {off} for {})", scale(60)),
    );
    let bottom = read(2, "y") + read(2, "h") - sized.bottom;
    check(f, bottom.abs() <= 1, &format!("and one resized by its edge keeps its other edge in place (off by {bottom})"));
}

fn first_entry(r: &Run, pid: u32) -> Option<(i32, i32)> {
    let text = fs::read_to_string(r.data.join("dropdown.items")).ok()?;
    let v: Vec<i32> = text.lines().next()?.split('\t').filter_map(|v| v.parse().ok()).collect();
    let &[_, y, row, pad, _] = &v[..] else { return None };
    Some((rect(*windows(pid, "RustDesktopIcons.Drop").first()?).right - scale(30), y + pad + row / 2))
}

pub fn age_clicked_twice(f: &mut Fails) {
    let of = |id: u64, x: i32, t: &str, extra: Value| {
        let mut tab = json!({"id": id, "title": t});
        tab.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        fence(id, (x, 160), (300, 200), json!([tab]), json!({}))
    };
    let rule = json!({"expire": {"days": 30, "fence": 2, "tab": 2}});
    let cfg = json!({"fences": [of(1, 60, "Docs", rule), of(2, 400, "Archive", json!({}))]});
    let mut r = Run::new("twice", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let days = |r: &Run| r.cfg(1)["tabs"][0]["expire"]["days"].as_i64();
    let list = || !windows(pid, "RustDesktopIcons.Drop").is_empty();
    tray(pid, WM_LBUTTONDBLCLK);
    let set = support::poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()).unwrap_or_default();
    sleep(500);
    let paged = settings::page(set, &r.data, "Sorting rules");
    let (b, keep) = (rect(set), SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    let _ = unsafe { SetWindowPos(set, None, b.left, b.top - scale(220), 0, 0, keep) };
    sleep(300);
    let opened = paged && settings::row(set, &r.data, "Docs · Older*", false) && wait(4, list);
    sleep(800);
    let at = first_entry(&r, pid).unwrap_or_default();
    point(at);
    sleep(200);
    press(true);
    press(false);
    sleep(120);
    let second = list()
        && windows(pid, "RustDesktopIcons.Drop").iter().any(|h| {
            let b = rect(*h);
            (b.left..b.right).contains(&at.0) && (b.top..b.bottom).contains(&at.1)
        });
    press(true);
    press(false);
    sleep(1200);
    let (kept, left) = (days(&r), list());
    check(
        f,
        opened && second && kept == Some(30),
        &format!("a double click on a rule's age changes nothing by itself ({opened} {second}, {kept:?} days)"),
    );
    click(first_entry(&r, pid).unwrap_or_default());
    let picked = wait(4, || days(&r).is_some_and(|d| d != 30));
    check(f, left && picked, &format!("and the ages stay listed for the next click (listed {left}, {:?} days)", days(&r)));
    r.quit();
}

pub fn portal_gone_while_inside(f: &mut Fails) {
    let root = env::temp_dir().join(format!("rdi-a21-adrift-{}", std::process::id()));
    let (gone, far) = (root.join("portal"), root.join("far"));
    fs::create_dir_all(&gone).unwrap();
    fs::create_dir_all(far.join("in")).unwrap();
    fs::write(far.join("in").join("x.txt"), "x").unwrap();
    support::link::shortcut(&far, &gone.join("Far.lnk"));
    let extra = json!({"browse": true, "custom": ["Browse", "AutoHeight"]});
    let cfg = json!({"fences": [fence(1, (300, 160), (380, 240), json!([{"id": 1, "title": "P", "portal": gone}]), extra)]});
    let mut r = Run::new("adrift", cfg, &[], &[("RDI_PERF", "1")]);
    r.start();
    let h = r.hwnd(1);
    double_click(icon(h, 0));
    let inside = wait(5, || shown(h) == ["in"]);
    fs::remove_dir_all(&gone).unwrap();
    sleep(1500);
    double_click(icon(h, 0));
    let deeper = wait(5, || shown(h) == ["x.txt"]);
    away();
    let t0 = perf::now();
    sleep(4000);
    let span = (t0, perf::now());
    r.quit();
    let n = perf::count(&perf::log(&r.data), "load", None, span);
    check(
        f,
        inside && deeper && n <= 2,
        &format!("a folder open in a fence is not read again and again once its portal is gone ({inside} {deeper}, {n} reads in 4 s)"),
    );
    let _ = fs::remove_dir_all(&root);
}
