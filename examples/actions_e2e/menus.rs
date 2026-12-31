use crate::support::{self, chord, close, ctrl_wheel, drag, explorer, menu, poll, rect, right_click, saved, type_text, wait, windows};
use crate::{Run, empty_spot, fence_menu, has};
use serde_json::json;
use std::{thread, time::Duration};
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub fn run(t: &mut Run, main: HWND, other: HWND) {
    fence_menu(main, &["Rename"]);
    thread::sleep(Duration::from_millis(300));
    chord(&[VK_CONTROL, VK_A]);
    type_text("Renamed");
    chord(&[VK_RETURN]);
    t.check(t.until(|c| c["fences"][0]["tabs"][0]["title"] == "Renamed"), "Rename changes the fence title");

    fence_menu(main, &["Sort by", "Size"]);
    t.check(t.until(|_| t.fence(1)["tabs"][0]["sort"] == "Size"), "Sort by → Size is saved");
    fence_menu(main, &["Sorting rules", "Images"]);
    t.check(t.until(|_| has(&t.fence(1)["tabs"][0]["kinds"], "Images")), "Sorting rules → Images adds the rule");

    look(t, main);
    lock_and_group(t, main);

    let toggles: [(&[&str], &str); 2] = [(&["Roll up / down"], "rolled"), (&["Layout", "Vertical title"], "vertical")];
    for (path, field) in toggles {
        fence_menu(main, path);
        let on = t.until(|_| t.fence(1)[field] == true);
        thread::sleep(Duration::from_millis(600));
        let h = t.hwnd("Renamed").unwrap_or(main);
        fence_menu(h, path);
        t.check(on && t.until(|_| t.fence(1)[field] == false), &format!("{} toggles", path.join(" → ")));
        thread::sleep(Duration::from_millis(600));
    }

    fence_menu(main, &["New tab", "Icons and files"]);
    t.check(t.until(|_| t.fence(1)["tabs"].as_array().is_some_and(|a| a.len() == 2)), "New tab → Icons and files adds a tab");
    thread::sleep(Duration::from_millis(400));
    let order = |t: &Run| t.fence(1)["tabs"].as_array().map(|a| a.iter().map(|x| x["id"].as_u64().unwrap_or(0)).collect::<Vec<_>>());
    let first = order(t).and_then(|o| o.first().copied()).unwrap_or(0);
    fence_menu(main, &["Move tab left"]);
    let moved = t.until(|_| order(t).is_some_and(|o| o.len() == 2 && o[1] == first));
    thread::sleep(Duration::from_millis(400));
    fence_menu(main, &["Move tab right"]);
    t.check(moved && t.until(|_| order(t).is_some_and(|o| o[0] == first)), "Move tab left / right reorders the tabs");
    fence_menu(main, &["Move tab left"]);
    let again = t.until(|_| order(t).is_some_and(|o| o[1] == first));
    thread::sleep(Duration::from_millis(400));
    fence_menu(main, &["Undo"]);
    t.check(again && t.until(|_| order(t).is_some_and(|o| o[0] == first)), "Undo puts a moved tab back");
    thread::sleep(Duration::from_millis(600));
    let main = t.hwnd("Renamed").unwrap_or(main);
    fence_menu(main, &["Delete tab"]);
    let asked = support::answer(t.pid, &[VK_RETURN]);
    t.check(asked && t.until(|_| t.fence(1)["tabs"].as_array().is_some_and(|a| a.len() == 1)), "Delete tab asks, then removes the tab");
    fence_menu(main, &["New tab", "Folder contents"]);
    let picker = support::answer(t.pid, &[VK_ESCAPE]);
    t.check(
        picker && t.fence(1)["tabs"].as_array().is_some_and(|a| a.len() == 1),
        "New tab → Folder contents… opens a folder picker; cancel adds nothing",
    );

    let before = t.fence(1)["icon"].as_i64();
    support::point(empty_spot(main));
    ctrl_wheel(true);
    t.check(t.until(|_| t.fence(1)["icon"].as_i64() > before), "Ctrl + mouse wheel enlarges the icons of that fence");

    fence_menu(main, &["Show the fence in File Explorer"]);
    let opened = poll(5, || explorer("1"));
    t.check(opened.is_some(), "Open folder shows the fence folder in Explorer");
    opened.into_iter().for_each(close);
    wait(5, || explorer("1").is_none());
    thread::sleep(Duration::from_millis(400));

    let n = support::fences(t.pid).len();
    fence_menu(main, &["New fence", "Icons and files"]);
    t.check(wait(3, || support::fences(t.pid).len() == n + 1), "New fence → Icons and files creates a fence");
    let field = || windows(t.pid, "Edit").len();
    let asked = wait(2, || field() == 1);
    support::type_text("Never");
    chord(&[VK_ESCAPE]);
    let named = || saved(&t.data)["fences"].as_array().and_then(|a| Some(a.last()?["tabs"][0]["title"].clone())).unwrap_or_default();
    let kept = wait(2, || field() == 0) && named() == "Fence";
    t.check(asked && kept, &format!("its name is asked at once, Escape keeps the default one ({asked}, {})", named()));
    thread::sleep(Duration::from_millis(600));
    let fresh = windows(t.pid, "RustDesktopIcons.Fence").into_iter().find(|h| ![main, other].contains(h) && t.hwnd("Fence") == Some(*h));
    if let Some(h) = fresh {
        fence_menu(h, &["Delete fence"]);
        let asked = support::answer(t.pid, &[VK_RETURN]);
        t.check(asked && wait(3, || support::fences(t.pid).len() == n), "Delete fence asks, then removes the fence");
    } else {
        t.check(false, "the new fence is found");
    }
    fence_menu(main, &["Settings"]);
    let s = poll(3, || windows(t.pid, "RustDesktopIcons.Settings").first().copied());
    t.check(s.is_some(), "Settings opens the settings window");
    s.into_iter().for_each(close);
    thread::sleep(Duration::from_millis(400));
}

