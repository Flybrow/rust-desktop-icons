mod support;

use serde_json::{Value, json};
use std::{env, fs, thread, time::Duration};
use support::{
    answer, app, chord, click, dump::region, fence_cfg, fences, menu, point, quit, right_click, saved, scale, type_text, wait, work,
};
use windows::Win32::{
    Foundation::RECT,
    UI::{
        Input::KeyboardAndMouse::{VK_B, VK_C, VK_CONTROL, VK_END, VK_ESCAPE, VK_HOME, VK_RETURN, VK_SHIFT, VK_Z},
        WindowsAndMessaging::{FindWindowW, IsWindowVisible, WM_RBUTTONUP},
    },
};
use windows::core::w;

fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

fn main() {
    let w = work();
    let root = env::temp_dir().join(format!("rdi-note-{}", std::process::id()));
    let (data, dumps) = (root.join("RustDesktopIcons"), root.join("dumps"));
    fs::create_dir_all(data.join("fences").join("2")).unwrap();
    fs::create_dir_all(&dumps).unwrap();
    let at = |x: i32, y: i32| (w.left + x, w.top + y);
    let fence = |id: u64, (x, y): (i32, i32), tab: Value| json!({"id": id, "x": x, "y": y, "w": 360, "h": 240, "tabs": [tab]});
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "fences": [
        fence(1, at(40, 60), json!({"id": 1, "title": "Memo", "note": ""})),
        fence(2, at(480, 60), json!({"id": 2, "title": "F2"})),
        fence(3, at(40, 380), json!({"id": 3, "title": "Tasks", "note": "[ ] Lait\nPain"})),
    ]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_TOP", "1"), ("RDI_DUMP", dumps.to_str().unwrap())], &[]);
    let pid = child.id();
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| support::verdict(ok, what, &mut fails);
    let note = |id: u64, tab: usize| fence_cfg(&data, id)["tabs"][tab]["note"].as_str().map(str::to_string);
    let saves = |id: u64, text: &str| wait(4, || note(id, 0).as_deref() == Some(text));
    check(wait(10, || fences(pid).len() == 3), "two note fences and a plain fence are drawn");
    sleep(800);
    let find = |x: i32, y: i32| fences(pid).into_iter().find(|r| r.left == x && r.top == y);
    let (memo, plain, tasks) = (find(at(40, 60).0, at(40, 60).1), find(at(480, 60).0, at(480, 60).1), find(at(40, 380).0, at(40, 380).1));
    let (Some(memo), Some(plain), Some(tasks)) = (memo, plain, tasks) else {
        check(false, "the three fences sit where the config puts them");
        quit(&mut child);
        std::process::exit(1);
    };
    let body = |r: RECT| ((r.left + r.right) / 2, r.top + scale(70));
    let shot = || region(&dumps, 1, (0, 60, 300, 200));
    let hint = shot();
    let end = || chord(&[VK_CONTROL, VK_END]);

    click(body(memo));
    sleep(300);
    type_text("Courses");
    chord(&[VK_RETURN]);
    type_text("Pain");
    chord(&[VK_ESCAPE]);
    check(saves(1, "Courses\nPain"), "one click starts writing, Enter adds a line, Escape saves");
    point(body(plain));
    sleep(300);
    point(body(memo));
    sleep(800);
    check(!hint.is_empty() && wait(3, || shot() != hint), "the note text replaces the empty-note hint");

    click(body(memo));
    end();
    chord(&[VK_RETURN]);
    chord(&[VK_CONTROL, VK_B]);
    type_text("Gras");
    click(body(plain));
    check(saves(1, "Courses\nPain\n**Gras**"), "Ctrl+B writes in bold and a click elsewhere saves");

    click(body(memo));
    end();
    chord(&[VK_RETURN]);
    sleep(300);
    click((memo.left + scale(217), memo.top + scale(54)));
    type_text("Lait");
    chord(&[VK_ESCAPE]);
    check(saves(1, "Courses\nPain\n**Gras**\n[ ] Lait"), "the toolbar's task button makes the line a task");

    click(body(memo));
    end();
    type_text("zz");
    chord(&[VK_CONTROL, VK_Z]);
    chord(&[VK_ESCAPE]);
    check(saves(1, "Courses\nPain\n**Gras**\n[ ] Lait"), "Ctrl+Z undoes what was just typed in the note");

    click((tasks.left + scale(19), tasks.top + scale(52)));
    check(saves(3, "[x] Lait\nPain"), "a click on a task's box checks it");
    let size = || saved(&data)["fences"][2]["icon"].clone();
    let before = size();
    (0..3).for_each(|_| support::ctrl_wheel(true));
    thread::sleep(Duration::from_millis(900));
    check(size() == before, &format!("Ctrl+wheel over a note does not change an icon size unseen ({before} then {})", size()));

    let sub = |path: &str| {
        right_click(body(memo));
        let opened = menu::open() && menu::pick(&[path]);
        let entries = menu::entries();
        menu::close();
        sleep(300);
        (opened, entries)
    };
    let (add_ok, add) = sub("New tab");
    let any = |e: &[String], t: &str| e.iter().any(|x| x.to_lowercase().starts_with(t));
    check(
        add_ok
            && any(&add, "new tab")
            && any(&add, "slideshow of a folder")
            && any(&add, "customize")
            && any(&add, "lock position")
            && !["add", "system icons", "empty space", "lock icons", "filter the icons"].iter().any(|t| any(&add, t)),
        &format!("a fence of notes offers no icon actions ({add:?})"),
    );
    right_click(body(memo));
    let entries = if menu::open() { menu::entries() } else { vec![] };
    let has = |t: &str| entries.iter().any(|e| e.to_lowercase().starts_with(t));
    check(has("edit note") && !has("show the fence in file explorer") && !has("sort"), &format!("the note menu fits a note ({entries:?})"));
    menu::pick(&["Edit note"]);
    sleep(300);
    type_text(" ok");
    chord(&[VK_ESCAPE]);
    check(saves(1, "Courses\nPain\n**Gras**\n[ ] Lait ok"), "Edit note writes at the end of the note");

    right_click(body(plain));
    check(menu::open() && menu::pick(&["New tab", "Note"]), "New tab → Note");
    sleep(300);
    type_text("Second");
    chord(&[VK_ESCAPE]);
    check(wait(4, || note(2, 1).as_deref() == Some("Second")), "the note tab is saved next to the icons tab");
    check(!data.join("fences").join(saved(&data)["fences"][1]["tabs"][1]["id"].to_string()).exists(), "a note tab gets no folder");
    right_click(body(plain));
    check(menu::open() && menu::pick(&["Delete tab"]) && answer(pid, &[VK_RETURN]), "deleting a written note asks first");
    check(wait(3, || fence_cfg(&data, 2)["tabs"].as_array().is_some_and(|t| t.len() == 1)), "the note tab is deleted");

    point(((w.left + w.right) / 2, (w.top + w.bottom) / 2));
    support::tray(pid, WM_RBUTTONUP);
    check(menu::open() && menu::pick(&["New fence", "Note"]), "tray → New fence → Note");
    sleep(500);
    type_text("Hi");
    chord(&[VK_ESCAPE]);
    let fourth = || saved(&data)["fences"].as_array().and_then(|f| f.get(3).cloned()).unwrap_or_default();
    check(wait(4, || fourth()["tabs"][0]["note"] == json!("Hi")), "a new note fence opens ready to type and keeps its text");
    let spot = (fourth()["x"].as_i64().unwrap_or(0) as i32, fourth()["y"].as_i64().unwrap_or(0) as i32);
    if let Some(r) = find(spot.0, spot.1) {
        right_click(body(r));
        let asked = menu::open() && menu::pick(&["Delete fence"]);
        let text = if asked { support::dialog_text(pid) } else { String::new() };
        check(
            asked && text.contains("note") && !text.contains("desktop") && answer(pid, &[VK_RETURN]),
            &format!("deleting a note fence asks about the note ({text:?})"),
        );
        check(wait(3, || saved(&data)["fences"].as_array().is_some_and(|f| f.len() == 3)), "the note fence is deleted");
    } else {
        check(false, "the new note fence sits where the config puts it");
    }

    sleep(500);
    let plain_font = shot();
    let pick = || unsafe { FindWindowW(w!("RdiNotePick"), None) }.is_ok_and(|h| unsafe { IsWindowVisible(h) }.as_bool());
    click(body(memo));
    end();
    click((memo.left + scale(65), memo.top + scale(86)));
    check(wait(3, pick), "the font box opens the list of fonts");
    type_text("geo");
    chord(&[VK_RETURN]);
    check(wait(3, || !pick()), "Enter picks the font and closes the list");
    click((memo.left + scale(151), memo.top + scale(86)));
    check(wait(3, pick), "the size box opens the list of sizes");
    type_text("14");
    chord(&[VK_RETURN]);
    let whole = "{note|Georgia|14}
Courses
Pain
**Gras**
[ ] Lait ok";
    check(
        saves(1, whole) || wait(3, || note(1, 0).as_deref() == Some(whole)),
        "without a selection the font and size apply to the whole note",
    );
    chord(&[VK_SHIFT, VK_HOME]);
    support::clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    let chosen = support::clip::text();
    click((memo.left + scale(65), memo.top + scale(86)));
    let opened = wait(3, pick);
    type_text("cons");
    chord(&[VK_RETURN]);
    chord(&[VK_ESCAPE]);
    check(
        saves(
            1,
            "{note|Georgia|14}
Courses
Pain
**Gras**
[ ] {f|Consolas}Lait ok{/f}",
        ),
        &format!("with a selection only the selected text changes font ({:?}, selected {chosen:?}, list {opened})", note(1, 0)),
    );
    check(wait(3, || shot() != plain_font), "the note is drawn in its new fonts");

    let x0 = fence_cfg(&data, 3)["x"].clone();
    click(body(tasks));
    end();
    type_text(" jour");
    sleep(2500);
    support::drag((tasks.left + scale(150), tasks.top + scale(12)), (tasks.left + scale(210), tasks.top + scale(12)));
    sleep(500);
    end();
    type_text(" frais");
    click(body(plain));
    let typed = saves(3, "[x] Lait\nPain jour frais") && fence_cfg(&data, 3)["x"] != x0;
    let state = || (note(3, 0).unwrap_or_default(), fence_cfg(&data, 3)["x"] == x0);
    let undo = || {
        click(body(plain));
        chord(&[VK_CONTROL, VK_Z]);
    };
    undo();
    let first = wait(3, || state() == ("[x] Lait\nPain jour".into(), false));
    undo();
    let second = wait(3, || state() == ("[x] Lait\nPain jour".into(), true));
    undo();
    let third = wait(3, || state() == ("[x] Lait\nPain".into(), true));
    let last = state();
    check(
        typed && first && second && third,
        &format!("undo splits a note edit around a fence move ({typed} {first} {second} {third} {last:?})"),
    );

    sleep(1500);
    click(body(tasks));
    end();
    sleep(500);
    let from = (tasks.left + scale(150), tasks.top + scale(12));
    support::drag(from, (from.0 + scale(60), from.1));
    let moved = wait(3, || fence_cfg(&data, 3)["x"] != x0);
    sleep(500);
    end();
    type_text(" demain");
    sleep(1200);
    support::explorer_restarted(pid);
    sleep(2500);
    let typed = saves(3, "[x] Lait\nPain demain");
    undo();
    let apart = wait(3, || state() == ("[x] Lait\nPain".into(), false));
    let last = state();
    sleep(1500);
    undo();
    let back = wait(3, || state() == ("[x] Lait\nPain".into(), true));
    check(
        moved && typed && apart && back,
        &format!("a note open while the fences are rebuilt keeps its own undo step ({moved} {typed} {apart} {back} {last:?})"),
    );

    click(body(memo));
    end();
    type_text("Z");
    sleep(400);
    quit(&mut child);
    check(note(1, 0).is_some_and(|n| n.contains('Z')), "what was typed just before quitting is kept");
    let _ = fs::remove_dir_all(&root);
    if fails.is_empty() {
        println!("all checks passed");
    } else {
        println!("{} check(s) failed", fails.len());
        std::process::exit(1);
    }
}
