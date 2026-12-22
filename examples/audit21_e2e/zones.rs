use super::*;
use support::fences;
use windows::Win32::Foundation::RECT;

pub fn docked(f: &mut Fails) {
    let screen = json!([{"full": [0, 0, 2560, 1440], "work": [0, 0, 2560, 1392], "dpi": 96}]);
    let mut low = fence(1, (0, 0), (300, 240), json!([{"id": 1, "title": "Low"}]), json!({"rolled": true}));
    (low["x"], low["y"], low["w"], low["h"]) = (json!(300), json!(1358), json!(300), json!(240));
    let mut side = fence(2, (0, 0), (360, 300), json!([{"id": 2, "title": "Side"}]), json!({"vertical": true, "rolled": true}));
    (side["x"], side["y"], side["w"], side["h"]) = (json!(2526), json!(200), json!(360), json!(300));
    let mut r = Run::new("docked", json!({"screens": screen, "fences": [low, side]}), &[("1/a.txt", "x"), ("2/b.txt", "x")], &[]);
    let pid = r.start();
    away();
    let (w, bar) = (work(), scale(support::bar_h()));
    let at = fences(pid);
    let below = at.iter().any(|r| (w.bottom - r.bottom).abs() <= 2 && (height(*r) - bar).abs() <= 2);
    let right = at.iter().any(|r| (w.right - r.right).abs() <= 2 && (r.right - r.left - bar).abs() <= 2);
    check(
        f,
        at.len() == 2 && below && right,
        &format!("fences docked at the bottom and on the right stay docked on a smaller screen ({at:?})"),
    );
    r.quit();
}

fn apart(a: &RECT, b: &RECT) -> bool {
    a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top
}

