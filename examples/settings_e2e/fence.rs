use super::{SETTINGS, Ui, f};
use crate::support::{chord, menu, poll, rect, right_click, wait, windows};
use serde_json::Value;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

fn custom(c: &Value, i: usize) -> Vec<String> {
    c["fences"][i]["custom"].as_array().map_or(vec![], |a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
}

pub fn fence(u: &mut Ui) {
    let c = u.cfg();
    let at = |k: &str| f(&c, 1, k).as_i64().unwrap_or(0) as i32;
    let near = |h: &windows::Win32::Foundation::HWND| (rect(*h).left - at("x")).abs() < 40 && (rect(*h).top - at("y")).abs() < 40;
    let Some(archive) = windows(u.pid, "RustDesktopIcons.Fence").into_iter().find(near) else {
        return u.check(false, "the Archive fence is found");
    };
    chord(&[VK_ESCAPE]);
    let closed = wait(3, || windows(u.pid, "RustDesktopIcons.Settings").is_empty());
    let r = rect(archive);
    right_click((r.right - 20, r.bottom - 20));
    let opened = menu::open() && menu::pick(&["Customize…"]);
    let window = poll(3, || windows(u.pid, "RustDesktopIcons.Settings").first().copied());
    u.check(closed && opened && window.is_some(), "Customize… opens the settings window for this fence");
    let Some(h) = window else { return };
    u.h = h;
    let labels = u.cfg()["look"]["labels"].clone();
    u.entry(2);
    let data = u.data.clone();
    let link = |on: bool| wait(3, || crate::support::settings::has_reset(&data, "Show names") == on);
    let bare = link(false);
    u.row("Show names");
    let own = u.until(|c| f(c, 1, "labels") != labels && custom(c, 1) == ["Labels"]);
    u.check(
        own && u.cfg()["look"]["labels"] == labels && f(&u.cfg(), 0, "labels") == labels,
        "a fence's own setting changes only that fence",
    );
    u.check(bare && link(true), "the reset link shows under a setting only once this fence changed it");
    u.reset("Show names");
    u.check(
        u.until(|c| f(c, 1, "labels") == labels && custom(c, 1).is_empty()),
        "the reset link brings the setting back to the look of all fences",
    );
    u.check(link(false), "the reset link goes away once the setting follows all fences again");
    u.entry(5);
    u.row("Lock icons");
    let locked = u.until(|c| f(c, 1, "lock_items") == true && f(c, 0, "lock_items") != true);
    u.row("Lock icons");
    u.check(locked && u.until(|c| f(c, 1, "lock_items") == false), "Lock icons toggles for this fence only");
    u.row("Lock position");
    let moved = u.until(|c| f(c, 1, "locked") == true);
    u.row("Lock position");
    u.check(moved && u.until(|c| f(c, 1, "locked") == false), "Lock position toggles for this fence only");
    let global = u.cfg()["look"]["corner"].clone();
    u.entry(1);
    u.row("Corners");
    let listed = poll(6, || windows(u.pid, "RustDesktopIcons.Drop").first().copied()).is_some();
    chord(&SETTINGS);
    std::thread::sleep(std::time::Duration::from_millis(400));
    u.pick(&["Square"]);
    u.check(
        listed && u.until(|c| f(c, 1, "corner") == "Square") && u.cfg()["look"]["corner"] == global,
        "the Settings shortcut pressed while a list is open does not move the choice to every fence",
    );
    let color = u.cfg()["look"]["color"].clone();
    u.row("Color");
    let dialog = poll(5, || windows(u.pid, "#32770").first().copied());
    chord(&SETTINGS);
    std::thread::sleep(std::time::Duration::from_millis(600));
    let alive = dialog.is_some_and(|d| windows(u.pid, "#32770").contains(&d));
    if let Some(d) = dialog {
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::{VK_END, VK_HOME, VK_RETURN, VK_SHIFT},
            WindowsAndMessaging::{GetDlgItem, SetForegroundWindow},
        };
        let _ = unsafe { SetForegroundWindow(d) };
        std::thread::sleep(std::time::Duration::from_millis(300));
        for (id, v) in [(706, "10"), (707, "200"), (708, "30")] {
            if let Ok(e) = unsafe { GetDlgItem(Some(d), id) } {
                let r = rect(e);
                crate::support::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
                chord(&[VK_HOME]);
                chord(&[VK_SHIFT, VK_END]);
                crate::support::type_text(v);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        chord(&[VK_RETURN]);
    }
    let done = u.until(|c| f(c, 1, "color") != Value::Null && f(c, 1, "color") != color);
    u.check(
        alive && done && u.cfg()["look"]["color"] == color,
        &format!(
            "the Settings shortcut pressed while the color picker is open does not move the color to every fence (picker {alive}, fence {}, all {})",
            f(&u.cfg(), 1, "color"),
            u.cfg()["look"]["color"]
        ),
    );
    chord(&SETTINGS);
    std::thread::sleep(std::time::Duration::from_millis(800));
    u.page(1);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let before = u.cfg()["look"]["wallpaper"].clone();
    u.row("Color from the wallpaper");
    let global = u.until(|c| c["look"]["wallpaper"] != before && f(c, 0, "wallpaper") != before);
    u.row("Color from the wallpaper");
    u.check(global && u.until(|c| c["look"]["wallpaper"] == before), "the settings shortcut goes back to the settings of every fence");
}
