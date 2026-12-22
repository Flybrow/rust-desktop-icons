use super::*;
use support::type_text;

fn note(tag: &str, text: &str) -> Run {
    let cfg = json!({"fences": [fence(1, (200, 160), (420, 240), json!([{"id": 1, "title": "Note", "note": text}]), json!({}))]});
    Run::new(tag, cfg, &[], &[])
}

fn text(r: &Run) -> String {
    r.cfg(1)["tabs"][0]["note"].as_str().unwrap_or_default().to_string()
}

pub fn arabic(f: &mut Fails) {
    let word = "\u{645}\u{631}\u{62d}\u{628}\u{627}";
    let mut r = note("arabic", word);
    r.start();
    let h = r.hwnd(1);
    let b = rect(h);
    let line = b.top + scale(support::bar_h() + 20);
    click((b.right - scale(12), line));
    sleep(700);
    let line = line + scale(32);
    click((b.right - scale(12), line));
    sleep(200);
    type_text("\u{628}");
    chord(&[VK_LEFT]);
    type_text("\u{62a}");
    sleep(300);
    if let Ok(dir) = env::var("KEEP_DUMPS") {
        let _ = fs::create_dir_all(&dir);
        support::capture(&rect(h), &std::path::Path::new(&dir).join("arabic.bmp"));
    }
    chord(&[VK_CONTROL, VK_RETURN]);
    let want = "\u{628}\u{645}\u{62a}\u{631}\u{62d}\u{628}\u{627}";
    let ok = wait(4, || text(&r) == want);
    check(f, ok, &format!("in an Arabic note a click on the right goes to the first letter and Left goes on from there ({:?})", text(&r)));
    r.quit();
}

pub fn erased_letters(f: &mut Fails) {
    let mut r = note("erase", "keep this");
    r.start();
    let b = rect(r.hwnd(1));
    click(((b.left + b.right) / 2, b.bottom - scale(30)));
    sleep(700);
    (0..5).for_each(|_| chord(&[VK_BACK]));
    let erased = wait(4, || text(&r) == "keep");
    chord(&[VK_CONTROL, VK_Z]);
    chord(&[VK_CONTROL, VK_RETURN]);
    let ok = wait(4, || text(&r) == "keep this");
    check(f, erased && ok, &format!("one Ctrl+Z brings back letters erased one by one (erased {erased}, then {:?})", text(&r)));
    r.quit();
}

fn body_menu(h: HWND, path: &[&str]) -> bool {
    let b = rect(h);
    support::right_click((b.right - scale(30), b.bottom - scale(30)));
    menu::open() && menu::pick(path)
}

fn pair(tag: &str, first: Value) -> Run {
    let of = |id: u64, x: i32, tab: Value| fence(id, (x, 160), (380, 240), json!([tab]), json!({}));
    let cfg = json!({"fences": [of(1, 60, first), of(2, 600, json!({"id": 2, "title": "B"}))]});
    let mut r = Run::new(tag, cfg, &[("2/b.txt", "x")], &[]);
    r.start();
    r
}

fn locked(r: &Run) -> bool {
    r.cfg(2)["locked"] == true
}

pub fn undo_from_the_menu(f: &mut Fails) {
    let mut r = pair("notemenu", json!({"id": 1, "title": "Note", "note": "old"}));
    let write = |r: &Run, t: &str| {
        let b = rect(r.hwnd(1));
        click(((b.left + b.right) / 2, b.bottom - scale(60)));
        sleep(700);
        type_text(t);
    };
    write(&r, " first");
    let offered = body_menu(r.hwnd(1), &["Undo"]);
    sleep(1000);
    check(f, offered && text(&r) == "old", &format!("Undo is offered for the very first thing written ({offered}, {:?})", text(&r)));
    let before = body_menu(r.hwnd(2), &["Lock position"]) && wait(4, || locked(&r));
    write(&r, " and new");
    sleep(2600);
    type_text(" words");
    let undone = body_menu(r.hwnd(1), &["Undo"]);
    sleep(1500);
    let (kept, back) = (locked(&r), text(&r));
    check(
        f,
        before && undone && kept && back == "old",
        &format!(
            "Undo from the menu of a note takes back what was just typed, nothing older (locked {before} then {kept}, {undone}, {back:?})"
        ),
    );
    r.quit();
}

pub fn new_note_undone(f: &mut Fails) {
    let mut r = pair("notenew", json!({"id": 1, "title": "N"}));
    let tabs = |r: &Run| r.cfg(1)["tabs"].as_array().map_or(0, |t| t.len());
    let before = body_menu(r.hwnd(2), &["Lock position"]) && wait(4, || locked(&r));
    let made = body_menu(r.hwnd(1), &["Add", "New note tab"]) && wait(4, || tabs(&r) == 2);
    sleep(500);
    let first = body_menu(r.hwnd(2), &["Undo"]) && wait(4, || tabs(&r) == 1);
    let second = body_menu(r.hwnd(2), &["Undo"]) && wait(4, || !locked(&r));
    sleep(500);
    check(
        f,
        before && made && first && second && tabs(&r) == 1,
        &format!("a new note taken back stays away ({before} {made} {first}, then unlocked {second}, {} tabs)", tabs(&r)),
    );
    r.quit();
}
