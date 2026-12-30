use super::*;
use std::process::Command;
use support::{app, apps::reg, clip, drag, fences, right_click, source, uncover};

const VERB: &str = r"HKCU\Software\Classes\InternetShortcut\shell\RustDesktopIcons.Media";
const LABEL: &str = "Open with Rust Desktop Icons";

struct Entry;

impl Entry {
    fn new() -> Option<Entry> {
        if Command::new("reg").args(["query", VERB]).output().is_ok_and(|o| o.status.success()) {
            println!("      the program is installed on this PC: skipped");
            return None;
        }
        reg(&["add", VERB, "/v", "MUIVerb", "/d", LABEL, "/f"]);
        reg(&["add", &format!(r"{VERB}\command"), "/ve", "/d", "cmd.exe /c exit", "/f"]);
        Some(Entry)
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        reg(&["delete", VERB, "/f"]);
    }
}

pub fn dropped(f: &mut Fails) {
    let (empty, asked) = (json!([media(1, "Trip", json!([]), json!({}))]), files().join("c-blue.jpg"));
    let r = start("given", json!([fence(1, (120, 120), (400, 300), empty, bare())]), &[("RDI_PICK", &asked.to_string_lossy())]);
    let h = r.hwnd(1);
    let count = || tab_of(&r, 1)["from"].as_array().map_or(0, Vec::len);
    click(center(h));
    check(f, turns(h, BLUE, 5) && count() == 1, "a click on an empty fence asks for photos and shows them");
    chord(&[VK_CONTROL, VK_Z]);
    let undone = wait(3, || count() == 0);
    let h = r.hwnd(1);
    check(f, undone && wait(3, || !is(h, BLUE)), "Ctrl+Z takes them out again");
    let (left, top) = (scale(620), scale(160));
    let from =
        |name: &str| source::explorer(RECT { left, top, right: left + scale(200), bottom: top + scale(140) }, &[&files().join(name)]);
    let other = from("a-red.jpg");
    sleep(400);
    drag(center(other), center(h));
    uncover(other);
    check(
        f,
        turns(h, RED, 5) && count() == 1 && files().join("a-red.jpg").exists(),
        "a dropped photo is shown, its file stays where it is",
    );
    clip::set_files(&[&files().join("b-green.jpg")]);
    click((rect(h).left + scale(60), rect(h).top + scale(40)));
    sleep(600);
    chord(&[VK_CONTROL, VK_V]);
    check(f, turns(h, GREEN, 5) && count() == 2, "a pasted photo is added and shown");
    let other = from("film.mp4");
    sleep(400);
    drag(center(other), center(h));
    uncover(other);
    let (taken, played) = (wait(4, || count() == 3), wait(12, || is(h, RED)));
    let (decks, seen) = (windows(0, DECK).len(), color(h));
    let said = format!("a dropped video plays in the same fence (taken {taken}, played {played}: {seen:?}, {decks} controls)");
    check(f, taken && played && decks < 2, &said);
}

fn show(r: &Run, name: &str) {
    let dumps = r.dumps.to_string_lossy().into_owned();
    let _ = app(&r.root, &[("RDI_DUMP", &dumps)], &["--show", &files().join(name).to_string_lossy()]).wait();
}

fn newest(r: &Run, known: &[isize]) -> Option<HWND> {
    poll(8, || windows(r.pid(), FENCE).into_iter().find(|h| !known.contains(&(h.0 as isize))))
}

pub fn shown(f: &mut Fails) {
    let r = start("shown", json!([fence(1, (120, 120), (400, 300), json!([{"id": 1, "title": "Files"}]), json!({}))]), &[]);
    let known: Vec<isize> = windows(r.pid(), FENCE).iter().map(|h| h.0 as isize).collect();
    show(&r, "b-green.jpg");
    let Some(h) = newest(&r, &known) else { return check(f, false, "opening a photo with the program shows it in a new fence") };
    sleep(800);
    let b = rect(h);
    let shape = (b.right - b.left) as f32 / height(b) as f32;
    check(
        f,
        is(h, GREEN) && topmost(h) && (shape - 4. / 3.).abs() < 0.05,
        &format!("a photo opened with the program comes above the windows, in its own shape ({shape:.2})"),
    );
    let c = center(h);
    glide((c.0 - 20, c.1), c);
    click((b.right - scale(21), b.top + scale(21)));
    check(f, wait(4, || fences(r.pid()).len() == 1), "its cross closes it for good");
    show(&r, "film.mp4");
    let Some(h) = newest(&r, &known) else { return check(f, false, "opening a video with the program plays it") };
    check(f, turns(h, RED, 8) || is(h, GREEN), &format!("opening a video with the program plays it ({:?})", color(h)));
    let b = rect(h);
    let shape = (b.right - b.left) as f32 / height(b) as f32;
    check(f, (shape - 16. / 9.).abs() < 0.05, &format!("its fence takes the shape of the video ({shape:.2})"));
    let kept = poll(3, || support::saved(&r.data)["fences"].as_array().filter(|a| a.len() == 2).cloned()).is_some();
    check(f, kept && deck(h, -1) && wait(4, || fences(r.pid()).len() == 1), "the cross of the controls closes the video for good");
}

pub fn links(f: &mut Fails) {
    let Some(_entry) = Entry::new() else { return };
    let url = |u: &str| format!("[InternetShortcut]\r\nURL={u}\r\n");
    let (cam, page) = (url("rtsp://127.0.0.1:9/cam"), url("https://example.com/page"));
    let tabs = json!([{"id": 1, "title": "Links"}]);
    let cfg = json!({"fences": [fence(1, (120, 120), (400, 300), tabs, json!({}))], "short": {"on": false}});
    let mut r = Run::new("links", cfg, &[("1/cam.url", &cam), ("1/page.url", &page)], &[]);
    away();
    r.start();
    let h = r.hwnd(1);
    let known: Vec<isize> = windows(r.pid(), FENCE).iter().map(|h| h.0 as isize).collect();
    let entries = |i: i32| {
        right_click(icon(h, i));
        wait(8, menu::open);
        sleep(600);
        menu::entries()
    };
    let has = |all: &[String]| all.iter().any(|e| e == LABEL);
    let all = entries(1);
    menu::close();
    check(f, all.len() > 4 && !has(&all), &format!("the Windows menu of a web page has no entry for media fences ({} entries)", all.len()));
    let all = entries(0);
    check(f, has(&all) && menu::pick(&[LABEL]), "the one of a camera has it");
    let made = newest(&r, &known).is_some();
    let kept = || support::saved(&r.data)["fences"].to_string().contains("rtsp://127.0.0.1:9/cam");
    check(f, made && wait(3, kept), "and opens it in a fence of its own");
    menu::close();
}
