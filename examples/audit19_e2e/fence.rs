use super::*;
use support::{double_click, dump::dump, menu};

const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

fn tab(h: HWND, i: i32) -> (i32, i32) {
    let r = rect(h);
    (r.left + (r.right - r.left) * (1 + 2 * i) / 4, r.top + scale(support::bar_h()) / 2)
}

pub fn missing_portal(f: &mut Fails) {
    let gone = env::temp_dir().join(format!("rdi-a19-gone-{}", std::process::id()));
    let _ = fs::remove_dir_all(&gone);
    let tabs = json!([{"id": 1, "title": "Drive", "portal": gone}, {"id": 2, "title": "Files"}]);
    let cfg = json!({"fences": [fence(1, (80, 120), (340, 240), tabs, json!({}))]});
    let mut r = Run::new("tabs", cfg, &[("2/a.txt", "x")], &[("RDI_TOP", "1")]);
    r.start();
    let h = r.hwnd(1);
    away();
    let said = dump(&r.dumps, 1);
    click(tab(h, 1));
    sleep(900);
    let other = dump(&r.dumps, 1);
    click(tab(h, 0));
    sleep(900);
    away();
    let kept = wait(3, || dump(&r.dumps, 1) == said);
    check(f, said.is_some() && other != said && kept, "a portal whose folder is missing still says so after a visit to another tab");
    fs::create_dir_all(&gone).unwrap();
    fs::write(gone.join("back.txt"), "x").unwrap();
    sleep(13_000);
    let names = shown(h);
    check(f, names == ["back.txt"], &format!("and it shows its files once the folder is back ({names:?})"));
    r.quit();
    let _ = fs::remove_dir_all(&gone);
}

pub fn early_roll(f: &mut Fails) {
    let w = work();
    let mut low = fence(1, (300, 0), (340, 260), json!([{"id": 1, "title": "Low"}]), json!({"rolled": true}));
    low["y"] = json!(w.bottom - scale(70));
    let mut r = Run::new("roll", json!({"roll_ms": 500, "fences": [low]}), &[("1/a.txt", "x")], &[("RDI_TOP", "1")]);
    let pid = r.start();
    let h = windows(pid, "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    away();
    let bar = rect(h);
    let grab = ((bar.left + bar.right) / 2, (bar.top + bar.bottom) / 2);
    point(grab);
    sleep(1500);
    let open = rect(h);
    away();
    let folded = wait(3, || rect(h) == bar);
    double_click(grab);
    sleep(1500);
    let clicked = rect(h);
    away();
    sleep(800);
    let last = rect(h);
    let same = |a: RECT| (a.top - open.top).abs() <= 2 && (a.bottom - open.bottom).abs() <= 2;
    check(
        f,
        folded && height(open) > 3 * height(bar) && same(clicked) && same(last) && r.cfg(1)["rolled"] == false,
        &format!("a double click on a fence that is still opening upward leaves it where it opens ({open:?}, then {clicked:?}, {last:?})"),
    );
    r.quit();
}

pub fn filter_system(f: &mut Fails) {
    let tabs = json!([{"id": 1, "title": "Sys", "system": ["ThisPc"], "sort": "Custom", "order": ["apc.cmd", THIS_PC]}]);
    let cfg = json!({"fences": [fence(1, (80, 120), (340, 240), tabs, json!({}))]});
    let mut r = Run::new("filter", cfg, &[("1/other.txt", "x")], &[]);
    r.script("1/apc.cmd", "apc");
    r.start();
    let h = r.hwnd(1);
    let r0 = rect(h);
    click((r0.right - scale(18), r0.bottom - scale(18)));
    let explorers = || windows(0, "CabinetWClass");
    let before = explorers();
    chord(&[VK_CONTROL, VK_F]);
    support::type_text("pc");
    sleep(500);
    click(icon(h, 1));
    sleep(400);
    chord(&[VK_RETURN]);
    let opened = wait(8, || explorers().len() > before.len());
    let wrong = r.ran("apc");
    explorers().into_iter().filter(|w| !before.contains(w)).for_each(support::close);
    check(f, opened && !wrong, "Enter on a selected system icon opens it while filtering, not the first match");
    r.quit();
}

pub fn filter_browsing(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (80, 120), (440, 240), json!([{"id": 1, "title": "Top"}]),
        json!({"browse": true, "custom": ["Browse", "AutoHeight"]}))]});
    let files = [("1/Sub/in1.txt", "x"), ("1/Sub/in2.txt", "x"), ("1/zz.txt", "x")];
    let mut r = Run::new("browse", cfg, &files, &[]);
    r.start();
    let h = r.hwnd(1);
    double_click(icon(h, 0));
    sleep(1200);
    let inside = shown(h);
    chord(&[VK_CONTROL, VK_F]);
    support::type_text("in1");
    sleep(500);
    let b = rect(h);
    click((b.left + (b.right - b.left) / 6, b.top + scale(support::bar_h()) / 2));
    sleep(700);
    let after = shown(h);
    check(
        f,
        inside == ["in1.txt", "in2.txt"] && after == ["in1.txt"],
        &format!("a click in the search field keeps the open folder and the typed text ({inside:?} then {after:?})"),
    );
    r.quit();
}

