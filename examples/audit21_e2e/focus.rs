use super::{
    meanwhile::{aged, panel, tab, unmovable},
    *,
};
use support::{MESSAGE, ctrl_wheel, double_click, poll, right_click, saved, settings, type_text, windows_all};
use windows::Win32::{
    Foundation::RECT,
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible},
};

const PEEK: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F11];
pub const SEARCH: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F12];
const HIDE: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F9];

fn front() -> HWND {
    unsafe { GetForegroundWindow() }
}

fn program() -> HWND {
    let w = work();
    let h = support::cover(RECT {
        left: w.right - scale(320),
        top: w.top + scale(120),
        right: w.right - scale(40),
        bottom: w.top + scale(360),
    });
    click_on(h);
    h
}

fn click_on(h: HWND) {
    let r = rect(h);
    click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    sleep(400);
}

fn named() -> String {
    support::class(front())
}

pub fn one(tag: &str, fence_extra: Value, extra: Value, files: &[(&str, &str)]) -> Run {
    let mut cfg = json!({"short": {"on": true}, "peek_key": {"mods": 7, "vk": 122}, "search_key": {"mods": 7, "vk": 123},
        "hide_key": {"mods": 7, "vk": 120}, "fences": [fence(1, (60, 120), (360, 240), tab(1, "Zone"), fence_extra)]});
    cfg.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Run::new(tag, cfg, files, &[])
}

fn blank(h: HWND) -> (i32, i32) {
    let r = rect(h);
    (r.right - scale(30), r.bottom - scale(30))
}

pub fn after_a_peek(f: &mut Fails) {
    let mut r = one("peekback", json!({}), json!({}), &[("1/a.txt", "x")]);
    let pid = r.start();
    let other = program();
    let mut round = |how: &str, end: &dyn Fn()| {
        let before = front() == other;
        chord(&PEEK);
        let up = wait(3, || !windows_all(pid, "RustDesktopIcons.Overlay").is_empty()) && wait(2, || named() == "RustDesktopIcons.Fence");
        let held = named();
        end();
        let down = wait(3, || windows_all(pid, "RustDesktopIcons.Overlay").is_empty());
        sleep(400);
        let back = front() == other;
        check(
            f,
            before && up && down && back,
            &format!("the keyboard goes back to the program after a peek {how} ({before} {up} {held}, {down} {back}, now {})", named()),
        );
        click_on(other);
    };
    round("ended by Esc", &|| chord(&[VK_ESCAPE]));
    round("ended by its shortcut", &|| chord(&PEEK));
    let w = work();
    round("ended by a click outside", &|| click((w.left + scale(700), w.bottom - scale(60))));
    chord(&PEEK);
    let up = wait(3, || !windows_all(pid, "RustDesktopIcons.Overlay").is_empty());
    let set = panel(pid);
    let ended = wait(3, || windows_all(pid, "RustDesktopIcons.Overlay").is_empty());
    support::close(set);
    sleep(400);
    click(blank(r.hwnd(1)));
    sleep(400);
    let ours = named();
    chord(&HIDE);
    let hidden = wait(3, || windows(pid, "RustDesktopIcons.Fence").is_empty());
    sleep(400);
    let quiet = front() != other;
    chord(&HIDE);
    check(
        f,
        up && ended && ours == "RustDesktopIcons.Fence" && hidden && quiet,
        &format!("Hide all long after a peek brings no old window back ({up} {ended} {ours} {hidden} {quiet}, now {})", named()),
    );
    support::uncover(other);
    r.quit();
}

pub fn undo_twice(f: &mut Fails) {
    let mut r = one("undotwice", json!({}), json!({}), &[("1/a.txt", "x")]);
    r.start();
    let at = |r: &Run| (r.cfg(1)["x"].as_i64().unwrap_or(0), r.cfg(1)["y"].as_i64().unwrap_or(0));
    let start = at(&r);
    let mut places = vec![];
    for _ in 0..2 {
        let (x, y) = title(r.hwnd(1));
        let was = at(&r);
        support::drag((x, y), (x + scale(140), y + scale(90)));
        wait(3, || at(&r) != was);
        places.push(at(&r));
    }
    click(blank(r.hwnd(1)));
    sleep(400);
    let held = front() == r.hwnd(1);
    chord(&[VK_CONTROL, VK_Z]);
    let first = wait(4, || at(&r) == places[0]);
    sleep(900);
    chord(&[VK_CONTROL, VK_Z]);
    let second = wait(4, || at(&r) == start);
    check(
        f,
        held && first && second,
        &format!("Ctrl+Z twice takes back two actions ({start:?} {places:?}, {held} {first} {second}, now {:?})", at(&r)),
    );
    r.quit();
}

