use super::*;
use support::perf;
use windows::Win32::Foundation::RECT;

const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

pub fn mixed_drag(f: &mut Fails) {
    let tabs = json!([{"id": 1, "title": "From", "system": ["ThisPc"], "sort": "Custom", "order": [THIS_PC, "a.txt", "b.txt"]}]);
    let cfg = json!({"fences": [
        fence(1, (120, 160), (440, 240), tabs, json!({})),
        fence(2, (640, 160), (440, 240), json!([{"id": 2, "title": "To"}]), json!({}))]});
    let mut r = Run::new("mixed", cfg, &[("1/a.txt", "x"), ("1/b.txt", "x")], &[]);
    r.start();
    let (a, b) = (r.hwnd(1), r.hwnd(2));
    click(icon(a, 0));
    sleep(300);
    chord(&[VK_CONTROL, VK_A]);
    sleep(300);
    let to = rect(b);
    support::drag(icon(a, 0), ((to.left + to.right) / 2, (to.top + to.bottom) / 2));
    let moved = wait(5, || files_of(&r, 2) == ["a.txt", "b.txt"]);
    let icon_too = wait(3, || r.cfg(2)["tabs"][0]["system"].to_string().contains("ThisPc"));
    check(
        f,
        moved && icon_too,
        &format!("a system icon dragged with files takes them along (files {:?}, This PC {icon_too})", files_of(&r, 2)),
    );
    r.quit();
}

fn drop_from_explorer(files: &[&std::path::Path], to: (i32, i32)) {
    let w = work();
    let (left, top) = (w.right - scale(200), w.top + scale(60));
    let from = support::source::explorer(RECT { left, top, right: left + scale(160), bottom: top + scale(120) }, files);
    sleep(400);
    support::drag((left + scale(80), top + scale(60)), to);
    sleep(400);
    support::uncover(from);
}

pub fn on_a_program(f: &mut Fails) {
    let of = |id: u64, x: i32| fence(id, (x, 160), (340, 240), json!([{"id": id, "title": format!("F{id}")}]), json!({}));
    let mut r = Run::new("open", json!({"fences": [of(1, 120), of(2, 520)]}), &[("2/mine.txt", "x")], &[]);
    let got = r.root.join("got.txt");
    let run = r.data.join("fences").join("1").join("run.cmd");
    fs::create_dir_all(run.parent().unwrap()).unwrap();
    fs::write(&run, format!("@echo %~nx1> \"{}\"\r\n", got.display())).unwrap();
    let apart = r.root.join("apart");
    fs::create_dir_all(&apart).unwrap();
    let (doc, prog) = (apart.join("letter.txt"), apart.join("tool.cmd"));
    fs::write(&doc, "x").unwrap();
    fs::write(&prog, "@exit\r\n").unwrap();
    r.start();
    let on = icon(r.hwnd(1), 0);
    let opened = || fs::read_to_string(&got).unwrap_or_default().trim().to_string();
    drop_from_explorer(&[&doc], on);
    let with = wait(8, || opened() == "letter.txt");
    check(
        f,
        with && doc.exists() && files_of(&r, 1) == ["run.cmd"],
        &format!("a document dropped on a program opens with it and stays where it was ({:?}, fence {:?})", opened(), files_of(&r, 1)),
    );
    let _ = fs::remove_file(&got);
    drop_from_explorer(&[&prog], on);
    let placed = wait(5, || files_of(&r, 1).len() == 2);
    sleep(1500);
    check(
        f,
        placed && opened().is_empty(),
        &format!("a program dropped on a program is placed in the fence and starts nothing ({:?}, fence {:?})", opened(), files_of(&r, 1)),
    );
    let _ = fs::remove_file(&got);
    drop_from_explorer(&[&doc, &prog], icon(r.hwnd(1), 0));
    let both = wait(5, || files_of(&r, 1).len() >= 3);
    sleep(1500);
    check(f, both && opened().is_empty(), &format!("and so are a document and a program dropped together (fence {:?})", files_of(&r, 1)));
    let _ = fs::remove_file(&got);
    let at = shown(r.hwnd(1)).iter().position(|n| n == "run.cmd").unwrap_or(0) as i32;
    support::drag(icon(r.hwnd(2), 0), icon(r.hwnd(1), at));
    let with = wait(8, || opened() == "mine.txt");
    check(
        f,
        with && files_of(&r, 2) == ["mine.txt"],
        &format!("a document of another fence dropped on a program opens with it too ({:?}, fence {:?})", opened(), files_of(&r, 2)),
    );
    r.quit();
}

