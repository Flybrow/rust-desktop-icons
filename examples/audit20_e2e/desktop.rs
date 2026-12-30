use super::*;
use std::{os::windows::fs::OpenOptionsExt, path::Path, process::Command, time::Duration};
use support::{answer, desk, dialogs, fences as visible, film};
use windows::{
    Win32::{
        Foundation::COLORREF,
        System::Com::{CLSCTX_ALL, CoCreateInstance},
        UI::Shell::*,
    },
    core::{HSTRING, PWSTR},
};

const REAL: [(&str, &str); 1] = [("RDI_REAL_DESKTOP", "1")];

fn real(extra: Value, tabs: Value) -> Value {
    let mut c = json!({"keep_on_desktop": true, "fences": [fence(1, (700, 200), (440, 260), tabs, json!({}))]});
    c.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    c
}

fn pinned(r: &Run) -> Vec<String> {
    r.cfg(1)["tabs"][0]["pins"].as_array().map_or(vec![], |a| a.iter().filter_map(|p| p["path"].as_str().map(String::from)).collect())
}

pub fn migration_error(f: &mut Fails) {
    let tag = std::process::id();
    let (a, b) = (format!("rdie2e-mig-a-{tag}.rdie2e"), format!("rdie2e-mig-b-{tag}.rdie2e"));
    let (ia, ib) = (format!("1/{a}"), format!("1/{b}"));
    let mut r = Run::new("migrate", real(json!({}), json!([{"id": 1, "title": "F"}])), &[(&ia, "x"), (&ib, "x")], &REAL);
    let held = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(r.data.join("fences").join("1").join(&b)).ok();
    r.start();
    let told = wait(15, || !dialogs(r.pid()).is_empty());
    let hidden = wait(1, || pinned(&r).len() == 1 && !desk::positions().iter().any(|(p, _)| p.ends_with(&a)));
    check(f, held.is_some() && told && hidden, "a file that cannot follow is reported once the others are in place");
    drop(held);
    answer(r.pid(), &[VK_RETURN]);
    r.quit();
    [a, b].iter().for_each(|n| _ = fs::remove_file(desk::desktop().join(n)));
}

pub fn blind(f: &mut Fails) {
    let mark = env::temp_dir().join(format!("rdi-mark-{}", std::process::id()));
    let cfg = real(json!({"auto_sort": true, "keep_on_desktop": false}), json!([{"id": 1, "title": "F"}]));
    let mut r = Run::new("blind", cfg, &[("1/a.txt", "x")], &[REAL[0], ("RDI_BLIND", mark.to_str().unwrap())]);
    let pid = r.start();
    fs::write(&mark, "x").unwrap();
    desk::stop_explorer();
    let up = desk::explorer_back();
    let told = wait(20, || !dialogs(pid).is_empty());
    let back = wait(4, || visible(pid).len() == 1);
    check(f, up && told && back, &format!("the fences are back before a message about the desktop (message {told}, fence {back})"));
    let _ = fs::remove_file(&mark);
    answer(pid, &[VK_RETURN]);
    r.quit();
}

pub fn explorer_dies(f: &mut Fails) {
    let of = |id: u64, x: i32| fence(id, (x, 200), (340, 240), json!([{"id": id, "title": format!("G{id}")}]), json!({"group": 7}));
    let cfg = json!({"fences": [of(1, 80), of(2, 500)]});
    let mut r = Run::new("explorer", cfg, &[("1/a.txt", "x"), ("2/b.txt", "x")], &[]);
    let pid = r.start();
    let b = rect(r.hwnd(1));
    let from = (b.left + scale(150), b.top + scale(17));
    point(from);
    sleep(200);
    support::press(true);
    support::glide(from, (from.0 + scale(40), from.1 + scale(60)));
    desk::stop_explorer();
    sleep(1500);
    support::press(false);
    let up = desk::explorer_back();
    let shown = wait(20, || visible(pid).len() == 2);
    sleep(2500);
    let len = |id: u64, k: &str| r.cfg(id)[k].as_i64().unwrap_or(0) as i32;
    let sizes = [1, 2].map(|id| (len(id, "w"), len(id, "h")));
    let want = (scale(340), scale(240));
    check(
        f,
        up && shown && sizes == [want; 2],
        &format!("fences being dragged when Explorer stops keep their size ({sizes:?}, shown {shown})"),
    );
    r.quit();
}

