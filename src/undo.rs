use crate::{
    app::with,
    backup,
    domain::{
        Config,
        history::{History, Op},
    },
    i18n::T,
    report, store,
};
use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
};

const GONE: i32 = windows::Win32::Foundation::ERROR_PATH_NOT_FOUND.0 as i32;

thread_local! {
    static HISTORY: RefCell<History> = RefCell::new(History::default());
}

fn now() -> Option<Config> {
    with(|a| a.cfg.clone())
}

pub fn step<R>(f: impl FnOnce() -> R) -> R {
    recorded_step(now, f).0
}

fn recorded_step<R>(snap: fn() -> Option<Config>, f: impl FnOnce() -> R) -> (R, bool) {
    let open = HISTORY.with(|h| h.borrow_mut().begin(snap));
    let out = f();
    let recorded = open && HISTORY.with(|h| h.borrow_mut().end(snap));
    if recorded {
        crate::settings::follow();
        for (before, tab) in crate::fence::note_edits() {
            HISTORY.with(|h| h.borrow_mut().under_last(before, tab));
        }
    }
    (out, recorded)
}

pub fn snapshot() -> Option<Config> {
    now()
}

pub fn note_since(before: Config, tab: u64) {
    match HISTORY.with(|h| h.borrow().open()) {
        true => HISTORY.with(|h| h.borrow_mut().under_open(before, tab)),
        false => since(before),
    }
}

pub fn apart<R>(f: impl FnOnce() -> R) -> R {
    apart_with(now, f)
}

fn apart_with<R>(snap: fn() -> Option<Config>, f: impl FnOnce() -> R) -> R {
    paused_with(snap, || recorded_step(snap, f).0)
}

pub fn paused<R>(f: impl FnOnce() -> R) -> R {
    paused_with(now, f)
}

fn paused_with<R>(snap: fn() -> Option<Config>, f: impl FnOnce() -> R) -> R {
    HISTORY.with(|h| h.borrow_mut().pause());
    let out = f();
    HISTORY.with(|h| h.borrow_mut().unpause(snap));
    out
}

pub fn since(before: Config) {
    let held = HISTORY.with(|h| h.borrow_mut().suspend());
    let recorded = HISTORY.with(|h| h.borrow_mut().begin(|| Some(before))) && HISTORY.with(|h| h.borrow_mut().end(now));
    HISTORY.with(|h| h.borrow_mut().resume(held, recorded, now()));
}

pub fn forget() {
    let now = now();
    HISTORY.with(|h| h.borrow_mut().clear(now.as_ref()));
}

pub fn seal() {
    let _ = HISTORY.try_with(|h| h.try_borrow_mut().map(|mut h| h.seal()));
}

fn note(op: Op) {
    let _ = HISTORY.try_with(|h| h.try_borrow_mut().map(|mut h| h.note(op)));
}

pub fn moved(from: &Path, to: &Path) {
    note(Op::Moved(from.to_path_buf(), to.to_path_buf()));
}

pub fn created(p: &Path) {
    note(Op::Created(p.to_path_buf(), crate::shell::file_id(p)));
}

fn stamp(p: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(p).ok()?.modified().ok()
}

pub fn copied(p: &Path) {
    note(Op::Copied(p.to_path_buf(), crate::shell::file_id(p), stamp(p)));
}

pub fn shortcut(vk: u16) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_MENU, VK_Z};
    vk == VK_Z.0 && crate::win::key_down(VK_CONTROL) && !crate::win::key_down(VK_MENU)
}

pub fn available() -> bool {
    HISTORY.with(|h| h.borrow().any())
}