pub fn keys_after_a_menu(f: &mut Fails) {
    let mut r = one("menukeys", json!({}), json!({}), &[("1/a.txt", "x")]);
    let pid = r.start();
    let h = r.hwnd(1);
    let edit = || wait(2, || !windows(pid, "Edit").is_empty());
    click(icon(h, 0));
    sleep(700);
    chord(&[VK_SHIFT, VK_F10]);
    let short = menu::open();
    chord(&[VK_ESCAPE]);
    sleep(400);
    chord(&[VK_F2]);
    let renaming = edit();
    chord(&[VK_ESCAPE]);
    sleep(300);
    check(f, short && renaming, &format!("the keys reach the fence after its menu closes ({short} {renaming})"));
    right_click(blank(h));
    let opened = menu::open() && menu::pick(&["Lock icons"]) && wait(3, || r.cfg(1)["lock_items"] == true);
    sleep(300);
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(3, || r.cfg(1)["lock_items"] != true);
    check(f, opened && undone, &format!("Ctrl+Z right after a menu action takes it back ({opened} {undone})"));
    let other = program();
    chord(&SEARCH);
    let searching = wait(3, || !windows(pid, "RustDesktopIcons.Search").is_empty());
    right_click(title(r.hwnd(1)));
    let over = menu::open();
    sleep(500);
    chord(&[VK_ESCAPE]);
    sleep(400);
    let held = named();
    check(
        f,
        searching && over && held == "RustDesktopIcons.Fence",
        &format!("a menu opened from the search leaves the keyboard in the fence ({searching} {over}, {held})"),
    );
    support::uncover(other);
    r.quit();
}

pub fn alert_while_writing(f: &mut Fails) {
    let mut r = aged("writing", &[]);
    let cfg = r.data.join("config.json");
    let mut v = saved(&r.data);
    v["fences"].as_array_mut().unwrap().push(fence(3, (480, 120), (360, 240), json!([{"id": 9, "title": "Note", "note": ""}]), json!({})));
    fs::write(&cfg, v.to_string()).unwrap();
    let pid = r.start();
    unmovable(&r);
    let b = rect(r.hwnd(3));
    click(((b.left + b.right) / 2, (b.top + b.bottom) / 2));
    sleep(500);
    let alerted = (0..60).any(|_| {
        type_text("a");
        sleep(150);
        !windows(pid, MESSAGE).is_empty()
    });
    type_text(" ok");
    sleep(500);
    let open = !windows(pid, MESSAGE).is_empty();
    sleep(2600);
    let text = r.cfg(3)["tabs"][0]["note"].as_str().unwrap_or_default().to_string();
    check(
        f,
        alerted && open && text.ends_with("a ok"),
        &format!("an alert that comes while a note is written does not take the keys (alert {alerted}, still there {open}, {text:?})"),
    );
    chord(&[VK_ESCAPE]);
    sleep(500);
    chord(&[VK_RETURN]);
    let answered = wait(3, || windows(pid, MESSAGE).is_empty());
    check(f, answered, &format!("and Escape then Enter answer it (now {})", named()));
    support::answer(pid, &[VK_RETURN]);
    r.quit();
}

pub fn alert_while_filtering(f: &mut Fails) {
    for idle in [false, true] {
        let mut r = aged("sifting", &[]);
        let pid = r.start();
        unmovable(&r);
        let h = r.hwnd(2);
        click(blank(h));
        sleep(300);
        chord(&[VK_CONTROL, VK_F]);
        sleep(200);
        type_text("a");
        let up = || !windows(pid, MESSAGE).is_empty();
        let alerted = match idle {
            true => wait(20, up),
            false => (0..90).any(|_| {
                type_text("a");
                sleep(150);
                up()
            }),
        };
        if !idle {
            type_text("a");
        }
        sleep(700);
        let (to, open) = (named(), up());
        let (what, right) = match idle {
            true => ("an alert takes the keyboard once nobody types in the filter any more", to == MESSAGE),
            false => ("an alert that comes while a filter is typed does not take the keys", front() == h),
        };
        check(f, alerted && open && right, &format!("{what} (alert {alerted}, still there {open}, the keys go to {to})"));
        support::answer(pid, &[VK_RETURN]);
        r.quit();
    }
}

