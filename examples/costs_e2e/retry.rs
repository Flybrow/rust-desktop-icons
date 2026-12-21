use super::{Run, sleep};
use crate::support::{self, app, fences, quit, wait, waited, windows, work};
use serde_json::json;
use std::{env, fs};

pub fn run(t: &mut Run, tag: u32) {
    let w = work();
    let desk = support::desk::desktop();
    let root = env::temp_dir().join(format!("rdi-costs-retry-{tag}"));
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(data.join("fences").join("1")).unwrap();
    let kept: Vec<String> = (0..3).map(|i| format!("retry-{tag}-{i}.rdie2e")).collect();
    kept.iter().for_each(|n| fs::write(data.join("fences").join("1").join(n), "x").unwrap());
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "keep_on_desktop": true,
        "fences": [{"id": 1, "x": w.left + 20, "y": w.top + 640, "w": 300, "h": 200, "tabs": [{"id": 1, "title": "Retry"}]}]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    support::point((w.right - 40, w.top + 40));
    let mut child = app(&root, &[("RDI_REAL_DESKTOP", "1"), ("RDI_HOOK_FAIL_ONCE", "1")], &[]);
    let pid = child.id();
    let shown = wait(15, || fences(pid).len() == 1) && wait(15, || kept.iter().all(|n| desk.join(n).exists()));
    let cover = || !windows(pid, "RustDesktopIcons.Cover").is_empty();
    let stacked = wait(10, cover);
    let hooked = waited(90, || !cover());
    t.check(
        shown && stacked && hooked.is_some(),
        &format!(
            "keep mode: a hook pass that failed once is retried while the desktop is idle (stacked {stacked}, back after {hooked:?} ms)"
        ),
    );
    sleep(500);
    quit(&mut child);
    kept.iter().for_each(|n| _ = fs::remove_file(desk.join(n)));
    let _ = fs::remove_dir_all(&root);
}