fn back(from: &Path, to: &Path) -> io::Result<PathBuf> {
    let (dir, name) = (from.parent().ok_or(io::ErrorKind::InvalidInput)?, from.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    if crate::shell::same_path(&dir.join(name), to) {
        return store::rename_new(to, from).map(|_| from.to_path_buf());
    }
    store::move_named(to, dir, name)
}

type Renames = Vec<(PathBuf, PathBuf)>;

type Remove<'a> = &'a dyn Fn(&Path) -> io::Result<()>;

fn revert(ops: &[Op], recycle: Remove) -> (Vec<String>, Renames) {
    let (mut errors, mut put): (Vec<String>, Renames) = (vec![], vec![]);
    let drop = |p: &Path, by: Remove| by(p).err().map(|e| format!("{} ({e})", store::name(p)));
    let current = |put: &mut Renames, p: &PathBuf| match put.iter().position(|(from, _)| from == p) {
        Some(i) => put.remove(i).1,
        None => p.clone(),
    };
    let ours = |p: &Path, id: u64| id != 0 && crate::shell::file_id(p) == id;
    for op in ops.iter().rev() {
        match op {
            Op::Moved(from, to) => {
                let to = current(&mut put, to);
                let failed = match to.exists() {
                    true => back(from, &to).map(|p| {
                        crate::rules::brought_back(p.clone());
                        put.extend((p != *from).then(|| (from.clone(), p)));
                    }),
                    false if to.parent().is_some_and(|d| !d.exists()) => Err(io::Error::from_raw_os_error(GONE)),
                    false => Ok(()),
                };
                errors.extend(failed.err().map(|e| format!("{} ({e})", store::name(&to))));
            }
            Op::Created(p, id) if ours(p, *id) => errors.extend(drop(p, &|p| fs::remove_file(p))),
            Op::Copied(p, id, at) if ours(p, *id) && at.is_some() && stamp(p) == *at => errors.extend(drop(p, recycle)),
            Op::Created(..) | Op::Copied(..) | Op::Lasting => {}
        }
    }
    (errors, put)
}

fn follow(c: &mut Config, put: &[(PathBuf, PathBuf)]) {
    put.iter().rev().for_each(|(from, to)| _ = c.renamed(from, to, store::tab_dir));
}

pub fn undo() {
    if let Some(at) = now() {
        HISTORY.with(|h| h.borrow_mut().cut(&at));
    }
    let Some(step) = HISTORY.with(|h| h.borrow_mut().pop()) else { return };
    let held = HISTORY.with(|h| h.borrow_mut().suspend());
    let (errors, put) = revert(&step.ops, &crate::shell::recycle);
    let mut before = match now() {
        Some(now) => crate::domain::history::keep_tabs(step.before, &now),
        None => step.before,
    };
    follow(&mut before, &put);
    crate::app::screens::catch_up(&mut before);
    backup::adopt(|c| c.rewind(before));
    HISTORY.with(|h| h.borrow_mut().resume(held, true, now()));
    crate::fence::reload_all();
    crate::settings::follow();
    report::failures(T::ErrMove, &errors);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    fn revert(ops: &[Op]) -> (Vec<String>, Renames) {
        super::revert(ops, &|p| panic!("{} went to the Recycle Bin", p.display()))
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rdi-undo-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn moved(from: &Path, dir: &Path) -> Op {
        Op::Moved(from.to_path_buf(), store::move_into(from, dir).unwrap())
    }

    #[test]
    fn files_go_back_in_reverse_order() {
        let d = tmp("order");
        let (desk, a, b) = (d.join("desk"), d.join("a"), d.join("b"));
        fs::create_dir_all(&desk).unwrap();
        fs::write(desk.join("x.txt"), "x").unwrap();
        let first = moved(&desk.join("x.txt"), &a);
        let second = moved(&a.join("x.txt"), &b);
        fs::remove_dir_all(&desk).unwrap();
        let (link, unknown) = (d.join("link.lnk"), d.join("unknown.lnk"));
        [&link, &unknown].iter().for_each(|p| fs::write(p, "l").unwrap());
        let made = Op::Created(link.clone(), crate::shell::file_id(&link));
        let errors = revert(&[first, second, made, Op::Created(unknown.clone(), 0)]).0;
        assert!(unknown.exists(), "a file that was never identified may be somebody else's");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(fs::read_to_string(desk.join("x.txt")).unwrap(), "x");
        assert!(!a.join("x.txt").exists() && !b.join("x.txt").exists() && !d.join("link.lnk").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_automatic_step_is_seen_even_when_the_history_is_full() {
        (0..crate::domain::history::CAP + 2).for_each(|_| since(Config::default()));
        fn sorted() -> Option<Config> {
            Some(Config { lang: Some("sorted".into()), ..Config::default() })
        }
        assert!(HISTORY.with(|h| h.borrow_mut().begin(|| Some(Config::default()))));
        apart_with(sorted, || created(Path::new("pinned.lnk")));
        let before = HISTORY.with(|h| h.borrow().held().cloned());
        assert_eq!(before, sorted(), "the menu step starts after the sort, so undoing it keeps what the sort did");
        HISTORY.with(|h| h.borrow_mut().end(|| Some(Config::default())));
    }

    #[test]
    fn what_is_done_under_the_alert_of_an_automatic_pass_is_undone_once() {
        thread_local!(static AT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        fn snap() -> Option<Config> {
            Some(Config { roll_ms: AT.get(), ..Config::default() })
        }
        let count = || HISTORY.with(|h| h.borrow().count());
        let n = count();
        assert!(HISTORY.with(|h| h.borrow_mut().begin(snap)));
        apart_with(snap, || {
            created(Path::new("sorted.lnk"));
            paused_with(snap, || {
                AT.set(1);
                recorded_step(snap, || AT.set(2));
            });
        });
        HISTORY.with(|h| h.borrow_mut().end(snap));
        assert_eq!(count(), n + 2, "the sort and the change made under its alert, not the action that asked for the sort");
    }

    #[test]
    fn a_change_recorded_during_another_action_is_its_own_step() {
        let count = || HISTORY.with(|h| h.borrow().count());
        assert!(HISTORY.with(|h| h.borrow_mut().begin(|| Some(Config::default()))));
        let n = count();
        since(Config { lang: Some("de".into()), ..Config::default() });
        assert_eq!(count(), n + 1, "a column resize cut short by Ctrl+Tab is undone on its own");
        HISTORY.with(|h| h.borrow_mut().end(|| Some(Config::default())));
    }

    #[test]
    fn undoing_a_change_of_case_gives_the_old_name_back() {
        let d = tmp("case");
        fs::write(d.join("report.pdf"), "r").unwrap();
        store::rename_new(&d.join("report.pdf"), &d.join("Report.pdf")).unwrap();
        assert!(revert(&[Op::Moved(d.join("report.pdf"), d.join("Report.pdf"))]).0.is_empty());
        let names: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|e| store::name(&e.path())).collect();
        assert_eq!(names, ["report.pdf"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_put_back_under_another_name_is_followed_through_the_whole_step() {
        let d = tmp("chain");
        let (desk, a, b) = (d.join("desk"), d.join("a"), d.join("b"));
        fs::create_dir_all(&desk).unwrap();
        fs::write(desk.join("x.txt"), "mine").unwrap();
        let ops = [moved(&desk.join("x.txt"), &a), moved(&a.join("x.txt"), &b)];
        fs::write(a.join("x.txt"), "somebody else's").unwrap();
        fs::write(desk.join("x.txt"), "new").unwrap();
        let (errors, put) = revert(&ops);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(put, [(desk.join("x.txt"), desk.join("x (2).txt"))], "the pin, place and icon go to the name really used");
        assert_eq!(fs::read_to_string(desk.join("x (2).txt")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(a.join("x.txt")).unwrap(), "somebody else's");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_files_put_back_under_new_names_keep_their_own_pins() {
        let d = tmp("twins");
        let (desk, a) = (d.join("desk"), d.join("a"));
        fs::create_dir_all(&desk).unwrap();
        let paths = ["x (2).txt", "x.txt"].map(|n| desk.join(n));
        paths.iter().for_each(|p| fs::write(p, "mine").unwrap());
        let mut f = crate::domain::Fence::new(1, "A", (0, 0, 300, 200), Default::default());
        f.tabs[0].pins = paths.iter().map(|p| crate::domain::pins::Pin { path: p.clone(), id: 0 }).collect();
        let mut c = Config { fences: vec![f], ..Config::default() };
        let ops = paths.each_ref().map(|p| moved(p, &a));
        fs::write(desk.join("x.txt"), "new").unwrap();
        follow(&mut c, &revert(&ops).1);
        let pins: Vec<String> = c.fences[0].tabs[0].pins.iter().map(|p| store::name(&p.path)).collect();
        assert_eq!(pins, ["x (2) (2).txt", "x (2).txt"], "one pin per file");
        assert!(pins.iter().all(|n| fs::read_to_string(desk.join(n)).unwrap() == "mine"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_on_a_drive_that_is_gone_is_reported() {
        let d = tmp("offline");
        fs::create_dir_all(d.join("stays")).unwrap();
        let op = |to: PathBuf| Op::Moved(d.join("x.txt"), to);
        let errors = revert(&[op(d.join("unplugged").join("x.txt")), op(d.join("stays").join("deleted.txt"))]).0;
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("x.txt ("));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn undo_only_deletes_the_file_it_created() {
        let d = tmp("created");
        let link = d.join("app.lnk");
        fs::write(&link, "ours").unwrap();
        let op = Op::Created(link.clone(), crate::shell::file_id(&link));
        fs::remove_file(&link).unwrap();
        fs::write(&link, "an installer's").unwrap();
        assert!(revert(&[op]).0.is_empty());
        assert_eq!(fs::read_to_string(&link).unwrap(), "an installer's", "a file another program put there since is kept");
        let mine = Op::Created(link.clone(), crate::shell::file_id(&link));
        assert!(revert(&[mine]).0.is_empty() && !link.exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_dropped_from_an_archive_is_undone_unless_it_was_edited_since() {
        let d = tmp("copied");
        let (src, dir) = (d.join("src"), d.join("fence"));
        fs::create_dir_all(src.join("pack")).unwrap();
        ["a.txt", "b.txt"].iter().for_each(|n| fs::write(src.join(n), "x").unwrap());
        HISTORY.with(|h| h.borrow_mut().begin(|| Some(Config::default())));
        let [a, b] = ["a.txt", "b.txt"].map(|n| store::copy_into(&src.join(n), &dir).unwrap());
        let ops = HISTORY.with(|h| h.borrow_mut().suspend()).unwrap().0.ops;
        assert_eq!(ops.len(), 2, "the drop is a step of its own and the older ones stay: {ops:?}");
        fs::OpenOptions::new()
            .write(true)
            .open(&b)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        let binned = RefCell::new(vec![]);
        let recycle = |p: &Path| {
            binned.borrow_mut().push(p.to_path_buf());
            Ok(())
        };
        assert!(super::revert(&ops, &recycle).0.is_empty() && b.exists());
        assert_eq!(binned.into_inner(), [a], "it may be the only copy left: never deleted for good");
        crate::app::fake(Config::default());
        assert!(HISTORY.with(|h| h.borrow_mut().begin(|| Some(Config::default()))));
        ["a.txt", "pack", "b.txt"].iter().for_each(|n| _ = store::copy_into(&src.join(n), &dir).unwrap());
        assert!(!HISTORY.with(|h| h.borrow_mut().end(|| Some(Config::default()))) && !available(), "with a folder, all of it stays");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_renamed_on_its_way_in_gets_its_own_name_back() {
        let d = tmp("renamed");
        let (desk, fence) = (d.join("desk"), d.join("fence"));
        fs::create_dir_all(&desk).unwrap();
        fs::create_dir_all(&fence).unwrap();
        fs::write(fence.join("report.docx"), "other").unwrap();
        fs::write(desk.join("report.docx"), "mine").unwrap();
        let op = moved(&desk.join("report.docx"), &fence);
        assert_eq!(op, Op::Moved(desk.join("report.docx"), fence.join("report (2).docx")));
        assert!(revert(&[op]).0.is_empty());
        assert_eq!(fs::read_to_string(desk.join("report.docx")).unwrap(), "mine");
        assert!(!fence.join("report (2).docx").exists() && fence.join("report.docx").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn undo_never_overwrites_or_fails_on_what_changed_since() {
        let d = tmp("changed");
        let (desk, fence) = (d.join("desk"), d.join("fence"));
        fs::create_dir_all(&desk).unwrap();
        for n in ["same.txt", "gone.txt", "busy.txt"] {
            fs::write(desk.join(n), "old").unwrap();
        }
        let ops: Vec<Op> = ["same.txt", "gone.txt", "busy.txt"].iter().map(|n| moved(&desk.join(n), &fence)).collect();
        fs::write(desk.join("same.txt"), "new").unwrap();
        fs::remove_file(fence.join("gone.txt")).unwrap();
        let hold = fs::OpenOptions::new().read(true).share_mode(0).open(fence.join("busy.txt")).unwrap();
        let errors = revert(&ops).0;
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("busy.txt"));
        assert_eq!(fs::read_to_string(desk.join("same.txt")).unwrap(), "new");
        assert_eq!(fs::read_to_string(desk.join("same (2).txt")).unwrap(), "old");
        assert!(!desk.join("gone.txt").exists() && fence.join("busy.txt").exists());
        drop(hold);
        assert!(revert(&ops[2..]).0.is_empty() && desk.join("busy.txt").exists());
        assert!(revert(&[Op::Created(d.join("missing.lnk"), 0)]).0.is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn file_operations_are_recorded_in_the_running_step() {
        assert!(!available());
        super::moved(Path::new("a"), Path::new("b"));
        assert!(!available());
        step(|| super::moved(Path::new("a"), Path::new("b")));
        assert!(!available());
        since(Config::default());
        assert!(HISTORY.with(|h| h.borrow_mut().pop()).is_some_and(|s| s.ops.is_empty()) && !available());
        assert!(HISTORY.with(|h| h.borrow_mut().begin(|| Some(Config::default()))));
        step(|| {
            super::moved(Path::new("a"), Path::new("b"));
            created(Path::new("c"));
        });
        assert!(!available());
        HISTORY.with(|h| h.borrow_mut().end(|| None));
        assert!(available());
        let ops = HISTORY.with(|h| h.borrow_mut().pop()).unwrap().ops;
        assert_eq!(ops, vec![Op::Moved("a".into(), "b".into()), Op::Created("c".into(), 0)]);
    }
}