pub fn home_through_our_windows(f: &mut Fails) {
    let mut r = one(
        "homeward",
        json!({"home": true, "custom": ["AutoHeight", "Home"]}),
        json!({"look": {"home": true, "browse": true}}),
        &[("1/d/in.txt", "x"), ("1/z.txt", "x")],
    );
    let pid = r.start();
    let h = r.hwnd(1);
    double_click(icon(h, 0));
    sleep(900);
    let inside = shown(h);
    let set = panel(pid);
    let through = front() == set;
    let other = program();
    sleep(600);
    support::close(set);
    sleep(400);
    let after = shown(r.hwnd(1));
    check(
        f,
        inside == ["in.txt"] && through && after.len() == 2,
        &format!("a folder open in a fence closes when the focus leaves through the settings ({inside:?}, {through}, then {after:?})"),
    );
    support::uncover(other);
    r.quit();
}

pub fn settings_beside(f: &mut Fails) {
    let mut r = one("beside", json!({}), json!({}), &[("1/a.txt", "x")]);
    let pid = r.start();
    let h = r.hwnd(1);
    right_click(blank(h));
    let set = (menu::open() && menu::pick(&["Customize…"]))
        .then(|| poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()))
        .flatten()
        .unwrap_or_default();
    let paged = settings::page(set, &r.data, "Icons");
    let line = poll(4, || settings::spot(set, &r.data, "Icon size", settings::scrolled(&r.data))).unwrap_or_default();
    let z = rect(h);
    point((z.left + scale(40), z.bottom - scale(20)));
    sleep(900);
    let size = |r: &Run| r.cfg(1)["icon"].clone();
    let own = |r: &Run| settings::has_reset(&r.data, "Icon size");
    let (was, before) = (size(&r), own(&r));
    ctrl_wheel(true);
    let grew = wait(3, || size(&r) != was);
    sleep(700);
    let ours = front() == set;
    let redrawn = own(&r);
    check(
        f,
        paged && line.0 > 0 && !before && grew && ours && redrawn,
        &format!(
            "Customize shows the icon size changed by the wheel ({paged} {line:?}, {was} then {}, in front {ours}, redrawn {redrawn})",
            size(&r)
        ),
    );
    r.quit();
}

pub fn hidden_with_a_menu(f: &mut Fails) {
    let mut r = one("menuhide", json!({}), json!({}), &[("1/a.txt", "x")]);
    let pid = r.start();
    let h = r.hwnd(1);
    right_click(blank(h));
    let open = menu::open();
    chord(&HIDE);
    let hidden = wait(3, || !unsafe { IsWindowVisible(h) }.as_bool());
    let gone = wait(2, || !menu::drawn_windows().iter().any(|w| of(*w) == pid));
    check(f, open && hidden && gone, &format!("Hide all closes the menu that is open ({open} {hidden} {gone})"));
    if !gone {
        chord(&[VK_ESCAPE]);
    }
    chord(&HIDE);
    wait(3, || unsafe { IsWindowVisible(h) }.as_bool());
    r.quit();
}

fn of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

pub fn click_after_a_rename(f: &mut Fails) {
    let mut r = one("slowname", json!({}), json!({}), &[("1/a.txt", "x")]);
    let pid = r.start();
    let h = r.hwnd(1);
    let edit = |s| wait(s, || !windows_all(pid, "Edit").is_empty());
    let (x, y) = icon(h, 0);
    let other = program();
    let mut round = |how: &str, letter: char, open: &dyn Fn()| {
        open();
        let boxed = edit(2);
        type_text(&letter.to_string().repeat(8));
        chord(&[VK_RETURN]);
        let named = wait(3, || files_of(&r, 1)[0].starts_with(letter));
        sleep(1200);
        click((x, y + scale(38)));
        let again = edit(2);
        chord(&[VK_ESCAPE]);
        sleep(300);
        check(
            f,
            boxed && named && again,
            &format!("an icon renamed {how} stays selected: one click on its name renames it again ({boxed} {named} {again})"),
        );
    };
    round("with F2", 'b', &|| {
        click((x, y));
        sleep(800);
        chord(&[VK_F2]);
    });
    click_on(other);
    round("from its menu", 'c', &|| {
        right_click((x, y));
        menu::open();
        menu::pick(&["Rename"]);
    });
    support::uncover(other);
    r.quit();
}
