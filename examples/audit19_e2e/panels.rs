use super::*;
use support::{answer, double_click, menu, saved, settings, type_text};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, HWND_TOPMOST, SWP_NOSIZE, SetWindowPos, WM_LBUTTONDBLCLK, WM_RBUTTONUP,
};

const SEARCH: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F12];

fn find(text: &str) -> bool {
    chord(&SEARCH);
    let open = wait(3, || !windows(0, "RustDesktopIcons.Search").is_empty());
    sleep(500);
    type_text(text);
    sleep(500);
    chord(&[VK_RETURN]);
    sleep(300);
    chord(&[VK_ESCAPE]);
    open
}

pub fn search(f: &mut Fails) {
    let tabs = json!([{"id": 1, "title": "A"}, {"id": 2, "title": "B"}]);
    let cfg = json!({"search_key": {"mods": 7, "vk": 123}, "fences": [fence(1, (40, 500), (440, 260), tabs,
        json!({"browse": true, "custom": ["Browse", "AutoHeight"]}))]});
    let mut r = Run::new("search", cfg, &[("1/a.txt", "x"), ("2/Sub/deep.txt", "x")], &[]);
    ["bown", "zap1", "zap2"].iter().for_each(|n| r.script(&format!("2/{n}.cmd"), n));
    r.start();
    let w = work();
    let second = w.top + (w.bottom - w.top) / 6 + scale(56 + 6 + 48 + 24);
    point(((w.left + w.right) / 2, second));
    sleep(400);
    let open = find("zap");
    let ran = wait(10, || r.ran("zap1") || r.ran("zap2"));
    let (first, next) = (r.ran("zap1"), r.ran("zap2"));
    check(
        f,
        open && ran && first && !next,
        &format!(
            "Enter opens the first result, even with the mouse resting where the second one appears (search {open}, first {first}, second {next})"
        ),
    );
    let h = r.hwnd(1);
    let b = rect(h);
    click((b.left + (b.right - b.left) * 3 / 4, b.top + scale(support::bar_h()) / 2));
    sleep(900);
    double_click(icon(h, 0));
    sleep(1200);
    away();
    find("bown");
    check(f, wait(5, || r.ran("bown")), "the search still finds the files of a tab while a folder is open in it");
    r.quit();
}

fn other_program() -> (HWND, (i32, i32)) {
    let w = work();
    let (left, top) = (w.right - scale(420), w.top + scale(40));
    let h = support::cover(RECT { left, top, right: left + scale(400), bottom: top + scale(260) });
    sleep(700);
    (h, (left + scale(200), top + scale(130)))
}

fn settings_window(pid: u32, x: i32) -> HWND {
    support::tray(pid, WM_LBUTTONDBLCLK);
    let set = poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()).unwrap_or_default();
    let w = work();
    let _ = unsafe { SetWindowPos(set, None, w.left + scale(x), w.top + scale(10), 0, 0, SWP_NOSIZE) };
    focus(set);
    set
}

fn until(done: &dyn Fn() -> bool) -> u128 {
    let t = std::time::Instant::now();
    while !done() && t.elapsed().as_secs() < 8 {
        sleep(20);
    }
    t.elapsed().as_millis()
}

pub fn outside(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (40, 560), (340, 200), json!([{"id": 1, "title": "F"}]), json!({}))]});
    let mut r = Run::new("outside", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let (other, spot) = other_program();
    let w = work();
    click(icon(r.hwnd(1), 1));
    sleep(500);
    point((w.left + scale(700), w.top + scale(500)));
    sleep(900);
    support::tray(pid, WM_RBUTTONUP);
    let opened = menu::open();
    sleep(700);
    click(spot);
    let closed = wait(2, || menu::drawn_windows().is_empty());
    check(f, opened && closed, "a click in another program closes the tray menu");
    menu::close();
    let set = settings_window(pid, 10);
    let row = settings::page(set, &r.data, "Title bar") && settings::row(set, &r.data, "Title alignment", false);
    let list = || !windows(pid, "RustDesktopIcons.Drop").is_empty();
    let opened = row && wait(3, list);
    sleep(700);
    click(spot);
    let closed = wait(2, || !list());
    check(f, opened && closed, "a click in another program closes a list opened in the settings");
    chord(&[VK_ESCAPE]);
    let back = || {
        focus(set);
        sleep(400);
    };
    back();
    support::tray(pid, WM_RBUTTONUP);
    let opened = menu::open();
    sleep(700);
    focus(other);
    let ahead = unsafe { GetForegroundWindow() } == other;
    let ms = until(&|| menu::drawn_windows().is_empty());
    let text = format!("a program that comes to the front by itself closes the tray menu at once (in front {ahead}, {ms} ms)");
    check(f, opened && ahead && ms < 700, &text);
    menu::close();
    back();
    let opened = settings::row(set, &r.data, "Title alignment", false) && wait(3, list);
    sleep(700);
    focus(other);
    let ahead = unsafe { GetForegroundWindow() } == other;
    let ms = until(&|| !list());
    let text = format!("a program that comes to the front by itself closes an open list at once (in front {ahead}, {ms} ms)");
    check(f, opened && ahead && ms < 700, &text);
    chord(&[VK_ESCAPE]);
    support::uncover(other);
    r.quit();
}

