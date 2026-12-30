use super::{Ui, f};
use crate::support;
use crate::support::chord;
use serde_json::json;
use std::{thread, time::Duration};
use windows::Win32::{
    Foundation::RECT,
    UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_END, VK_ESCAPE, VK_HOME, VK_RETURN, VK_Z},
};

pub fn icons(u: &mut Ui) {
    u.page(2);
    u.row("Show thumbnails");
    u.check(u.until(|c| c["look"]["thumbs"] == false && f(c, 1, "thumbs") == false), "Icons → Show thumbnails can be turned off");
    u.row("Show thumbnails");
    u.until(|c| c["look"]["thumbs"] == true);
    u.row("List view by default");
    let list = u.until(|c| c["look"]["list"] == true && f(c, 1, "list") == true);
    u.row("List view by default");
    u.check(list && u.until(|c| c["look"]["list"] == false), "Icons → Show as a list toggles for every fence");
    u.row("Icon spacing");
    u.pick(&["Wide"]);
    u.check(
        u.until(|c| c["look"]["spacing"] == "Wide" && f(c, 1, "spacing") == "Wide" && f(c, 0, "spacing") == "Compact"),
        "Icons → Icon spacing applies to every fence except one that changed it",
    );
    u.row("Name size");
    u.pick(&["Large"]);
    u.check(u.until(|c| c["look"]["label_size"] == "Large" && f(c, 0, "label_size") == "Large"), "Icons → Name size applies to the fences");
    dropdown(u);
    u.row("Show names");
    u.check(u.until(|c| c["look"]["labels"] == false && f(c, 1, "labels") == false), "Icons → Show names can be turned off");
    u.row("Show names");
    u.until(|c| c["look"]["labels"] == true);
    u.row("Name color");
    u.pick(&["Color"]);
    let dialog = support::answer(u.pid, &[VK_ESCAPE]);
    u.check(dialog && u.cfg()["look"]["label_color"].is_null(), "Icons → Name color opens the color picker; cancel keeps it automatic");
    u.row("Icon alignment");
    u.pick(&["Center"]);
    u.check(u.until(|c| c["look"]["align"] == "Center" && f(c, 0, "align") == "Center"), "Icons → Icon alignment applies to the fences");
    u.row("Icon size");
    u.pick(&["64 px"]);
    u.check(u.until(|c| c["look"]["icon"] == 64 && f(c, 1, "icon") == 64), "Icons → Icon size applies to the fences");
    u.row("Icon tint");
    u.pick(&["None"]);
    u.check(u.until(|c| c["look"]["tint"].is_null()), "Icons → Icon tint None");
    hover_follows_keys(u);
}

pub fn motions(u: &mut Ui) {
    support::animate();
    u.page(4);
    let rows = [
        ("Mouse over an icon", "Hover"),
        ("Click on an icon", "Press"),
        ("Selecting an icon", "Select"),
        ("Opening an icon", "Launch"),
        ("New file", "Arrive"),
        ("Moving icons", "Reorder"),
        ("Rolling and unrolling", "Roll"),
        ("Size when changing tabs", "Size"),
        ("Chameleon mode fade", "Fade"),
        ("Active tab mark", "Tabs"),
        ("Photos and videos", "Photos"),
        ("Animated wallpaper", "Live"),
        ("Opening menus", "Menus"),
    ];
    for (label, name) in rows {
        u.row(label);
        let off = u.until(|c| c["still"] == json!([name]));
        u.row(label);
        u.check(off && u.until(|c| c["still"].is_null()), &format!("Animations → {label} turns off alone, then back on"));
    }
    u.row("All animations");
    let off = u.until(|c| c["still"].as_array().is_some_and(|a| a.len() == rows.len()));
    u.row("All animations");
    u.check(off && u.until(|c| c["still"].is_null()), "Animations → All animations turns everything off, then back on");
    u.row("Unroll speed");
    u.pick(&["120 ms"]);
    u.check(u.until(|c| c["roll_ms"] == 120), "Animations → Unroll speed is saved");
}

