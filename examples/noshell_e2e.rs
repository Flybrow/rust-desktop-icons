#[path = "support/mod.rs"]
mod support;

use serde_json::json;
use std::{env, fs, path::PathBuf, process::Command, time::Instant};
use support::{
    apps::reg, capture, chord, desk, dialogs, double_click, fences, hold, menu, poll, rect, right_click, run::*, type_text, wait, windows,
    work,
};
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{GetDesktopWindow, WindowFromPoint},
    },
};

const SCENES: [Scene; 2] = [("absent", absent), ("manager", manager)];
const WINLOGON: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon";
const FOLDER: &str = r"HKCU\Software\Classes\Folder";

fn lab() -> bool {
    let ok = env::var("USERNAME").as_deref() == Ok("WDAGUtilityAccount") || env::var_os("RDI_SHELL").is_some();
    if !ok {
        println!("      skipped: it stops Explorer and changes the file manager of this PC (RDI_SHELL=1 allows it)");
    }
    ok
}

fn shell_restarts(on: bool) {
    reg(&["add", WINLOGON, "/v", "AutoRestartShell", "/t", "REG_DWORD", "/d", if on { "1" } else { "0" }, "/f"]);
}

fn whole(r: RECT) -> bool {
    let w = work();
    r.left >= w.left && r.top >= w.top && r.right <= w.right && r.bottom <= w.bottom
}

fn shot(name: &str) {
    if let Some(dir) = env::var_os("SHOTS") {
        capture(&work(), &PathBuf::from(dir).join(format!("noshell-{name}.bmp")));
    }
}

fn chosen(r: &Run, file: &str) -> (bool, bool) {
    let opened = r.root.join("opened.txt");
    let _ = fs::remove_file(&opened);
    let Some(h) = poll(8, || windows(r.pid(), "#32770").first().copied()) else { return (false, false) };
    sleep(900);
    shot(file);
    let whole = whole(rect(h));
    type_text(&r.root.join("open.cmd").display().to_string());
    chord(&[VK_RETURN]);
    let given = || fs::read_to_string(&opened).is_ok_and(|t| t.trim().trim_matches('"').ends_with(file));
    (whole, wait(8, given))
}

fn entry(starts: &[&str]) -> Option<String> {
    menu::entries().into_iter().find(|e| starts.iter().any(|s| e.replace('&', "").starts_with(s)))
}

fn windows_menu(at: (i32, i32), starts: &[&str]) -> bool {
    hold(VK_SHIFT, true);
    right_click(at);
    hold(VK_SHIFT, false);
    let open = menu::open();
    sleep(500);
    let found = entry(starts);
    let picked = open && found.as_deref().is_some_and(|e| menu::pick(&[e]));
    if !picked {
        println!("      none of {starts:?} among {:?}", menu::entries());
        menu::close();
    }
    picked
}

fn bare(r: &Run) -> Option<(i32, i32)> {
    let (w, one) = (work(), rect(r.hwnd(1)));
    let spots = (0..200).map(|k| (w.right - 60 - (k % 20) * 60, w.bottom - 60 - (k / 20) * 60));
    let nothing = |(x, y): &(i32, i32)| {
        let at = unsafe { WindowFromPoint(POINT { x: *x, y: *y }) };
        (*x < one.left - 80 || *x > one.right + 80) && (at.is_invalid() || at == unsafe { GetDesktopWindow() })
    };
    spots.into_iter().find(nothing)
}