pub fn rules(f: &mut Fails) {
    let rule = |p: &str, id: u64| json!({"pattern": p, "fence": id, "tab": id});
    let of = |id: u64, x: i32| fence(id, (x, 620), (300, 160), json!([{"id": id, "title": format!("F{id}")}]), json!({}));
    let cfg = json!({"name_rules": [rule("*.aaa", 2), rule("*.bbb", 1)], "fences": [of(1, 40), of(2, 380)]});
    let mut r = Run::new("rules", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let set = settings_window(pid, 0);
    let edit = settings::page(set, &r.data, "Sorting rules")
        && settings::row(set, &r.data, "*.aaa", false)
        && settings::choose(pid, &r.data, "Edit the name pattern");
    let prompt = poll(3, || windows(pid, support::MESSAGE).first().copied()).unwrap_or_default();
    let (area, w) = (rect(prompt), work());
    let left = w.right - (area.right - area.left) - scale(10);
    let _ = unsafe { SetWindowPos(prompt, Some(HWND_TOPMOST), left, area.top, 0, 0, SWP_NOSIZE) };
    sleep(400);
    let b = rect(r.hwnd(2));
    support::right_click((b.right - scale(30), b.bottom - scale(30)));
    let deleted = menu::open() && menu::pick(&["Delete fence"]);
    sleep(700);
    if let Some(ask) = windows(pid, support::MESSAGE).into_iter().find(|w| *w != prompt) {
        focus(ask);
        chord(&[VK_RETURN]);
    }
    let gone = wait(4, || saved(&r.data)["fences"].as_array().map_or(0, |a| a.len()) == 1);
    focus(prompt);
    chord(&[VK_CONTROL, VK_A]);
    type_text("*.new");
    chord(&[VK_RETURN]);
    sleep(700);
    let got: Vec<String> = saved(&r.data)["name_rules"]
        .as_array()
        .map_or(vec![], |a| a.iter().filter_map(|v| v["pattern"].as_str().map(String::from)).collect());
    check(
        f,
        edit && deleted && gone && got == ["*.bbb"],
        &format!("a pattern typed for a rule that went away with its fence never lands on another rule ({got:?})"),
    );
    r.quit();
}

pub fn chips(f: &mut Fails) {
    let folder = env::temp_dir().join(format!("rdi-a19-chips-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let tabs = json!([{"id": 1, "title": "P", "portal": folder, "filter": "*.aa;*.bb;*.cc;*.dd"}]);
    let mut r = Run::new("chips", json!({"fences": [fence(1, (80, 420), (340, 200), tabs, json!({}))]}), &[], &[]);
    r.start();
    let b = rect(r.hwnd(1));
    support::right_click((b.right - scale(30), b.bottom - scale(30)));
    let picked = menu::open() && menu::pick(&["Filter files"]);
    sleep(700);
    let four = wait(3, || support::dialog_items().len() == 4);
    if let Some(((_, t, right, bottom), _)) = support::dialog_items().first().cloned() {
        double_click((right - scale(18), (t + bottom) / 2));
    }
    sleep(500);
    let left: Vec<String> = support::dialog_items().into_iter().map(|i| i.1).collect();
    check(
        f,
        picked && four && left == ["*.cc", "*.dd"],
        &format!("two quick clicks on the ✕ of the filters remove two of them ({left:?})"),
    );
    chord(&[VK_ESCAPE]);
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}

pub fn cloud(f: &mut Fails) {
    let home = env::var("USERPROFILE").unwrap_or_default();
    let cfg = json!({"cloud_asked": false, "fences": [fence(1, (80, 120), (340, 200), json!([{"id": 1, "title": "F"}]), json!({}))]});
    let mut r = Run::new("cloud", cfg, &[("1/a.txt", "x")], &[("RDI_CLOUD", &home)]);
    let asks = |r: &Run| wait(10, || !support::dialogs(r.pid()).is_empty()) && support::dialog_text(r.pid()).contains("OneDrive");
    r.start();
    let first = asks(&r);
    r.quit();
    let kept = saved(&r.data)["cloud_asked"] != true;
    r.start();
    let again = asks(&r);
    check(f, first && kept && again, "quitting while the OneDrive question is open is not an answer: it is asked again");
    answer(r.pid(), &[VK_N]);
    let no = wait(5, || saved(&r.data)["cloud_asked"] == true);
    check(f, no, "and No is still remembered");
    r.quit();
}
