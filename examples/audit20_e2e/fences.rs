use super::*;
use support::{double_click, poll, right_click, type_text, wheel_by};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::*,
};

fn tab(h: HWND, i: i32) -> (i32, i32) {
    let r = rect(h);
    (r.left + (r.right - r.left) * (1 + 2 * i) / 4, r.top + scale(support::bar_h()) / 2)
}

fn two_tabs() -> Value {
    let extra = json!({"browse": true, "custom": ["Browse", "AutoHeight"]});
    fence(1, (80, 120), (440, 260), json!([{"id": 1, "title": "One"}, {"id": 2, "title": "Two"}]), extra)
}

pub fn switch_while_browsing(f: &mut Fails) {
    let many: Vec<String> = (0..9).map(|i| format!("2/f{i}.txt")).collect();
    let files: Vec<(&str, &str)> =
        ["1/Sub/in.txt", "1/a.txt"].into_iter().chain(many.iter().map(String::as_str)).map(|p| (p, "x")).collect();
    let mut tabs = two_tabs();
    tabs["auto_height"] = json!(true);
    let mut r = Run::new("browse", json!({"fences": [tabs]}), &files, &[("RDI_TOP", "1")]);
    r.start();
    let h = r.hwnd(1);
    let settled = || {
        away();
        sleep(500);
        dump(&r.dumps, 1)
    };
    let one = settled();
    click(tab(h, 1));
    sleep(700);
    let two = settled();
    click(tab(h, 0));
    sleep(700);
    double_click(icon(h, 1));
    sleep(1200);
    let sub = settled();
    focus(h);
    chord(&[VK_CONTROL, VK_TAB]);
    sleep(900);
    let after = settled();
    let changed = one.is_some() && one != two && sub != one && sub != two;
    check(f, changed && after == two, "leaving an open folder for another tab draws that tab at once");
    r.quit();
}

pub fn menus_of_two_fences(f: &mut Fails) {
    let of = |id: u64, x: i32| fence(id, (x, 120), (340, 240), json!([{"id": id, "title": format!("F{id}")}]), json!({}));
    let cfg = json!({"fences": [of(1, 80), of(2, 900)]});
    let mut r = Run::new("select", cfg, &[("1/a.txt", "x"), ("2/b.txt", "x")], &[("RDI_TOP", "1")]);
    r.start();
    away();
    let rest = dump(&r.dumps, 1);
    right_click(icon(r.hwnd(1), 0));
    let first = menu::open();
    sleep(500);
    let lit = dump(&r.dumps, 1);
    right_click(icon(r.hwnd(2), 0));
    sleep(1200);
    let second = menu::open();
    menu::close();
    away();
    let same = wait(3, || dump(&r.dumps, 1) == rest);
    check(f, first && second && lit != rest && same, "the menu of an icon in another fence clears the selection of the first fence");
    r.quit();
}