fn look(t: &mut Run, main: HWND) {
    let set = |t: &Run, place: (&str, &str), choice: Option<&str>| {
        fence_menu(main, &["Customize"]);
        support::settings::set(t.pid, &t.data, place, choice)
    };
    let sized = set(t, ("Icons", "Icon size"), Some("64 px"));
    t.check(
        sized && t.until(|_| t.fence(1)["icon"] == 64 && has(&t.fence(1)["custom"], "Icon")),
        "Customize… changes the icon size of this fence only",
    );
    t.check(saved(&t.data)["fences"][1]["icon"] != 64, "another fence is not changed");
    fence_menu(main, &["Customize"]);
    let window = poll(4, || windows(t.pid, "RustDesktopIcons.Settings").first().copied());
    let reset = window.is_some_and(|h| {
        thread::sleep(Duration::from_millis(500));
        support::settings::front(h);
        let ok = support::settings::page(h, &t.data, "Fences") && support::settings::row(h, &t.data, "Reset to default", false);
        close(h);
        ok
    });
    t.check(
        reset && t.until(|_| t.fence(1)["custom"] == json!([])),
        &format!(
            "Customize… → Reset to default makes the fence follow the settings again (clicked {reset}, custom {})",
            t.fence(1)["custom"]
        ),
    );
}

fn lock_and_group(t: &mut Run, main: HWND) {
    let r0 = rect(main);
    fence_menu(main, &["Lock position"]);
    t.check(t.until(|_| t.fence(1)["locked"] == true), "Lock position is saved");
    drag((r0.left + 80, r0.top + 12), (r0.left + 180, r0.top + 80));
    thread::sleep(Duration::from_millis(400));
    let r1 = rect(main);
    t.check((r1.left, r1.top) == (r0.left, r0.top), "a locked fence cannot be dragged");
    fence_menu(main, &["Lock position"]);
    t.until(|_| t.fence(1)["locked"] == false);

    fence_menu(main, &["Layout", "Group with", "Other"]);
    t.check(
        t.until(|_| !t.fence(1)["group"].is_null() && t.fence(1)["group"] == t.fence(2)["group"]),
        "Group with puts both fences in one group",
    );
    right_click(empty_spot(main));
    menu::open();
    menu::pick(&["Layout", "Group with"]);
    let checked = support::poll(3, || menu::checked("Other"));
    menu::close();
    t.check(checked == Some(true), "the group menu ticks the grouped fence");
    fence_menu(main, &["Layout", "Ungroup"]);
    let ungrouped = t.until(|_| t.fence(1)["group"].is_null() && t.fence(2)["group"].is_null());
    if !ungrouped {
        println!(
            "      groups after Ungroup: {} / {}, menus open: {}",
            t.fence(1)["group"],
            t.fence(2)["group"],
            windows(0, "#32768").len()
        );
    }
    t.check(ungrouped, "Ungroup dissolves a group of two");
}