fn hover_follows_keys(u: &mut Ui) {
    let r = support::rect(u.h);
    support::click((r.left + u.s(300), r.top + u.s(25)));
    thread::sleep(Duration::from_millis(500));
    chord(&[VK_END]);
    thread::sleep(Duration::from_millis(1500));
    let Some(at) = support::settings::spot(u.h, &u.data, "Name size", support::settings::max_scroll(u.h, &u.data)) else {
        return u.check(false, "the Name size row is found");
    };
    let band = || {
        let (_, _, px) =
            support::grab(&RECT { left: r.left + u.s(220), top: at.1 - u.s(5), right: r.right - u.s(40), bottom: at.1 + u.s(5) });
        px.iter().map(|b| *b as u64).sum::<u64>() * 100 / px.len().max(1) as u64
    };
    chord(&[VK_HOME]);
    support::point(at);
    thread::sleep(Duration::from_millis(1500));
    chord(&[VK_END]);
    thread::sleep(Duration::from_millis(2000));
    let hovered = band();
    support::point((r.left + u.s(60), at.1));
    thread::sleep(Duration::from_millis(2000));
    let plain = band();
    u.check(hovered > plain + 150, &format!("after End, the row under the mouse is highlighted ({hovered} vs {plain})"));
    chord(&[VK_HOME]);
}

pub fn look(u: &mut Ui) {
    u.page(1);
    u.row("Theme");
    u.pick(&["Glass"]);
    let glass = u.until(|c| c["look"]["glass"] == true && f(c, 1, "glass") == true);
    u.row("Theme");
    u.pick(&["Default"]);
    u.check(glass && u.until(|c| c["look"]["glass"] == false), "Default appearance → Theme switches to Glass and back");
    u.row("Mode");
    u.pick(&["Light"]);
    let light = u.until(|c| c["theme"] == "Light" && c["look"]["color"] == 0xF3_F3F3);
    u.row("Mode");
    u.pick(&["Dark"]);
    u.check(
        light && u.until(|c| c["theme"] == "Dark" && c["look"]["color"] == 0x30_2820),
        "Default appearance → Mode switches the default fence color",
    );
    u.row("Color from the wallpaper");
    u.check(
        u.until(|c| c["look"]["wallpaper"] == true && f(c, 1, "wallpaper") == true),
        "Default appearance → Color from the wallpaper turns on",
    );
    u.row("Color from the wallpaper");
    u.until(|c| c["look"]["wallpaper"] == false);
    u.row("Background picture");
    u.pick(&["Choose a picture…"]);
    let chosen =
        u.until(|c| c["look"]["picture"].as_str().is_some_and(|p| p.ends_with(".json")) && f(c, 1, "picture") == c["look"]["picture"]);
    u.check(chosen, "Default appearance → Background picture applies to every fence");
    u.row("Opacity of the picture");
    u.pick(&["70%"]);
    let near = |v: &serde_json::Value| v.as_u64().is_some_and(|a| a.abs_diff(178) <= 2);
    u.check(u.until(|c| near(&c["look"]["picture_alpha"]) && near(&f(c, 1, "picture_alpha"))), "its opacity is saved on its own");
    u.row("Background picture");
    u.pick(&["None"]);
    u.check(u.until(|c| c["look"]["picture"].is_null() && f(c, 1, "picture").is_null()), "None takes the picture away");
    u.row("Corners");
    u.pick(&["Square"]);
    u.check(
        u.until(|c| c["look"]["corner"] == "Square" && f(c, 1, "corner") == "Square"),
        "Default appearance → Corners apply to the fences",
    );
    u.row("Bottom right corner");
    u.pick(&["16 px"]);
    u.check(
        u.until(|c| c["look"]["corners"] == json!(["Square", "Square", "Larger", "Square"]) && f(c, 1, "corners") == c["look"]["corners"]),
        "one corner gets its own radius on every fence",
    );
    u.row("Corners");
    u.pick(&["Square"]);
    u.check(u.until(|c| c["look"]["corners"].is_null() && c["look"]["corner"] == "Square"), "Corners sets all four again");
    u.row("Opacity");
    u.pick(&["70%"]);
    u.check(u.until(|c| c["look"]["alpha"].as_u64().is_some_and(|a| a.abs_diff(178) <= 2)), "Default appearance → Opacity is saved");
    let before = u.cfg()["look"]["chameleon"].as_bool().unwrap_or(false);
    u.row("Chameleon mode");
    let changed = u.until(|c| c["look"]["chameleon"] == !before && f(c, 1, "chameleon") == !before);
    u.row("Chameleon mode");
    u.check(changed && u.until(|c| c["look"]["chameleon"] == before), "Appearance → Chameleon mode toggles for every fence");
    u.row("Reset all fences to these settings");
    let asked = support::answer(u.pid, &[VK_RETURN]);
    u.check(
        asked && u.until(|c| f(c, 0, "custom") == json!([]) && f(c, 0, "spacing") == "Wide"),
        "Reset all fences asks, then every fence follows the settings",
    );
}