pub fn move_system(f: &mut Fails) {
    let cfg = json!({"short": {"on": true}, "fences": [
        fence(1, (80, 120), (340, 240), json!([{"id": 1, "title": "From", "system": ["RecycleBin"]}]), json!({})),
        fence(2, (560, 120), (340, 240), json!([{"id": 2, "title": "Dest"}]), json!({}))]});
    let mut r = Run::new("moveto", cfg, &[], &[]);
    r.start();
    support::right_click(icon(r.hwnd(1), 0));
    let picked = menu::open() && menu::pick(&["Move to", "Dest"]);
    let of = |id: u64| r.cfg(id)["tabs"][0]["system"].as_array().map_or(0, |a| a.len());
    let moved = wait(4, || of(2) == 1 && of(1) == 0);
    check(f, picked && moved, &format!("Move to works on a system icon ({} left, {} there)", of(1), of(2)));
    r.quit();
}

pub fn keyboard_roll(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (80, 120), (340, 240), json!([{"id": 1, "title": "Keys"}]), json!({}))]});
    let mut r = Run::new("rolled", cfg, &[("1/a.txt", "x")], &[]);
    r.start();
    let h = r.hwnd(1);
    let open = rect(h);
    away();
    focus(h);
    let picked = keyed("Roll up");
    let folded = wait(4, || height(rect(h)) < height(open) / 3);
    point((open.left + scale(150), open.top + scale(support::bar_h()) / 2));
    let back = wait(3, || height(rect(h)) == height(open));
    check(f, picked && folded && back, "a fence rolled up from the keyboard opens the first time the mouse comes over it");
    r.quit();
}

pub fn small_wheel(f: &mut Fails) {
    let cfg = json!({"fences": [
        fence(1, (80, 120), (340, 240), json!([{"id": 1, "title": "Icons"}]), json!({})),
        fence(2, (560, 120), (360, 240), json!([{"id": 2, "title": "Memo", "note": "Hello"}]), json!({}))]});
    let mut r = Run::new("wheel", cfg, &[("1/a.txt", "x")], &[("RDI_TOP", "1")]);
    r.start();
    let (h, memo) = (r.hwnd(1), rect(r.hwnd(2)));
    let size = || r.cfg(1)["icon"].as_i64().unwrap_or(0);
    let spot = rect(h);
    point(((spot.left + spot.right) / 2, spot.bottom - scale(40)));
    sleep(400);
    support::hold(VK_CONTROL, true);
    support::wheel_by(30);
    sleep(500);
    let first = size();
    (0..3).for_each(|_| support::wheel_by(30));
    sleep(500);
    support::hold(VK_CONTROL, false);
    let whole = size();
    check(
        f,
        first == 48 && whole > 48,
        &format!("Ctrl + a slow touchpad scroll changes the icons one size per notch (48, {first}, {whole})"),
    );
    click(((memo.left + memo.right) / 2, memo.bottom - scale(30)));
    sleep(500);
    click((memo.left + scale(65), memo.top + scale(86)));
    let list = poll(3, || windows(0, "RdiNotePick").first().copied()).map(rect).unwrap_or_default();
    point((list.left + scale(60), list.top + scale(90)));
    sleep(500);
    let before = support::grab(&list);
    (0..4).for_each(|_| support::wheel_by(-30));
    sleep(500);
    let moved = height(list) > 0 && support::grab(&list) != before;
    chord(&[VK_ESCAPE]);
    chord(&[VK_ESCAPE]);
    check(f, moved, "a slow touchpad scroll moves the list of fonts of a note");
    r.quit();
}
