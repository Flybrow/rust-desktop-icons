use super::*;
use support::dump::dump;

fn reveal(h: HWND) -> bool {
    let (r, bar) = (rect(h), scale(support::bar_h()));
    let x = (r.left + r.right) / 2;
    point((x, r.bottom - scale(40)));
    sleep(500);
    point((x, r.top + 1));
    wait(3, || rect(h).top <= r.top - bar + 2)
}

pub fn all(f: &mut Fails) {
    let bare = json!({"borderless": true, "custom": ["Borderless", "AutoHeight"]});
    let mut grown = bare.clone();
    grown["auto_height"] = json!(true);
    let lined = json!([{"id": 1, "title": "Bare", "sort": "Custom", "order": ["a.txt", "|line|1", "b.txt"]}]);
    let cfg = json!({"type_filter": false, "fences": [
        fence(1, (60, 220), (340, 250), lined, bare),
        fence(2, (560, 220), (340, 250), json!([{"id": 2, "title": "Auto"}]), grown)]});
    let files = [("1/a.txt", "x"), ("1/b.txt", "x"), ("2/c.txt", "x"), ("2/d.txt", "x")];
    let mut r = Run::new("bare", cfg, &files, &[("RDI_TOP", "1")]);
    r.start();
    snapped(f, &r);
    renamed(f, &r);
    filtered(f, &r);
    gap_menu(f, &r);
    r.quit();
}

fn snapped(f: &mut Fails, r: &Run) {
    let h = r.hwnd(1);
    let saved = || r.cfg(1)["h"].as_i64().unwrap_or(0) as i32;
    let b = rect(h);
    let mid = b.left + scale(230);
    support::drag((mid, b.bottom - 2), (mid, b.bottom - 2 + scale(70)));
    away();
    let whole = saved();
    let sizes: Vec<(bool, i32)> = [64, 86, -92]
        .into_iter()
        .map(|by| {
            let out = reveal(h);
            let top = rect(h).top;
            support::glide((mid, top + scale(20)), (mid, top + 1));
            support::press(true);
            sleep(150);
            support::glide((mid, top + 1), (mid, top + 1 - scale(by)));
            support::press(false);
            away();
            (out, saved() - whole)
        })
        .collect();
    let moved = sizes.iter().any(|s| s.1 != 0);
    check(
        f,
        moved && sizes.iter().all(|&(out, by)| out && by % scale(CELL) == 0),
        &format!("No title area: resizing by the edge that shows the bar still stops on whole rows of {} px ({sizes:?})", scale(CELL)),
    );
}

fn renamed(f: &mut Fails, r: &Run) {
    let h = r.hwnd(1);
    away();
    focus(h);
    let before = dump(&r.dumps, 1);
    let opened = keyed("Rename") && wait(3, || !windows(r.pid(), "Edit").is_empty());
    let with_bar = wait(2, || dump(&r.dumps, 1) != before);
    chord(&[VK_ESCAPE]);
    let hidden = wait(3, || dump(&r.dumps, 1) == before);
    check(f, opened && with_bar && hidden, "No title area: a rename started from the keyboard hides the bar again when it ends");
}

fn filtered(f: &mut Fails, r: &Run) {
    let h = r.hwnd(2);
    away();
    focus(h);
    let out = reveal(h);
    sleep(400);
    let before = height(rect(h));
    chord(&[VK_CONTROL, VK_F]);
    sleep(600);
    let after = height(rect(h));
    chord(&[VK_ESCAPE]);
    check(
        f,
        out && (after - before).abs() <= 2,
        &format!("No title area: Ctrl+F adds no empty strip under the icons ({before} -> {after} px)"),
    );
    away();
}

fn gap_menu(f: &mut Fails, r: &Run) {
    let h = r.hwnd(1);
    click(cell(h, 1, 0));
    sleep(400);
    away();
    chord(&[VK_SHIFT, VK_F10]);
    let menu = poll(3, || support::menu::drawn_windows().first().copied()).map(rect);
    support::menu::close();
    let b = rect(h);
    let near = menu.is_some_and(|m| m.left >= b.left - scale(20) && m.left < b.right && m.top >= b.top - scale(20) && m.top <= b.bottom);
    check(f, near, &format!("Shift+F10 on a separator opens its menu on the fence, not under the mouse ({menu:?}, fence {b:?})"));
}
