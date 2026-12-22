mod support;

use serde_json::json;
use std::{env, fs, os::windows::fs::OpenOptionsExt, thread, time::Duration};
use support::{app, wait};

fn main() {
    let _ = unsafe { windows::Win32::System::Com::CoInitialize(None) };
    let tag = std::process::id();
    let desk = support::desk::desktop();
    let root = env::temp_dir().join(format!("rdi-uninstall-{tag}"));
    let data = root.join("RustDesktopIcons");
    let (known, unknown) = (data.join("fences").join("1"), data.join("fences").join("99"));
    fs::create_dir_all(&known).unwrap();
    fs::create_dir_all(unknown.join(format!("folder-{tag}.rdie2e"))).unwrap();
    let (file, folder) = (format!("file-{tag}.rdie2e"), format!("folder-{tag}.rdie2e"));
    fs::write(known.join(&file), "x").unwrap();
    let half = format!("half-{tag}.txt.rdi.part");
    fs::write(known.join(&half), "half").unwrap();
    fs::create_dir_all(data.join("fences").join("2")).unwrap();
    fs::write(unknown.join(&folder).join("inside.txt"), "x").unwrap();
    let own = format!("own-{tag}.lnk");
    support::shortcut(&support::exe(), &known.join(&own));
    let cfg = json!({"lang": "en", "auto_update": false, "version": env!("CARGO_PKG_VERSION"),
        "fences": [{"id": 1, "x": 100, "y": 100, "w": 300, "h": 200, "tabs": [{"id": 1, "title": "A"}]}]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();

    fs::write(data.join("icons.hidden"), b"").unwrap();
    fs::create_dir_all(data.join("pins")).unwrap();
    fs::write(data.join("pins").join("0123456789abcdef.px"), b"x").unwrap();
    let lv = support::desk::listview();
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::ShowWindow(lv, windows::Win32::UI::WindowsAndMessaging::SW_HIDE) };
    let part = desk.join(format!("left-{tag}.txt.rdi (2).part"));
    fs::write(&part, "half").unwrap();
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1")], &["--uninstall"]);
    let mut done = None;
    for _ in 0..100 {
        if let Ok(Some(s)) = child.try_wait() {
            done = Some(s);
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| {
        support::verdict(ok, what, &mut fails);
    };
    check(done.is_some_and(|s| s.success()), "--uninstall finishes on its own");
    check(desk.join(&file).exists(), "items of a fence go back to the desktop");
    check(!desk.join(&half).exists(), "an interrupted copy is dropped, not moved to the desktop");
    let _ = fs::remove_file(desk.join(&half));
    check(
        !desk.join(&own).exists(),
        "the app's own shortcut kept in a fence does not come back to the desktop, where it would lead nowhere",
    );
    let _ = fs::remove_file(desk.join(&own));
    check(desk.join(&folder).join("inside.txt").exists(), "a fence folder missing from the config is emptied too");
    check(!data.exists(), "the app data folder is removed once every fence is empty (icons.hidden marker and pinned icons included)");
    let shown = wait(3, || unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(lv) }.as_bool());
    check(shown, "uninstalling after a crash during Hide all shows the desktop icons again");
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::ShowWindow(lv, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNA) };
    let mut again = app(&root, &[("RDI_REAL_DESKTOP", "1")], &[]);
    check(wait(10, || !part.exists()), "an interrupted copy left on the desktop under a renamed .part name is removed at start");
    support::quit(&mut again);
    let _ = fs::remove_file(&part);
    let (kept, note) = (root.join("held").join("RustDesktopIcons"), format!("rdi-note-{tag}"));
    let own = kept.join("fences").join("1");
    fs::create_dir_all(&own).unwrap();
    let busy =
        fs::File::options().write(true).create(true).truncate(true).share_mode(0).open(own.join(format!("held-{tag}.rdie2e"))).unwrap();
    let cfg = json!({"lang": "en", "auto_update": false, "version": env!("CARGO_PKG_VERSION"), "fences": [{"id": 1, "x": 100, "y": 100, "w": 300,
        "h": 200, "tabs": [{"id": 1, "title": "A"}, {"id": 2, "title": note, "note": "bring milk"}]}]});
    fs::write(kept.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut stuck = app(&root.join("held"), &[("RDI_REAL_DESKTOP", "1")], &["--uninstall"]);
    let text = desk.join(format!("{note}.txt"));
    let told = support::poll(10, || Some(support::dialog_text(stuck.id())).filter(|t| t.contains("held-"))).is_some();
    let written = fs::read_to_string(&text).is_ok_and(|t| t.contains("bring milk"));
    check(told && written, &format!("the notes reach the desktop even when a file of a fence cannot ({told} {written})"));
    let _ = stuck.kill();
    let _ = stuck.wait();
    check(kept.join("config.json").exists(), "and the data folder stays while a file is still in it");
    drop(busy);
    let _ = fs::remove_file(&text);
    if done.is_none() {
        let _ = child.kill();
    }
    let _ = fs::remove_file(desk.join(&file));
    let _ = fs::remove_dir_all(desk.join(&folder));
    let _ = fs::remove_dir_all(&root);
    if fails.is_empty() {
        println!("UNINSTALL E2E OK");
    } else {
        println!("{} check(s) failed", fails.len());
        std::process::exit(1);
    }
}
