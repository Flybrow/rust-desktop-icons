use super::*;
use std::{os::windows::fs::OpenOptionsExt, path::Path};
use support::{answer, desk, menu, perf};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL},
};

fn one(extra: Value) -> Value {
    let mut c = json!({"fences": [fence(1, (700, 200), (440, 260), json!([{"id": 1, "title": "Files"}]), json!({}))]});
    c.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    c
}

fn from_desktop(name: &str, to: (i32, i32)) -> bool {
    let at = || desk::positions().into_iter().find(|(p, _)| p.ends_with(name)).map(|(_, p)| desk::screen(p));
    let Some((x, y)) = poll(10, at) else { return false };
    let from = (x + scale(37), y + scale(28));
    if !support::on_desktop(from) {
        support::show_desktop();
    }
    sleep(600);
    support::drag(from, to);
    for k in 1..4 {
        sleep(300);
        support::point((to.0 + k, to.1 + k));
    }
    true
}

pub fn onto_program(f: &mut Fails) {
    let tag = std::process::id();
    let mut r = Run::new("drop", one(json!({})), &[("1/Box/inside.txt", "x")], &[("RDI_REAL_DESKTOP", "1"), ("RDI_PERF", "1")]);
    r.script("1/run.cmd", "run");
    let (prog, doc) = (format!("rdie2e-{tag}.cmd"), format!("rdie2e-{tag}.txt"));
    let here = |n: &str| desk::desktop().join(n);
    fs::write(here(&prog), "@exit\r\n").unwrap();
    fs::write(here(&doc), "x").unwrap();
    r.start();
    let (h, dir) = (r.hwnd(1), r.data.join("fences").join("1"));
    let dragged = from_desktop(&prog, icon(h, 1));
    let released = perf::now();
    let placed = wait(20, || dir.join(&prog).exists() && !here(&prog).exists());
    let after = |what: &str| perf::log(&r.data).iter().find(|l| l.2 == what).map(|l| (l.0 - released) as i64);
    println!(
        "      first drag: placed {} ms after the button went up, entered {:?} ms, dropped {:?} ms",
        (perf::now() - released) as i64,
        after("drag.enter"),
        after("drag.drop")
    );
    sleep(1500);
    let started = r.ran("run");
    let inside: Vec<String> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let left = here(&prog).exists();
    let boxed = dir.join("Box").join(&prog).exists();
    check(
        f,
        dragged && placed && !started,
        &format!(
            "a program dropped on another program of a fence is placed in the fence and starts nothing (placed {placed}, started {started}, dragged {dragged}, fence {inside:?}, still on the desktop {left}, in the folder beside {boxed})"
        ),
    );
    let dragged = from_desktop(&doc, icon(h, 0));
    let filed = wait(5, || dir.join("Box").join(&doc).exists() && !here(&doc).exists());
    check(f, dragged && filed, "a file dropped on a folder of a fence still goes into that folder");
    r.quit();
    [prog, doc].iter().for_each(|n| _ = fs::remove_file(here(n)));
}

fn exclusive(p: &Path, create: bool) -> Option<fs::File> {
    fs::OpenOptions::new().read(true).write(true).create(create).truncate(false).share_mode(0).open(p).ok()
}

pub fn journal(f: &mut Fails) {
    let name = format!("rdie2e-journal-{}.rdie2e", std::process::id());
    let inside = format!("1/{name}");
    let mut r = Run::new("journal", one(json!({"keep_on_desktop": true})), &[(&inside, "x")], &[("RDI_REAL_DESKTOP", "1")]);
    let on_desk = desk::desktop().join(&name);
    let lock = exclusive(&r.data.join("config.json.tmp"), true);
    r.start();
    let moved = wait(10, || on_desk.exists());
    let warned = wait(10, || !support::dialogs(r.pid()).is_empty());
    sleep(1000);
    r.kill();
    let pinned = |r: &Run| r.cfg(1)["tabs"][0]["pins"].as_array().is_some_and(|p| p.iter().any(|p| p.to_string().contains(&name)));
    let lost = !pinned(&r);
    drop(lock);
    r.start();
    let back = wait(10, || pinned(&r));
    check(
        f,
        moved && warned && lost && back,
        &format!(
            "files moved to the desktop while the settings could not be saved are back in their fence at the next start (moved {moved}, warned {warned}, back {back})"
        ),
    );
    r.quit();
    let _ = fs::remove_file(on_desk);
}

pub fn held(f: &mut Fails) {
    let mut r = Run::new("held", one(json!({})), &[("1/a.txt", "x")], &[]);
    let icon = r.data.join("pins").join("0123456789abcdef.px");
    fs::create_dir_all(icon.parent().unwrap()).unwrap();
    fs::write(&icon, "x").unwrap();
    fs::copy(r.data.join("config.json"), r.data.join("config.json.bak")).unwrap();
    let lock = exclusive(&r.data.join("config.json"), false);
    r.start();
    let warned = wait(10, || !support::dialogs(r.pid()).is_empty());
    answer(r.pid(), &[VK_RETURN]);
    let kept = icon.exists();
    r.quit();
    drop(lock);
    check(f, warned && kept, "icons of pinned commands survive a start on the backup settings");
    r.start();
    check(f, wait(5, || !icon.exists()), "and a normal start removes the ones no command uses any more");
    r.quit();
}

pub fn clipboard(f: &mut Fails) {
    let mut r = Run::new("clip", one(json!({})), &[("1/copied.txt", "x")], &[]);
    r.start();
    click(icon(r.hwnd(1), 0));
    sleep(400);
    clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    wait(2, || !clip::names().is_empty());
    let live = clip::names();
    r.quit();
    sleep(500);
    let after = clip::names();
    check(
        f,
        live == ["copied.txt"] && after == live,
        &format!("a file copied from a fence can still be pasted after the app quits ({live:?}, then {after:?})"),
    );
}

fn answers(h: HWND) -> bool {
    unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1500, None) }.0 != 0
}

pub fn locate(f: &mut Fails) {
    let mut r = Run::new("locate", one(json!({"short": {"on": true}})), &[("1/zz.txt", "x")], &[]);
    support::shortcut(Path::new(r"\\192.0.2.10\share\far.txt"), &r.data.join("fences").join("1").join("far.lnk"));
    r.start();
    let h = r.hwnd(1);
    support::right_click(icon(h, 0));
    let picked = menu::open() && menu::pick(&["Open file location"]);
    let free = (0..4).all(|_| {
        sleep(300);
        answers(h)
    });
    check(f, picked && free, "Open file location on an unreachable server does not freeze the fences");
    let told = wait(90, || !support::dialogs(r.pid()).is_empty());
    let text = support::dialog_text(r.pid());
    check(f, told && text.contains("192.0.2.10"), &format!("and it says which folder cannot be reached ({text:?})"));
    answer(r.pid(), &[VK_RETURN]);
    r.quit();
}
