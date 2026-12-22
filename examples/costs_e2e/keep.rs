use super::{Run, SETTINGS, fence_at, sleep};
use crate::support::{self, app, chord, fences, perf, poll, quit, rect, wait, windows, work};
use serde_json::json;
use std::{
    env,
    fs::{self, File, FileTimes},
    os::windows::fs::FileTimesExt,
    time::{Duration, SystemTime},
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

pub fn run(t: &mut Run, tag: u32, stack: bool) {
    let w = work();
    let desk = support::desk::desktop();
    let root = env::temp_dir().join(format!("rdi-costs-keep-{tag}"));
    let data = root.join("RustDesktopIcons");
    for id in [1, 2] {
        fs::create_dir_all(data.join("fences").join(id.to_string())).unwrap();
    }
    let kept: Vec<String> = (0..30).map(|i| format!("kept-{tag}-{i}.rdie2e")).collect();
    kept.iter().for_each(|n| fs::write(data.join("fences").join("1").join(n), "x").unwrap());
    let f = |id: u64, x: i32, title: &str| json!({"id": id, "x": w.left + x, "y": w.top + 640, "w": 300, "h": 200, "tabs": [{"id": id, "title": title}]});
    let mut first = f(1, 20, "Kept");
    first["tabs"] = json!([{"id": 1, "title": "Kept"}, {"id": 3, "title": "Sorted"}]);
    first["auto_height"] = json!(false);
    first["custom"] = json!(["AutoHeight"]);
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "keep_on_desktop": true,
        "settings_key": {"mods": 7, "vk": 121}, "name_rules": [{"pattern": format!("cost-{tag}-*.rdie2e"), "fence": 1, "tab": 3}],
        "fences": [first, f(2, 340, "Empty")]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let sorted: Vec<String> = (0..8).map(|i| format!("cost-{tag}-{i}.rdie2e")).collect();
    let noise = format!("noise-{tag}.rdie2e");
    let env = [("RDI_REAL_DESKTOP", "1"), ("RDI_PERF", "1"), ("RDI_NO_HOOK", "1")];
    let mut child = app(&root, &env[..if stack { 3 } else { 2 }], &[]);
    let pid = child.id();
    let shown = wait(15, || fences(pid).len() == 2) && wait(15, || kept.iter().all(|n| desk.join(n).exists()));
    t.check(shown, "keep mode: fences shown and their files kept on the desktop");
    sleep(4000);
    let empty = fence_at(pid, (340, 640)).unwrap_or_default();
    let kept_fence = fence_at(pid, (20, 640)).unwrap_or_default();
    let k = rect(kept_fence);
    support::point((k.right + support::scale(500), k.top - support::scale(300)));
    sleep(1500);
    let top = support::grab(&rect(kept_fence)).2;
    support::point(((k.left + k.right) / 2, (k.top + k.bottom) / 2));
    sleep(500);
    support::wheels(false, 3);
    sleep(1500);
    support::point((k.right + support::scale(500), k.top - support::scale(300)));
    sleep(1500);
    let look = || support::grab(&rect(kept_fence)).2;
    let scrolled = look();
    t.check(top != scrolled, "keep mode: the wheel scrolls the kept tab");
    let old = SystemTime::now() - Duration::from_secs(120);
    for n in &sorted {
        fs::write(desk.join(n), "x").unwrap();
        File::options().write(true).open(desk.join(n)).unwrap().set_times(FileTimes::new().set_modified(old).set_created(old)).unwrap();
    }
    sleep(2000);
    let pins = || {
        let tabs = support::saved(&data)["fences"][0]["tabs"].clone();
        tabs.as_array().map_or(0, |t| t.iter().map(|t| t["pins"].as_array().map_or(0, |a| a.len())).sum())
    };
    let mut sort = (0., 0.);
    chord(&SETTINGS);
    if let Some(h) = poll(3, || windows(pid, "RustDesktopIcons.Settings").first().copied()) {
        sleep(800);
        support::settings::page(h, &data, "Sorting rules");
        sort.0 = perf::now();
        support::settings::row(h, &data, "Sort the desktop now", false);
        let all = wait(10, || pins() >= kept.len() + sorted.len());
        sleep(1000);
        sort.1 = perf::now();
        t.check(all, &format!("keep mode: Sort now pins every matching file ({} pins)", pins()));
        chord(&[VK_ESCAPE]);
        sleep(2500);
        let after = look();
        let moved = scrolled.iter().zip(&after).filter(|(a, b)| a != b).count() * 100 / scrolled.len().max(1);
        t.check(
            scrolled.len() == after.len() && moved < 2,
            &format!("keep mode: pins sorted into another tab keep the shown tab where it was scrolled ({moved} % of its pixels changed)"),
        );
    } else {
        t.check(false, "keep mode: the settings open");
    }
    sleep(2000);
    let change0 = perf::now();
    fs::write(desk.join(&noise), "x").unwrap();
    sleep(2500);
    let change = (change0, perf::now());
    sleep(1000);
    let idle0 = perf::now();
    sleep(10_000);
    let idle = (idle0, perf::now());
    quit(&mut child);
    sleep(1500);
    let log = perf::log(&data);
    let saves = perf::count(&log, "save", None, sort);
    t.check(saves <= 3, &format!("keep mode: Sort now of {} files saves the configuration at most 3 times ({saves})", sorted.len()));
    let loads = perf::count(&log, "load", Some(empty.0 as isize), change);
    t.check(loads == 0, &format!("keep mode: a new desktop file reloads no fence without pins ({loads} loads)"));
    let passes = perf::count(&log, "keep.apply", None, idle);
    let how = if stack { "stacked icons" } else { "hidden icons" };
    t.check(passes <= 1, &format!("keep mode ({how}): nothing runs while nothing changes ({passes} keep passes in 10 s)"));
    kept.iter().chain(&sorted).chain([&noise]).for_each(|n| _ = fs::remove_file(desk.join(n)));
    let _ = fs::remove_dir_all(&root);
}
