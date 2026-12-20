use super::{Run, sleep};
use crate::support::{self, app, fences, perf, quit, work};
use serde_json::json;
use std::{env, fs};

pub fn run(t: &mut Run, tag: u32) {
    let w = work();
    let root = env::temp_dir().join(format!("rdi-costs-group-{tag}"));
    let data = root.join("RustDesktopIcons");
    let f = |id: u64, x: i32| json!({"id": id, "x": w.left + x, "y": w.top + 60, "w": 260, "h": 180, "group": 1, "tabs": [{"id": id, "title": format!("G{id}")}]});
    (1..=3).for_each(|id| fs::create_dir_all(data.join("fences").join(id.to_string())).unwrap());
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "fences": [f(1, 40), f(2, 320), f(3, 600)]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut child = app(&root, &[("RDI_PERF", "1")], &[]);
    let pid = child.id();
    t.check(support::wait(15, || fences(pid).len() == 3), "a group of three fences is shown");
    sleep(2500);
    let t0 = perf::now();
    let bar = (w.left + 40 + 130, w.top + 60 + 12);
    support::drag(bar, (bar.0 + 60, bar.1 + 80));
    sleep(2000);
    let span = (t0, perf::now());
    quit(&mut child);
    sleep(1000);
    let log = perf::log(&data);
    let saves = perf::count(&log, "save", None, span);
    let moved = support::saved(&data)["fences"][2]["y"].as_i64().unwrap_or(0) > (w.top + 60) as i64;
    t.check(moved && saves <= 2, &format!("dragging a group of three fences saves the configuration at most twice ({saves} saves)"));
    let _ = fs::remove_dir_all(&root);
}