pub fn past_a_folder(f: &mut Fails) {
    [false, true].into_iter().for_each(|on_folder| released(f, on_folder));
}

fn released(f: &mut Fails, on_folder: bool) {
    let tab = json!([{"id": 1, "title": "F", "sort": "Custom", "order": ["Box", "a.txt"]}]);
    let cfg = json!({"fences": [fence(1, (120, 160), (520, 240), tab, json!({}))]});
    let mut r = Run::new("past", cfg, &[("1/a.txt", "x"), ("1/Box/in.txt", "x")], &[("RDI_SLOW_AIM", "900")]);
    let apart = r.root.join("apart");
    fs::create_dir_all(&apart).unwrap();
    let doc = apart.join("letter.txt");
    fs::write(&doc, "x").unwrap();
    r.start();
    let (over, free) = (icon(r.hwnd(1), 0), icon(r.hwnd(1), 3));
    let w = work();
    let (left, top) = (w.right - scale(200), w.top + scale(60));
    let from = support::source::explorer(RECT { left, top, right: left + scale(160), bottom: top + scale(120) }, &[&doc]);
    sleep(400);
    let at = (left + scale(80), top + scale(60));
    point(at);
    sleep(200);
    support::press(true);
    support::glide(at, over);
    sleep(300);
    if on_folder {
        support::press(false);
    }
    point(free);
    if !on_folder {
        support::press(false);
    }
    let landed = wait(12, || files_of(&r, 1).len() == 3 || !doc.exists());
    sleep(500);
    let inside = r.data.join("fences").join("1").join("Box").join("letter.txt").exists();
    check(
        f,
        landed && inside == on_folder,
        &format!(
            "a file goes where it is released even when the fence answers late (on the folder {on_folder}: in the folder {inside}, fence {:?})",
            files_of(&r, 1)
        ),
    );
    support::uncover(from);
    r.quit();
}

pub fn on_a_bin_shortcut(f: &mut Fails) {
    let of = |id: u64, x: i32| {
        fence(id, (x, 160), (340, 240), json!([{"id": id, "title": format!("F{id}"), "sort": "Custom", "order": ["Bin.lnk"]}]), json!({}))
    };
    let mut r = Run::new("binned", json!({"fences": [of(1, 120), of(2, 520)]}), &[("2/a.txt", "x"), ("2/b.bat", "x")], &[]);
    let one = r.data.join("fences").join("1");
    fs::create_dir_all(&one).unwrap();
    support::link::to_the_bin(&one.join("Bin.lnk"));
    r.start();
    let to = rect(r.hwnd(1));
    support::drag(icon(r.hwnd(2), 0), (to.right - scale(40), to.bottom - scale(40)));
    let come = || wait(5, || files_of(&r, 1) == ["Bin.lnk", "a.txt"]);
    let back = |times: usize| {
        for _ in 0..times {
            click((to.right - scale(20), to.bottom - scale(20)));
            chord(&[VK_CONTROL, VK_Z]);
            sleep(1200);
        }
    };
    let first = come();
    back(1);
    let undone = files_of(&r, 1) == ["Bin.lnk"];
    support::drag(icon(r.hwnd(2), 0), (to.right - scale(40), to.bottom - scale(40)));
    let moved = first && undone && come();
    support::drag(icon(r.hwnd(2), 0), icon(r.hwnd(1), 0));
    sleep(1500);
    if files_of(&r, 2) == ["b.bat"] {
        chord(&[VK_RETURN]);
    }
    let binned = wait(5, || files_of(&r, 2).is_empty()) && !files_of(&r, 1).contains(&"b.bat".to_string());
    let left = [1, 2].map(|id| files_of(&r, id));
    check(f, moved && binned, &format!("a Recycle Bin shortcut in a fence takes files (moved {moved}, left {left:?})"));
    back(3);
    let kept = files_of(&r, 1).contains(&"a.txt".to_string());
    check(f, binned && kept, &format!("and Ctrl+Z then undoes nothing older (gone {binned}, kept {kept})"));
    r.quit();
}

