use super::{
    desktop::{REAL, safe},
    interrupted::body_menu,
    meanwhile::panel,
    meanwhile::tab,
    sorting::Desk,
    *,
};
use std::path::Path;
use support::{answer, desk, settings};

const BIG: (i32, i32) = (500, 620);

fn seen(p: &Path, over: HWND) -> (bool, Option<(i32, i32)>) {
    let name = p.file_name().unwrap().to_string_lossy().into_owned();
    let at = desk::positions().into_iter().find(|(n, _)| n.ends_with(&name)).map(|(_, pt)| desk::screen(pt));
    let r = rect(over);
    let clear = |(x, y): (i32, i32)| x < r.left || x >= r.right || y < r.top || y >= r.bottom;
    (at.is_some_and(clear), at)
}

fn pair(tag: &str, second: Value, extra: Value, files: &[(&str, &str)]) -> Run {
    let mut cfg = json!({"short": {"on": true}, "fences": [
        fence(1, (0, 0), BIG, tab(1, "Over"), json!({})),
        fence(2, (700, 200), (300, 200), second, json!({}))]});
    cfg.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Run::new(tag, cfg, files, &REAL)
}

pub fn in_sight(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mut d = Desk::new("giveback");
    let back = d.at("own.zzz");
    let own = format!("2/{}", back.file_name().unwrap().to_string_lossy());
    let mut r = pair("giveback", tab(2, "Small"), json!({}), &[(&own, "x")]);
    let pid = r.start();
    let asked = body_menu(r.hwnd(2), &["Delete fence"]) && answer(pid, &[VK_RETURN]);
    let there = wait(5, || back.exists());
    sleep(5000);
    let (clear, at) = seen(&back, r.hwnd(1));
    check(
        f,
        asked && there && clear,
        &format!("a file of a deleted fence comes back in sight, not under another fence ({asked} {there} {at:?})"),
    );
    r.quit();

    let pin = d.file("pin.zzz", "x");
    let pins = json!([{"id": 2, "title": "Small", "pins": [{"path": pin, "id": 0}]}]);
    let mut r = pair("givepin", pins, json!({"keep_on_desktop": true}), &[]);
    let pid = r.start();
    sleep(4000);
    let hidden = !desk::positions().iter().any(|(n, _)| n.ends_with("pin.zzz"));
    let asked = body_menu(r.hwnd(2), &["Delete fence"]) && answer(pid, &[VK_RETURN]);
    sleep(6000);
    let (clear, at) = seen(&pin, r.hwnd(1));
    check(f, hidden && asked && clear, &format!("so does a file kept on the desktop ({hidden} {asked} {at:?})"));
    r.quit();

    let sorted = d.file("sort.zzz", "x");
    let rules = json!({"auto_sort": true, "name_rules": [{"pattern": "*sort.zzz", "fence": 2, "tab": 2}]});
    let mut r = pair("giveundo", tab(2, "Small"), rules, &[]);
    let pid = r.start();
    let set = panel(pid);
    let asked = settings::page(set, &r.data, "Sorting rules") && settings::row(set, &r.data, "Sort the desktop now", false);
    let gone = wait(20, || !sorted.exists());
    support::close(set);
    sleep(500);
    let z = rect(r.hwnd(2));
    click((z.right - scale(18), z.bottom - scale(18)));
    sleep(300);
    chord(&[VK_CONTROL, VK_Z]);
    let there = wait(5, || sorted.exists());
    sleep(5000);
    let (clear, at) = seen(&sorted, r.hwnd(1));
    check(f, asked && gone && there && clear, &format!("and a file given back by Ctrl+Z after Sort now ({asked} {gone} {there} {at:?})"));
    r.quit();
}
