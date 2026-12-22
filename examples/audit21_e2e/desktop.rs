use super::*;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use support::{answer, desk, dialogs};

pub const REAL: [(&str, &str); 1] = [("RDI_REAL_DESKTOP", "1")];

pub fn pinned(r: &Run) -> Vec<String> {
    let pins = r.cfg(1)["tabs"][0]["pins"].clone();
    let name = |p: &Value| Path::new(p["path"].as_str()?).file_name().map(|n| n.to_string_lossy().into_owned());
    pins.as_array().map_or(vec![], |a| a.iter().filter_map(name).collect())
}

fn keeping(tag: &str, pin: &Path) -> Run {
    let tabs = json!([{"id": 1, "title": "Pins", "pins": [{"path": pin, "id": 0}]}]);
    let cfg = json!({"keep_on_desktop": true, "fences": [fence(1, (700, 200), (440, 260), tabs, json!({}))]});
    Run::new(tag, cfg, &[], &REAL)
}

pub fn safe() -> bool {
    let real = env::var_os("E2E_SHEET").is_some();
    if real {
        println!("      skipped: it needs a Desktop that belongs to nobody");
    }
    !real
}

pub fn saved_by_office(f: &mut Fails) {
    if !safe() {
        return;
    }
    let tag = std::process::id();
    let at = |n: &str| desk::desktop().join(format!("rdie2e-{n}-{tag}.rdie2e"));
    let (doc, new, renamed) = (at("report"), at("temp"), at("final"));
    fs::write(&doc, "one").unwrap();
    let mut r = keeping("office", &doc);
    r.start();
    sleep(4000);
    fs::write(&new, "two").unwrap();
    fs::rename(&new, &doc).unwrap();
    sleep(5000);
    fs::rename(&doc, &renamed).unwrap();
    let want = renamed.file_name().unwrap().to_string_lossy().into_owned();
    let followed = wait(25, || pinned(&r) == [want.clone()]);
    check(f, followed, &format!("a pinned document saved by replacing it, then renamed, stays in its fence ({:?})", pinned(&r)));
    r.quit();
    [doc, new, renamed].iter().for_each(|p| _ = fs::remove_file(p));
}

pub fn mixed_from_a_portal(f: &mut Fails) {
    if !safe() {
        return;
    }
    let apart = env::temp_dir().join(format!("rdi-apart-{}", std::process::id()));
    let names = ["one", "two"].map(|n| format!("rdie2e-{n}-{}.rdie2e", std::process::id()));
    fs::create_dir_all(&apart).unwrap();
    names.iter().for_each(|n| fs::write(apart.join(n), "x").unwrap());
    let tabs = json!([{"id": 1, "title": "Share", "portal": apart, "system": ["ThisPc"]}]);
    let mut r = Run::new("share", json!({"fences": [fence(1, (700, 200), (440, 260), tabs, json!({}))]}), &[], &REAL);
    r.start();
    let h = r.hwnd(1);
    click(icon(h, 0));
    sleep(300);
    chord(&[VK_CONTROL, VK_A]);
    sleep(300);
    let from = icon(h, 0);
    let to = support::free_desktop_spot(&[rect(h)]).unwrap_or((40, 600));
    support::drag_with(VK_CONTROL, from, to);
    let there = wait(8, || names.iter().all(|n| desk::desktop().join(n).exists()));
    sleep(800);
    let kept = names.iter().all(|n| apart.join(n).exists());
    let out = wait(4, || !r.cfg(1)["tabs"][0]["system"].to_string().contains("ThisPc"));
    check(
        f,
        there && kept && out,
        &format!(
            "files dragged with a system icon and Ctrl are copied to the desktop (there {there}, still in their folder {kept}, icon out {out})"
        ),
    );
    r.quit();
    names.iter().for_each(|n| _ = fs::remove_file(desk::desktop().join(n)));
    let _ = fs::remove_dir_all(apart);
}

fn hide(dir: &Path, to: &Path) -> bool {
    wait(10, || fs::rename(dir, to).is_ok())
}

pub fn desktop_away(f: &mut Fails) {
    if !safe() {
        return;
    }
    let tag = std::process::id();
    let (desk, gone) = (desk::desktop(), env::temp_dir().join(format!("rdi-a21-away-{tag}")));
    let (old, late): (PathBuf, PathBuf) = (desk.join(format!("rdie2e-old-{tag}.zzz")), desk.join(format!("rdie2e-late-{tag}.zzz")));
    let aged = |p: &Path| {
        let past = std::time::SystemTime::now() - Duration::from_secs(120);
        fs::write(p, "x").unwrap();
        fs::File::options().write(true).open(p).and_then(|f| f.set_times(fs::FileTimes::new().set_modified(past))).unwrap();
    };
    aged(&old);
    let tabs = json!([{"id": 1, "title": "Sorted"}]);
    let cfg = json!({"keep_on_desktop": true, "auto_sort": true, "name_rules": [{"pattern": "*.zzz", "fence": 1, "tab": 1}],
        "fences": [fence(1, (700, 200), (440, 260), tabs, json!({}))]});
    let mut r = Run::new("away", cfg, &[], &REAL);
    let pid = r.start();
    sleep(3000);
    let hidden = hide(&desk, &gone);
    sleep(12_000);
    let back = hide(&gone, &desk);
    sleep(15_000);
    let untouched = !r.cfg(1).to_string().contains("rdie2e-old");
    aged(&late);
    let fresh = wait(40, || r.cfg(1).to_string().contains("rdie2e-late"));
    check(
        f,
        hidden && back && untouched && fresh,
        &format!(
            "a Desktop unreachable for a moment is not sorted as new when it comes back (hidden {hidden}, old file left {untouched}, new one sorted {fresh})"
        ),
    );
    if !dialogs(pid).is_empty() {
        answer(pid, &[VK_RETURN]);
    }
    r.quit();
    [old, late].iter().for_each(|p| _ = fs::remove_file(p));
}