pub fn revealed_side_bar(f: &mut Fails) {
    let extra = json!({"vertical": true, "borderless": true, "auto_height": true, "custom": ["Borderless"]});
    let cfg = json!({"fences": [fence(1, (300, 200), (340, 260), json!([{"id": 1, "title": "Side"}]), extra)]});
    let mut r = Run::new("side", cfg, &[("1/a.txt", "x"), ("1/b.txt", "x"), ("1/c.txt", "x")], &[("RDI_TOP", "1")]);
    let pid = r.start();
    let h = windows(pid, "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    away();
    let rest = rect(h);
    let mid = (rest.top + rest.bottom) / 2;
    point((rest.right - scale(30), mid));
    sleep(500);
    point((rest.left + 1, mid));
    let out = wait(3, || rect(h).left < rest.left - scale(20));
    sleep(900);
    focus(h);
    chord(&[VK_CONTROL, VK_F]);
    sleep(700);
    let shown = rect(h);
    let (before, after) = (height(rest), height(shown));
    check(
        f,
        out && (after - before).abs() <= 2,
        &format!("searching in a side bar shown outside its fence does not change the length of the fence ({before} then {after} px)"),
    );
    r.quit();
}

pub fn moved_by_windows(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (300, 300), (340, 240), json!([{"id": 1, "title": "Stay"}]), json!({}))]});
    let mut r = Run::new("moved", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let h = r.hwnd(1);
    let home = rect(h);
    let to = (home.left - scale(200), home.top - scale(150));
    let _ = unsafe { SetWindowPos(h, None, to.0, to.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    sleep(500);
    let strayed = rect(h) != home;
    for t in support::trays(pid) {
        let _ = unsafe { PostMessageW(Some(t), WM_DISPLAYCHANGE, WPARAM(32), LPARAM(0)) };
    }
    let back = wait(6, || rect(h) == home);
    check(f, strayed && back, "a fence Windows moved while the screens changed goes back to its place");
    r.quit();
}

pub fn touchpad(f: &mut Fails) {
    let names: Vec<String> = (0..40).map(|i| format!("1/f{i:02}.txt")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "x")).collect();
    let cfg = json!({"fences": [fence(1, (80, 120), (340, 260), json!([{"id": 1, "title": "Many"}]), json!({}))]});
    let mut r = Run::new("wheel", cfg, &files, &[("RDI_TOP", "1")]);
    r.start();
    let b = rect(r.hwnd(1));
    point((b.right - scale(20), b.bottom - scale(20)));
    sleep(500);
    let top = dump(&r.dumps, 1);
    wheel_by(-120);
    sleep(700);
    let notch = dump(&r.dumps, 1);
    wheel_by(120);
    sleep(700);
    let back = dump(&r.dumps, 1) == top;
    (0..120).for_each(|_| wheel_by(-1));
    sleep(700);
    let slow = dump(&r.dumps, 1);
    check(f, back && top != notch && slow == notch, "a very slow touchpad scroll moves a fence as far as one notch of a wheel");
    r.quit();
}

pub fn emoji(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (80, 120), (340, 260), json!([{"id": 1, "title": "Smile"}]), json!({}))]});
    let mut r = Run::new("emoji", cfg, &[("1/😀 fun.txt", "x"), ("1/other.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    let all = shown(h);
    chord(&[VK_CONTROL, VK_F]);
    type_text("😀");
    sleep(600);
    let got = shown(h);
    check(
        f,
        all.len() == 2 && got == ["😀 fun.txt"],
        &format!("an emoji typed in the search field finds the files that have it ({got:?})"),
    );
    r.quit();
}

fn names(d: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(d).map_or(vec![], |d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
    v.sort();
    v
}

pub fn rename_then_switch(f: &mut Fails) {
    let files = [("1/Sub/in.url", "x"), ("1/a.url", "x"), ("2/b.txt", "x")];
    let mut r = Run::new("rename", json!({"fences": [two_tabs()]}), &files, &[]);
    let pid = r.start();
    let (h, dir) = (r.hwnd(1), r.data.join("fences").join("1"));
    let begin = |i: i32, name: &str| {
        click(icon(h, i));
        sleep(700);
        chord(&[VK_F2]);
        let open = wait(3, || !windows(pid, "Edit").is_empty());
        chord(&[VK_CONTROL, VK_A]);
        type_text(name);
        open
    };
    let open = begin(0, "first");
    click(tab(h, 1));
    sleep(1000);
    let got = names(&dir);
    check(f, open && got == ["Sub", "first.url"], &format!("a file renamed when another tab is clicked keeps its extension ({got:?})"));
    click(tab(h, 0));
    sleep(800);
    double_click(icon(h, 1));
    sleep(1200);
    let open = begin(0, "second");
    let b = rect(h);
    click((b.left + scale(40), b.top + scale(support::bar_h()) / 2));
    sleep(1000);
    let got = names(&dir.join("Sub"));
    check(f, open && got == ["second.url"], &format!("and so does one renamed when the back arrow is clicked ({got:?})"));
    r.quit();
}

pub fn other_screen(f: &mut Fails) {
    let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    if left >= 0 {
        return println!("      skipped: no screen on the left");
    }
    let mut look = fence(1, (0, 0), (340, 240), json!([{"id": 1, "title": "Glass"}]), json!({"glass": true, "opacity": 40}));
    look["custom"] = json!(["AutoHeight", "Glass", "Opacity"]);
    (look["x"], look["y"]) = (json!(left + 300), json!(300));
    let mut r = Run::new("wall", json!({"fences": [look]}), &[("1/a.txt", "x")], &[("RDI_TOP", "1")]);
    r.start();
    let seen = poll(5, || dump(&r.dumps, 1));
    let colors = seen.map_or(0, |(w, h, px)| {
        let body = (h * 3 / 4..h - 12).flat_map(|y| (12..w - 12).map(move |x| (y * w + x) as usize));
        body.filter_map(|i| px.get(i)).collect::<std::collections::HashSet<_>>().len()
    });
    check(f, colors > 8, &format!("Glass shows the wallpaper of a screen that is not the main one ({colors} colors)"));
    r.quit();
}