fn absent(f: &mut Fails) {
    if !lab() {
        return;
    }
    shell_restarts(false);
    desk::stop_explorer();
    let gone = wait(5, || desk::listview().is_invalid());
    let one = fence(1, (300, 200), (420, 260), json!([{"id": 1, "title": "F", "sort": "Custom"}]), json!({}));
    let cfg = json!({"short": {"on": true}, "dblclick_hide": true, "fences": [one]});
    let mut r = Run::new("absent", cfg, &[("1/a.txt", "x"), ("1/b.rdinobody", "x")], &[]);
    fs::write(r.root.join("open.cmd"), format!("@echo %1>\"{}\"\r\n", r.root.join("opened.txt").display())).unwrap();
    let pid = r.start();
    let h = r.hwnd(1);
    check(f, gone && fences(pid).len() == 1, "the fences are there without Explorer");

    right_click(icon(h, 0));
    let picked = menu::open() && menu::pick(&["Open with", "Choose another app…"]);
    let (seen, ran) = chosen(&r, "a.txt");
    check(f, picked && seen, "Choose another app opens a window that is whole on the screen");
    check(f, ran, "and the program picked there opens the file");

    double_click(icon(h, 1));
    let (seen, ran) = chosen(&r, "b.rdinobody");
    check(f, seen && ran, &format!("so does a file of a type no program opens (whole {seen}, opened {ran})"));

    let picked = windows_menu(icon(h, 1), &["Open with", "Ouvrir avec"]);
    let (seen, ran) = chosen(&r, "b.rdinobody");
    check(f, picked && seen && ran, &format!("so does that entry of the Windows menu (picked {picked}, whole {seen}, opened {ran})"));

    let spot = bare(&r);
    let twice = || {
        spot.into_iter().for_each(double_click);
        sleep(900);
        fences(pid).len()
    };
    let (hidden, back) = (twice(), twice());
    check(
        f,
        spot.is_some() && (hidden, back) == (0, 1),
        &format!("a double click on the bare desktop hides the fences, then shows them ({spot:?})"),
    );
    let log = fs::read_to_string(r.data.join("errors.log")).unwrap_or_default();
    check(f, dialogs(pid).is_empty() && !log.contains("panic"), "no message came up");
    r.quit();
    shell_restarts(true);
    let _ = Command::new("explorer.exe").spawn();
    desk::explorer_back();
    sleep(3000);
}

fn lively(h: HWND) -> bool {
    let t = Instant::now();
    right_click(icon(h, 0));
    let open = menu::open();
    let ms = t.elapsed().as_millis();
    menu::close();
    open && ms < 2500
}

fn manager(f: &mut Fails) {
    if !lab() {
        return;
    }
    let one = fence(1, (300, 200), (420, 260), json!([{"id": 1, "title": "F", "sort": "Custom"}]), json!({}));
    let mut r = Run::new("manager", json!({"short": {"on": true}, "fences": [one]}), &[("1/a.txt", "x")], &[]);
    let (log, far) = (r.root.join("managed.txt"), r.root.join("elsewhere"));
    fs::create_dir_all(&far).unwrap();
    fs::write(far.join("far.txt"), "x").unwrap();
    support::shortcut(&far.join("far.txt"), &r.data.join("fences").join("1").join("s.lnk"));
    let script = r.root.join("manager.cmd");
    fs::write(&script, format!("@echo %~1>>\"{}\"\r\n", log.display())).unwrap();
    let command = format!(r"{FOLDER}\shell\open\command");
    reg(&["add", &command, "/ve", "/d", &format!("\"{}\" \"%1\"", script.display()), "/f"]);
    reg(&["add", &command, "/v", "DelegateExecute", "/d", "", "/f"]);
    let pid = r.start();
    let h = r.hwnd(1);
    let given = |part: &str| wait(6, || fs::read_to_string(&log).is_ok_and(|t| t.contains(part)));

    right_click(icon(h, 0));
    let picked = menu::open() && menu::pick(&["Open file location"]);
    let (got, live) = (given(r"fences\1"), lively(h));
    check(
        f,
        picked && got && live,
        &format!("another file manager gets the folder of an icon (picked {picked}, given {got}, alive {live})"),
    );
    let quiet = !wait(22, || !dialogs(pid).is_empty());
    check(f, quiet, &format!("and no message says that the folder is unavailable ({:?})", support::dialog_text(pid)));

    let picked = windows_menu(icon(h, 1), &["Open file location", "Ouvrir l'emplacement", "Ouvrir l’emplacement"]);
    let (live, got) = (lively(h), given("elsewhere"));
    check(
        f,
        picked && got && live,
        &format!("nor do the fences freeze from the Windows menu (picked {picked}, given {got}, alive {live})"),
    );
    reg(&["delete", FOLDER, "/f"]);
    r.quit();
}

fn main() {
    scenes("NOSHELL", &SCENES);
}
