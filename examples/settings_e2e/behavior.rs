use super::{HIDE, NEW, SETTINGS, Ui, f};
use crate::support::{chord, fences, rect, wait};
use serde_json::json;
use std::{thread, time::Duration};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

pub fn behave(u: &mut Ui) {
    let toggle = |u: &mut Ui, label: &str, key: &str| {
        let before = u.cfg()["look"][key].as_bool().unwrap_or(false);
        u.row(label);
        let changed = u.until(|c| c["look"][key] == !before && f(c, 1, key) == !before);
        std::thread::sleep(std::time::Duration::from_millis(700));
        u.row(label);
        u.check(changed && u.until(|c| c["look"][key] == before), &format!("Behavior → {key} toggles for every fence"));
    };
    u.page(5);
    toggle(u, "Automatic height", "auto_height");
    u.page(6);
    toggle(u, "Open folders in the fence", "browse");
    toggle(u, "Back to the start when clicking elsewhere", "home");
    u.row("Open items");
    u.pick(&["Single click"]);
    let single = u.until(|c| c["look"]["click"] == "Single" && f(c, 1, "click") == "Single");
    u.row("Open items");
    u.pick(&["Like Windows"]);
    u.check(single && u.until(|c| c["look"]["click"] == "System"), "Behavior → Opening → Open items is saved for every fence");
    u.row("Search as you type");
    let on = u.until(|c| c["type_filter"] == true);
    u.row("Search as you type");
    u.check(on && u.until(|c| c["type_filter"] == false), "Behavior → Search as you type toggles");
}

pub fn short(u: &mut Ui) {
    u.page(7);
    u.row("Short context menu");
    u.check(u.until(|c| c["short"]["on"] == true), "Context menu → Short context menu turns on");
    u.row("Entries shown");
    u.pick(&["Properties"]);
    u.check(u.until(|c| c["short"]["hidden"] == json!(["Properties"])), "Context menu → Entries shown hides an entry");
    u.row("Entries shown");
    u.pick(&["Properties"]);
    u.check(u.until(|c| c["short"]["hidden"].is_null()), "and shows it again");
    u.row("Short context menu");
    u.check(u.until(|c| c["short"]["on"] == false), "Context menu → Short context menu turns off");
}

pub fn desk(u: &mut Ui) {
    u.page(8);
    u.row("Hide all on desktop double-click");
    let on = u.until(|c| c["dblclick_hide"] == true);
    u.row("Hide all on desktop double-click");
    u.check(on && u.until(|c| c["dblclick_hide"] == false), "Desktop → Hide all on double-click toggles");
    u.row("Hide all: desktop icons too");
    let off = u.until(|c| c["hide_desktop"] == false);
    u.row("Hide all: desktop icons too");
    u.check(off && u.until(|c| c["hide_desktop"] == true), "Desktop → Hide all: desktop icons too toggles");
    u.row("Create a fence by drawing a box");
    let off = u.until(|c| c["lasso"] == false);
    u.row("Create a fence by drawing a box");
    u.check(off && u.until(|c| c["lasso"] == true), "Desktop → Create a fence by drawing a box toggles");
    u.row("When the screen changes");
    u.pick(&["Don't adjust"]);
    u.check(u.until(|c| c["screen_adapt"] == "Keep"), "Desktop → When the screen changes is saved");
}

pub fn keys(u: &mut Ui) {
    u.page(10);
    u.row("Hide or show everything");
    chord(&HIDE);
    u.check(u.until(|c| c["hide_key"] == json!({"mods": 7, "vk": 120})), "Shortcuts → a pressed combination becomes the hide shortcut");
    u.row("New fence");
    chord(&SETTINGS);
    thread::sleep(Duration::from_millis(300));
    chord(&[VK_ESCAPE]);
    u.check(u.cfg()["new_key"].is_null(), "a combination already used by another shortcut is refused");
    u.row("New fence");
    chord(&NEW);
    u.check(u.until(|c| c["new_key"] == json!({"mods": 7, "vk": 119})), "Shortcuts → new fence shortcut is saved");
    chord(&HIDE);
    let hidden = wait(3, || fences(u.pid).is_empty());
    chord(&HIDE);
    u.check(hidden && wait(3, || fences(u.pid).len() == 2), "the hide shortcut hides the fences, then brings them back");
    chord(&NEW);
    u.check(wait(3, || fences(u.pid).len() == 3), "the new fence shortcut creates a fence");
    thread::sleep(Duration::from_millis(400));
    let r = rect(u.h);
    let over = unsafe {
        windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(windows::Win32::Foundation::POINT {
            x: (r.left + r.right) / 2,
            y: (r.top + r.bottom) / 2,
        })
    };
    let top = unsafe { windows::Win32::UI::WindowsAndMessaging::GetAncestor(over, windows::Win32::UI::WindowsAndMessaging::GA_ROOT) };
    u.check(top == u.h, "a new fence stays behind the open windows");
    u.reset("Hide or show everything");
    u.check(u.until(|c| c["hide_key"].is_null()), "Reset to default clears a changed shortcut");
}