pub fn bar(u: &mut Ui) {
    u.page(3);
    u.row("Title alignment");
    u.pick(&["Left"]);
    u.check(
        u.until(|c| c["look"]["title_align"] == "Left" && f(c, 1, "title_align") == "Left"),
        "Title bar → alignment applies to the fences",
    );
    u.row("Title size");
    u.pick(&["Large"]);
    u.check(u.until(|c| c["look"]["title_size"] == "Large"), "Title bar → title size is saved");
    u.row("Bar color");
    u.pick(&["Automatic"]);
    u.check(u.until(|c| c["look"]["bar_color"].is_null()), "Title bar → bar color stays automatic");
    u.row("Show the bar on hover only");
    u.check(u.until(|c| c["look"]["bar_hover"] == true && f(c, 1, "bar_hover") == true), "Title bar → show on hover turns on");
    u.row("Show the bar on hover only");
    u.until(|c| c["look"]["bar_hover"] == false);
    chord(&[VK_CONTROL, VK_Z]);
    u.check(u.until(|c| c["look"]["bar_hover"] == true), "Ctrl+Z in the settings undoes the last change");
    u.row("No title area");
    u.check(u.until(|c| c["look"]["borderless"] == true && f(c, 1, "borderless") == true), "Title bar → no title area turns on");
    u.row("No title area");
    u.check(u.until(|c| c["look"]["borderless"] == false), "Title bar → no title area turns off");
}

fn dropdown(u: &mut Ui) {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_UP;
    let pid = u.pid;
    let list = || support::poll(4, || support::windows(pid, "RustDesktopIcons.Drop").first().copied());
    let gone = || support::wait(2, || support::windows(pid, "RustDesktopIcons.Drop").is_empty());
    let size = |u: &Ui| u.cfg()["look"]["label_size"].clone();
    let w = support::rect(u.h);
    u.row("Name size");
    let shown = list();
    let placed = shown.is_some_and(|d| {
        let r = support::rect(d);
        support::drawn(d) && r.right <= w.right && r.right > (w.left + w.right) / 2 && r.bottom - r.top >= 3 * u.s(32)
    });
    if !placed {
        let d = shown.map(|d| (support::rect(d), support::drawn(d)));
        println!(
            "      list {:?} in window {:?}",
            d.map(|(r, k)| ((r.left, r.top, r.right, r.bottom), k)),
            (w.left, w.top, w.right, w.bottom)
        );
    }
    u.check(placed, "a selector opens its own drawn list under it, on the right side of the window, one line per choice");
    chord(&[VK_ESCAPE]);
    u.check(gone() && size(u) == "Large", "Escape closes the list without changing the setting");
    u.row("Name size");
    list();
    support::click((w.left + u.s(300), w.top + u.s(20)));
    u.check(gone() && size(u) == "Large", "a click outside the list closes it without changing the setting");
    u.row("Name size");
    list();
    chord(&[VK_UP]);
    chord(&[VK_RETURN]);
    u.check(gone() && u.until(|c| c["look"]["label_size"] == "Normal"), "arrow keys and Enter pick a choice in the list");
    u.row("Name size");
    u.pick(&["Large"]);
    u.check(u.until(|c| c["look"]["label_size"] == "Large"), "a click on a choice picks it");
}