fn redirect(to: &Path) -> bool {
    let run = || unsafe {
        let m: IKnownFolderManager = CoCreateInstance(&KnownFolderManager, None, CLSCTX_ALL)?;
        let mut why = PWSTR::null();
        m.Redirect(&FOLDERID_Desktop, None, 0, &HSTRING::from(to), None, Some(&mut why))
    };
    run().inspect_err(|e: &windows::core::Error| println!("      redirect: {e}")).is_ok()
}

fn aged(p: &Path) {
    let past = std::time::SystemTime::now() - Duration::from_secs(120);
    let _ = fs::write(p, "x");
    let _ = fs::File::options().write(true).open(p).and_then(|f| f.set_times(fs::FileTimes::new().set_modified(past)));
}

pub fn desktop_moved(f: &mut Fails) {
    let tag = std::process::id();
    let (old, new) = (desk::desktop(), env::temp_dir().join(format!("rdi-a20-desk-{tag}")));
    let (pin, plain, late) = (format!("rdie2e-pin-{tag}.rdie2e"), format!("rdie2e-old-{tag}.zzz"), format!("rdie2e-late-{tag}.zzz"));
    fs::create_dir_all(&new).unwrap();
    aged(&old.join(&pin));
    aged(&old.join(&plain));
    let cfg = real(
        json!({"auto_sort": true, "name_rules": [{"pattern": "*.zzz", "fence": 1, "tab": 2}]}),
        json!([{"id": 1, "title": "Pins", "pins": [{"path": old.join(&pin), "id": 0}]}, {"id": 2, "title": "Sorted"}]),
    );
    let mut r = Run::new("desk", cfg, &[], &REAL);
    r.start();
    sleep(3000);
    let kept = [&pin, &plain];
    kept.iter().for_each(|n| _ = fs::copy(old.join(n), new.join(n)));
    let moved = redirect(&new);
    sleep(500);
    kept.iter().for_each(|n| _ = fs::remove_file(old.join(n)));
    let home = new.join(&pin).to_string_lossy().into_owned();
    let follows = wait(30, || pinned(&r) == [home.clone()]);
    check(f, moved && follows, &format!("icons of a fence follow the Desktop to its new folder ({:?})", pinned(&r)));
    let sorted = |n: &str| r.cfg(1)["tabs"][1]["pins"].to_string().contains(n);
    sleep(12_000);
    let untouched = !sorted(&plain);
    aged(&new.join(&late));
    let fresh = wait(40, || sorted(&late));
    check(
        f,
        moved && untouched && fresh,
        &format!("and only files that arrive there are sorted (old one left alone {untouched}, new one sorted {fresh})"),
    );
    r.quit();
    redirect(&old);
    let _ = fs::remove_dir_all(&new);
    kept.iter().for_each(|n| _ = fs::remove_file(old.join(n)));
}

pub fn other_drive(f: &mut Fails) {
    let tag = std::process::id();
    let (old, dir) = (desk::desktop(), env::temp_dir().join(format!("rdi-a20-far-{tag}")));
    let (copy, gone, probe) = (format!("rdie2e-a-{tag}.rdie2e"), format!("rdie2e-b-{tag}.rdie2e"), format!("rdie2e-c-{tag}.rdie2e"));
    fs::create_dir_all(dir.join("Desktop")).unwrap();
    let subst = |args: &[&str]| Command::new("subst").args(args).status().is_ok_and(|s| s.success());
    let far = std::path::PathBuf::from(r"R:\Desktop");
    let ready = subst(&["R:", dir.to_str().unwrap()]) && redirect(&far);
    aged(&far.join(&probe));
    let shown = |n: &str| desk::positions().into_iter().find(|(p, _)| p.ends_with(n)).map(|(_, p)| desk::screen(p));
    let seen = ready && wait(20, || shown(&probe).is_some());
    check(f, seen, "the Desktop is on another drive and Explorer shows it (setup)");
    let cfg = json!({"keep_on_desktop": false, "fences": [fence(1, (700, 200), (440, 260), json!([{"id": 1, "title": "F"}]), json!({}))]});
    let files = [(format!("1/{copy}"), "x"), (format!("1/{gone}"), "x")];
    let mut r = Run::new("far", cfg, &files.each_ref().map(|(n, t)| (n.as_str(), *t)), &REAL);
    r.start();
    sleep(1500);
    let (h, w) = (r.hwnd(1), work());
    let to = (w.right - scale(220), w.bottom - scale(260));
    let mine = |n: &str| r.data.join("fences").join("1").join(n).exists();
    support::drag(icon(h, 1), to);
    let there = wait(10, || far.join(&gone).exists());
    let left = wait(5, || !mine(&gone));
    let near = |p: (i32, i32)| (p.0 - to.0).abs() < scale(120) && (p.1 - to.1).abs() < scale(120);
    let placed = wait(6, || shown(&gone).is_some_and(near));
    check(
        f,
        there && left && placed,
        &format!(
            "an icon taken out to a Desktop on another drive is moved, not copied, where it was dropped (there {there}, left the fence {left}, at the drop point {placed}: {:?} for {to:?})",
            shown(&gone)
        ),
    );
    sleep(800);
    support::drag_with(VK_CONTROL, icon(h, 0), (to.0 - scale(300), to.1));
    let both = wait(10, || far.join(&copy).exists());
    sleep(1500);
    check(f, both && mine(&copy), "and holding Ctrl still copies it");
    r.quit();
    redirect(&old);
    subst(&["R:", "/d"]);
    let _ = fs::remove_dir_all(&dir);
}