pub fn copy_beside(f: &mut Fails) {
    let w = work();
    let mut side = fence(1, (0, 160), (340, 260), json!([{"id": 1, "title": "Side"}]), json!({"vertical": true}));
    side["x"] = json!(w.right - scale(34));
    let mut r = Run::new("copies", json!({"fences": [side]}), &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let b = fences(pid)[0];
    support::right_click((b.left + scale(40), b.bottom - scale(30)));
    let picked = menu::open() && menu::pick(&["Duplicate"]);
    let two = wait(4, || fences(pid).len() == 2);
    sleep(600);
    let at = fences(pid);
    let clear = two && apart(&at[0], &at[1]) && at.iter().all(|r| r.right <= w.right && r.left >= w.left);
    check(f, picked && clear, &format!("the copy of a fence docked on the right opens beside it, not over it ({at:?})"));
    r.quit();
}

pub fn copy_from_the_bar(f: &mut Fails) {
    let bare = json!({"borderless": true, "custom": ["Borderless", "AutoHeight"]});
    let cfg = json!({"fences": [fence(1, (200, 300), (340, 240), json!([{"id": 1, "title": "Bare"}]), bare)]});
    let mut r = Run::new("above", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let h = windows(pid, "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    away();
    let rest = rect(h);
    let mid = (rest.left + rest.right) / 2;
    support::glide((mid, rest.top + scale(60)), (mid, rest.top + 1));
    let out = wait(3, || rect(h).top < rest.top - scale(20));
    support::right_click((mid, rest.top - scale(12)));
    let picked = menu::open() && menu::pick(&["Duplicate"]);
    let two = wait(4, || support::saved(&r.data)["fences"].as_array().is_some_and(|a| a.len() == 2));
    let cfg = support::saved(&r.data);
    let ys: Vec<i64> = cfg["fences"].as_array().map_or(vec![], |a| a.iter().filter_map(|f| f["y"].as_i64()).collect());
    check(
        f,
        out && picked && two && ys[0] == ys[1],
        &format!("a fence duplicated from its bar shown above it gets a copy at the same height (bar {out}, {ys:?})"),
    );
    r.quit();
}

fn rolled(id: u64, at: (i32, i32)) -> Value {
    fence(id, at, (340, 300), json!([{"id": id, "title": format!("R{id}")}]), json!({"rolled": true}))
}

fn unrolled(h: HWND) -> RECT {
    point(title(h));
    wait(3, || height(rect(h)) > 3 * scale(support::bar_h()));
    sleep(600);
    rect(h)
}

pub fn shrink_open(f: &mut Fails) {
    let mut r = Run::new("shrink", json!({"fences": [rolled(1, (200, 160))]}), &[("1/a.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    away();
    let open = unrolled(h);
    let edge = ((open.left + open.right) / 2, open.bottom - 2);
    support::drag(edge, (edge.0, edge.1 - scale(100)));
    sleep(500);
    away();
    sleep(800);
    let again = height(unrolled(h));
    let (was, saved) = (height(open), r.cfg(1)["h"].as_i64().unwrap_or(0) as i32);
    check(
        f,
        was - again >= scale(60) && (saved - again).abs() <= 2,
        &format!("an open rolled fence can be made smaller ({was} then {again} px, saved {saved})"),
    );
    r.quit();
}

pub fn drag_while_opening(f: &mut Fails) {
    let cfg = json!({"roll_ms": 600, "fences": [rolled(1, (200, 160))]});
    let mut r = Run::new("early", cfg, &[("1/a.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    away();
    let (home, p) = (rect(h), title(h));
    point(p);
    sleep(150);
    press(true);
    support::hop(&(1..=12).map(|i| (p.0 + scale(15) * i, p.1 + scale(5) * i)).collect::<Vec<_>>(), 25);
    sleep(700);
    let held = rect(h);
    press(false);
    sleep(700);
    let left = rect(h);
    let want = (home.left + scale(180), home.top + scale(60));
    let near = |r: RECT| (r.left - want.0).abs() <= scale(16) && (r.top - want.1).abs() <= scale(16);
    check(
        f,
        near(held) && near(left),
        &format!("a fence dragged while it opens follows the mouse and stays there ({home:?}, {held:?}, {left:?})"),
    );
    r.quit();
}

pub fn band_outside(f: &mut Fails) {
    let files = [("1/a.txt", "x"), ("1/b.txt", "x"), ("1/c.txt", "x"), ("1/d.txt", "x")];
    let mut r = Run::new("band", json!({"fences": [rolled(1, (300, 160))]}), &files, &[]);
    r.start();
    let h = r.hwnd(1);
    away();
    let open = unrolled(h);
    let from = (open.right - scale(16), open.bottom - scale(16));
    point(from);
    sleep(200);
    press(true);
    glide(from, (open.left - scale(150), open.top + scale(60)));
    sleep(1200);
    let during = height(rect(h));
    press(false);
    sleep(300);
    away();
    let folded = wait(3, || height(rect(h)) < 2 * scale(support::bar_h()));
    let was = height(open);
    check(
        f,
        during == was && folded,
        &format!("a rolled fence stays open while a selection rectangle leaves it ({was} then {during} px), and rolls up after"),
    );
    r.quit();
}

pub fn escape_with_mates(f: &mut Fails) {
    let of = |id: u64, x: i32| fence(id, (x, 200), (300, 220), json!([{"id": id, "title": format!("G{id}")}]), json!({"group": 7}));
    let mut r = Run::new("mates", json!({"fences": [of(1, 120), of(2, 480)]}), &[("1/a.txt", "x"), ("2/b.txt", "x")], &[]);
    r.start();
    let (a, b) = (r.hwnd(1), r.hwnd(2));
    let home = (rect(a), rect(b));
    let p = title(a);
    point(p);
    sleep(200);
    press(true);
    glide(p, (p.0 + scale(90), p.1 + scale(120)));
    let moved = rect(a) != home.0 && rect(b) != home.1;
    chord(&[VK_ESCAPE]);
    sleep(300);
    press(false);
    let back = wait(3, || (rect(a), rect(b)) == home);
    sleep(800);
    let still = (rect(a), rect(b)) == home;
    check(
        f,
        moved && back && still,
        &format!("Escape while a group is dragged puts every fence of the group back (moved {moved}, back {back})"),
    );
    r.quit();
}

pub fn folded_magnifier(f: &mut Fails) {
    let folder = env::temp_dir().join(format!("rdi-a21-loupe-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.txt"), "x").unwrap();
    let tabs = json!([{"id": 1, "title": "P", "portal": folder}]);
    let cfg = json!({"roll_ms": 900, "fences": [fence(1, (200, 160), (340, 300), tabs, json!({"rolled": true}))]});
    let mut r = Run::new("loupe", cfg, &[], &[]);
    r.start();
    let h = r.hwnd(1);
    away();
    let b = rect(h);
    point((b.right - scale(17), b.top + scale(support::bar_h()) / 2));
    press(true);
    press(false);
    sleep(1500);
    support::type_text("zz");
    sleep(600);
    let all = shown(h);
    check(
        f,
        all == ["a.txt"],
        &format!("a click where the magnifier will be, on a fence still rolled up, does not start a search ({all:?})"),
    );
    r.quit();
    let _ = fs::remove_dir_all(&folder);
}