fn timed(during: impl FnOnce()) -> (f64, f64) {
    let t0 = perf::now();
    during();
    (t0, perf::now())
}

fn loads(r: &mut Run, spans: [(f64, f64); 2]) -> [usize; 2] {
    r.quit();
    let log = perf::log(&r.data);
    spans.map(|s| perf::count(&log, "load", None, s))
}

fn two(tag: &str) -> Run {
    let of = |id: u64, x: i32| fence(id, (x, 160), (340, 240), json!([{"id": id, "title": format!("F{id}")}]), json!({}));
    Run::new(tag, json!({"fences": [of(1, 120), of(2, 520)]}), &[("1/a.txt", "x"), ("2/b.txt", "x")], &[("RDI_PERF", "1")])
}

fn shell_delete(p: &std::path::Path) {
    use windows::{
        Win32::UI::Shell::{FO_DELETE, FOF_NO_UI, SHFILEOPSTRUCTW, SHFileOperationW},
        core::{HSTRING, PCWSTR},
    };
    let from = HSTRING::from(format!("{}\0", p.display()));
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: FOF_NO_UI.0 as u16, ..Default::default() };
    let _ = unsafe { SHFileOperationW(&mut op) };
}

pub fn unrelated_changes(f: &mut Fails) {
    let mut r = two("quiet");
    r.start();
    away();
    sleep(2500);
    let big = r.root.join("elsewhere.bin");
    let first = timed(|| {
        for _ in 0..6 {
            fs::write(&big, vec![7u8; 4 << 20]).unwrap();
            shell_delete(&big);
            sleep(700);
        }
    });
    let last = timed(|| {
        fs::write(r.data.join("fences").join("1").join("new.txt"), "x").unwrap();
        sleep(1500);
    });
    let [n, seen] = loads(&mut r, [first, last]);
    check(
        f,
        n == 0 && seen >= 1,
        &format!("files deleted elsewhere on the disk never reload a fence ({n} loads), a new file in it does ({seen})"),
    );
}

pub fn busy_log(f: &mut Fails) {
    use std::io::Write;
    let mut r = two("log");
    r.start();
    away();
    sleep(2500);
    let path = r.data.join("fences").join("1").join("a.txt");
    let first = timed(|| {
        for i in 0..100 {
            let mut o = fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(o, "line {i}").unwrap();
            drop(o);
            sleep(100);
        }
    });
    sleep(4000);
    let last = timed(|| {
        fs::write(r.data.join("fences").join("1").join("late.txt"), "x").unwrap();
        sleep(1200);
    });
    let names = shown(r.hwnd(1));
    let [n, after] = loads(&mut r, [first, last]);
    check(
        f,
        (1..=9).contains(&n),
        &format!("a log written ten times a second in a fence reloads it less and less often ({n} loads in 10 s)"),
    );
    check(f, after >= 1 && names == ["a.txt", "late.txt"], &format!("and a new file still shows at once ({after}, {names:?})"));
}

pub fn drive_root(f: &mut Fails) {
    let cfg = json!({"fences": [fence(1, (120, 160), (340, 240), json!([{"id": 1, "title": "Drives"}]), json!({}))]});
    let mut r = Run::new("drive", cfg, &[("1/a.txt", "x")], &[]);
    r.start();
    let b = rect(r.hwnd(1));
    click((b.right - scale(18), b.bottom - scale(18)));
    clip::set_files(&[std::path::Path::new("C:\\")]);
    sleep(300);
    chord(&[VK_CONTROL, VK_V]);
    wait(5, || files_of(&r, 1).len() == 2);
    let names = files_of(&r, 1);
    let link = names.iter().find(|n| n.ends_with(".lnk")).cloned().unwrap_or_default();
    check(f, link.len() > ".lnk".len() + 1, &format!("a drive pasted in a fence becomes a shortcut that has a name ({names:?})"));
    r.quit();
}