pub fn tint(r: &Run) -> [i32; 3] {
    let Some((w, h, px)) = dump(&r.dumps, 1) else { return [0; 3] };
    let body: Vec<u32> =
        (h / 2..h - 12).flat_map(|y| (w / 2..w - 12).map(move |x| (y * w + x) as usize)).filter_map(|i| px.get(i).copied()).collect();
    [16, 8, 0].map(|s| body.iter().map(|p| (p >> s & 255) as i32).sum::<i32>() / body.len().max(1) as i32)
}

pub fn mostly(r: &Run, part: usize) -> bool {
    let t = tint(r);
    (0..3).all(|i| i == part || t[part] > t[i] + 15)
}

pub fn new_papers(f: &mut Fails) {
    if env::var("USERNAME").as_deref() != Ok("WDAGUtilityAccount") && env::var_os("RDI_PAPER").is_none() {
        return println!("      skipped: it would change the wallpaper of this PC (RDI_PAPER=1 allows it)");
    }
    let mut look = fence(1, (700, 200), (340, 240), json!([{"id": 1, "title": "Glass"}]), json!({"glass": true, "opacity": 40}));
    look["custom"] = json!(["AutoHeight", "Glass", "Opacity"]);
    let mut r = Run::new("paper", json!({"fences": [look]}), &[("1/a.txt", "x")], &[]);
    let dir = r.root.join("papers");
    fs::create_dir_all(&dir).unwrap();
    let [red, blue] = [("a.jpg", 0xD0_2020), ("b.jpg", 0x20_20D0)].map(|(name, color)| {
        let p = dir.join(name);
        film::photo(&p, (1920, 1080), color).unwrap();
        HSTRING::from(p.as_path())
    });
    let desk: IDesktopWallpaper = unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.unwrap();
    let was = unsafe { desk.GetWallpaper(None).ok().and_then(|p| p.to_hstring().into()) };
    unsafe { desk.SetWallpaper(None, &red) }.unwrap();
    sleep(2000);
    r.start();
    check(f, mostly(&r, 0), &format!("a glass fence shows the wallpaper ({:?})", tint(&r)));
    unsafe { desk.SetWallpaper(None, &blue) }.unwrap();
    check(f, wait(5, || mostly(&r, 2)), &format!("and follows a new one ({:?})", tint(&r)));
    unsafe { desk.SetBackgroundColor(COLORREF(0x20_D020)).and_then(|_| desk.Enable(false)) }.unwrap();
    check(f, wait(5, || mostly(&r, 1)), &format!("and a plain color ({:?})", tint(&r)));
    unsafe { desk.SetBackgroundColor(COLORREF(0x20_20D0)) }.unwrap();
    check(f, wait(5, || mostly(&r, 0)), &format!("and another one ({:?})", tint(&r)));
    let all = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir.as_path()), None) }.unwrap();
    let all: IShellItemArray = unsafe { SHCreateShellItemArrayFromShellItem(&all) }.unwrap();
    unsafe { desk.Enable(true).and_then(|_| desk.SetSlideshow(&all)).and_then(|_| desk.SetSlideshowOptions(Default::default(), 10_000)) }
        .unwrap();
    let turns = wait(30, || mostly(&r, 2)) && wait(30, || mostly(&r, 0)) && wait(30, || mostly(&r, 2));
    check(f, turns, "and a slideshow, picture after picture");
    r.quit();
    let _ = was.map(|p: HSTRING| unsafe { desk.SetWallpaper(None, &p) });
}
