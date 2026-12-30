pub mod age;
mod awaited;
mod batch;
mod games;
mod ready;

use crate::{
    app::with, domain::kind::ignored, domain::pins::key, fence, i18n::T, keep, report, shell, shell::hide::Desk, store, tray,
    win::buttons_down,
};
use std::{
    collections::HashSet,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::WM_APP};

use awaited::awaited;
pub use awaited::{expect_on_desktop, unexpect_on_desktop};

pub const WM_DESK: u32 = WM_APP + 20;
pub const TIMER: usize = tray::timers::RULES;
const OWN_SHORTCUT: &str = "Rust Desktop Icons.lnk";
const CHANGED_MS: u32 = 2000;
const TOUCHED_MS: u32 = 10_000;
const CALM_MS: u32 = 600;
const RETRY_MS: u32 = 3000;
const RETRY_MAX: u32 = 60_000;

thread_local! {
    static BLIND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DESKS: std::cell::RefCell<Vec<PathBuf>> = Default::default();
    static LATER: std::cell::RefCell<Vec<PathBuf>> = Default::default();
    static WAITING: std::cell::RefCell<(HashSet<PathBuf>, u32)> = std::cell::RefCell::new((HashSet::new(), 0));
    static HELD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static AGAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LET_BY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn deferred(all: bool) -> bool {
    if HELD.get() == 0 {
        return false;
    }
    if all {
        AGAIN.set(true);
    }
    true
}

pub fn held<R>(f: impl FnOnce() -> R) -> R {
    HELD.set(HELD.get() + 1);
    let r = f();
    HELD.set(HELD.get() - 1);
    r
}

fn retry_in(pending: &HashSet<PathBuf>) -> u32 {
    WAITING.with(|w| {
        let mut w = w.borrow_mut();
        let rounds = if w.0 == *pending { w.1 + 1 } else { 0 };
        *w = (pending.clone(), rounds);
        (RETRY_MS << rounds.saturating_sub(5).min(5)).min(RETRY_MAX)
    })
}

fn seen_after(now: Listed, first: &HashSet<PathBuf>, known: &HashSet<PathBuf>, pending: &HashSet<PathBuf>) -> HashSet<PathBuf> {
    let unread = |p: &PathBuf| p.parent().is_some_and(|d| now.1.iter().any(|f| shell::same_path(d, f)));
    let kept = known.iter().filter(|p| unread(p)).cloned().collect::<Vec<_>>();
    now.0.into_iter().filter(|p| (first.contains(p) || known.contains(p)) && !pending.contains(p)).chain(kept).collect()
}

type Listed = (HashSet<PathBuf>, Vec<PathBuf>);

fn loose(
    listed: HashSet<PathBuf>,
    reach: impl Fn(&Path) -> bool,
    pinned: &HashSet<String>,
    movable: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    listed.into_iter().filter(|p| reach(p) && !pinned.contains(&key(p)) && movable(p)).collect()
}

#[cfg(test)]
fn rebound(old: Option<HashSet<PathBuf>>, listed: Option<HashSet<PathBuf>>) -> Option<HashSet<PathBuf>> {
    rebound_to(old, listed, true)
}

fn rebound_to(old: Option<HashSet<PathBuf>>, listed: Option<HashSet<PathBuf>>, same: bool) -> Option<HashSet<PathBuf>> {
    if same { old.or(listed) } else { listed.or(old) }
}

fn listing(desks: &[PathBuf]) -> Option<Listed> {
    shell::listed(desks).map_err(|e| report::log(&format!("auto-sort: {e}"))).ok().map(|(all, failed)| (HashSet::from_iter(all), failed))
}

fn entries(desks: &[PathBuf]) -> Option<HashSet<PathBuf>> {
    listing(desks).map(|l| l.0)
}

fn movable(p: &Path) -> bool {
    let hidden = fs::metadata(p).is_ok_and(|m| m.file_attributes() & 0x6 != 0);
    !ignored(&store::name(p), hidden, OWN_SHORTCUT)
}

pub fn watch(tray: HWND) {
    age::start();
    bind(tray);
}

pub fn bind(tray: HWND) {
    let desks = shell::desktops();
    if shell::desktop().is_none() {
        tray::timers::set(TIMER, Some(RETRY_MAX));
    }
    let Some(desk) = desks.first() else { return report::log("auto-sort: no desktop folder") };
    let watches: Vec<Option<shell::Watch>> = desks.iter().map(|d| shell::Watch::new(tray, d, WM_DESK)).collect();
    BLIND.set(blind(&watches.iter().map(Option::is_some).collect::<Vec<_>>()));
    #[cfg(debug_assertions)]
    BLIND.set(BLIND.get() || std::env::var_os("RDI_BLIND").is_some_and(|p| Path::new(&p).exists()));
    let (seen, w) = (entries(&desks), watches.into_iter().flatten().collect::<Vec<_>>());
    if BLIND.get() && with(|a| a.cfg.auto_sort) == Some(true) {
        report::cannot_start(T::AutoSort, &desk.display().to_string());
    }
    let same = DESKS.with(|d| std::mem::replace(&mut *d.borrow_mut(), desks.clone()) == desks);
    with(|a| {
        a.seen = rebound_to(a.seen.take(), seen, same);
        a.desk = w;
    });
}

fn blind(watched: &[bool]) -> bool {
    !watched.first().copied().unwrap_or(false)
}

pub fn warn_blind() {
    if BLIND.get() && with(|a| a.cfg.auto_sort) == Some(true) {
        let desk = shell::desktop().map(|d| d.display().to_string()).unwrap_or_default();
        report::cannot_start(T::AutoSort, &desk);
    }
}

fn wait_for(touched: bool, asked: bool) -> Option<u32> {
    match (touched, asked) {
        (true, true) => None,
        (true, false) => Some(TOUCHED_MS),
        (false, _) => Some(CHANGED_MS),
    }
}

pub fn changed(event: isize) {
    if let Some(ms) = wait_for(shell::touched_only(event), ASKED.replace(true)) {
        tray::timers::set(TIMER, Some(ms));
    }
}

pub fn ignore(p: PathBuf) {
    games::forget(&p);
    with(|a| a.seen.as_mut().map(|s| s.insert(p)));
}

pub fn brought_back(p: PathBuf) {
    ignore(p.clone());
    if shell::on_desktop(&p).is_some() {
        uncover_soon(vec![p]);
    }
}

pub fn sheltered<R>(dir: &Path, f: impl FnOnce() -> R) -> R {
    let Some(desk) = shell::desktop_of(dir) else { return f() };
    held(|| {
        let before = entries(std::slice::from_ref(&desk)).unwrap_or_default();
        let r = f();
        entries(&[desk]).unwrap_or_default().into_iter().filter(|p| !before.contains(p)).for_each(ignore);
        r
    })
}

pub fn uncover_soon(paths: Vec<PathBuf>) {
    LATER.with(|l| l.borrow_mut().extend(paths));
    tray::timers::set(TIMER, Some(1500));
}

pub fn uncover(paths: &[PathBuf]) -> bool {
    if paths.is_empty() || !keep::live() {
        return true;
    }
    if buttons_down() {
        return false;
    }
    if let Some(d) = Desk::open() {
        d.uncover(paths, &fence::footprints());
    }
    true
}

fn gives_way(moving: bool) -> bool {
    let first = moving && !LET_BY.get();
    LET_BY.set(first);
    first
}

pub fn run(tray: bool, all: bool) {
    if deferred(all) || !all && buttons_down() {
        return tray::timers::set(TIMER, Some(RETRY_MS));
    }
    if !all && gives_way(fence::moving()) {
        return tray::timers::set(TIMER, Some(CALM_MS));
    }
    ASKED.set(false);
    let all = all || AGAIN.take();
    if shell::desktop().is_none() {
        return unreachable(tray, all);
    }
    if let Some(t) = tray::hwnd().filter(|_| DESKS.with(|d| *d.borrow() != shell::desktops())) {
        bind(t);
    }
    keep::reconcile();
    crate::undo::apart(|| sort(tray, all));
}

fn unreachable(tray: bool, all: bool) {
    if all {
        report::cannot_start(T::SortNow, "Desktop");
    }
    if tray {
        tray::timers::set(TIMER, Some(RETRY_MAX));
    }
}

fn sort(tray: bool, all: bool) {
    if tray {
        tray::timers::set(TIMER, None);
    }
    let (desks, user) = (shell::desktops(), shell::desktop());
    let Some((cfg, seen)) = with(|a| (a.cfg.clone(), a.seen.clone())) else { return };
    let (mut errors, mut pending) = (vec![], HashSet::new());
    let (pinned, keep) = (cfg.pin_keys(), cfg.keep_on_desktop && keep::live());
    let mut batch = batch::Batch::new(keep);
    let Some(listed) = entries(&desks) else {
        if all {
            report::cannot_start(T::SortNow, &user.as_deref().map(|d| d.display().to_string()).unwrap_or_default());
        } else if tray {
            tray::timers::set(TIMER, Some(RETRY_MAX));
        }
        return;
    };
    let first = listed.clone();
    let loose = loose(listed, |p| keep || p.parent() == user.as_deref(), &pinned, movable);
    let fresh: Vec<PathBuf> = seen.map_or(vec![], |seen| loose.iter().filter(|p| !seen.contains(*p) && !awaited(p)).cloned().collect());
    if all || cfg.auto_sort {
        let (known, renaming) = (games::Known::new(), !all && shell::hide::renaming());
        for p in if all { loose } else { fresh.clone() } {
            let kinds = games::kinds(&p, &known);
            let target = cfg.target_for((&store::name(&p), p.is_dir()), &kinds);
            if !all && !keep && ready::online_only(&p) {
                continue;
            }
            let waited = ready::waited(&p);
            let reserved = !keep && target.is_some() && ready::reserved(&p, if all { ready::BIG_WAIT } else { waited });
            let unruled = p.is_dir() && target.is_none();
            if reserved || !all && (renaming || !unruled && !ready::settled(&p, waited)) {
                pending.insert(p);
                continue;
            }
            match target.map(|ft| batch.put(&cfg, &p, ft)) {
                Some(Ok(true)) => {}
                Some(Err((_, true))) if !all => _ = pending.insert(p),
                Some(Err((e, _))) => errors.push(e),
                Some(Ok(false)) => {}
                None => games::wait(&p, &kinds),
            }
        }
    }
    errors.extend(batch.finish());
    let pins = with(|a| a.cfg.pin_keys());
    let later = LATER.with(|l| std::mem::take(&mut *l.borrow_mut()));
    let left: Vec<PathBuf> = fresh.into_iter().filter(|p| p.exists() && pins.as_ref().is_some_and(|k| !k.contains(&key(p)))).collect();
    let later: Vec<PathBuf> = later.into_iter().filter(|p| p.exists() && !left.contains(p)).collect();
    if !uncover(&[left.as_slice(), later.as_slice()].concat()) {
        pending.extend(left);
        uncover_soon(later);
    }
    if let Some(now) = listing(&desks) {
        with(|a| {
            let known = a.seen.take().unwrap_or_default();
            a.seen = Some(seen_after(now, &first, &known, &pending))
        });
    }
    let wait = retry_in(&pending);
    ready::still_waiting(&pending);
    if tray && !pending.is_empty() {
        tray::timers::set(TIMER, Some(wait));
    }
    report::failures(T::ErrMove, &errors);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_lets_a_moving_fence_finish_once() {
        assert_eq!([true, true, false, true, false, false].map(gives_way), [true, false, false, true, false, false]);
    }

    #[test]
    fn a_desktop_that_cannot_be_read_does_not_stop_the_others() {
        let d = std::env::temp_dir().join(format!("rdi-listed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.txt"), "x").unwrap();
        let gone = d.join("missing");
        assert_eq!(
            shell::listed(&[d.clone(), gone.clone()]),
            Ok((vec![d.join("a.txt")], vec![gone.clone()])),
            "an unreadable Public desktop is skipped"
        );
        let public = gone.join("old.lnk");
        let seen = seen_after(
            (HashSet::from([d.join("a.txt")]), vec![gone.clone()]),
            &HashSet::new(),
            &HashSet::from([public.clone(), d.join("a.txt")]),
            &HashSet::new(),
        );
        assert!(
            seen.contains(&public),
            "icons of a desktop that could not be read stay seen, so they are not sorted as new once it reads again"
        );
        let pinned = HashSet::from([key(&d.join("pinned.txt"))]);
        let looked = std::cell::Cell::new(0);
        let left = loose(
            HashSet::from([d.join("pinned.txt"), d.join("a.txt")]),
            |_| true,
            &pinned,
            |_| {
                looked.set(looked.get() + 1);
                true
            },
        );
        assert_eq!((left, looked.get()), (vec![d.join("a.txt")], 1), "a pinned file is skipped before its attributes are read");
        assert!(shell::listed(&[gone, d.clone()]).is_err(), "the user's own desktop must be readable");
        assert!(blind(&[false, true]) && !blind(&[true, false]) && blind(&[]), "auto-sort is blind when the user's desktop is not watched");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn sort_now_asked_while_a_paste_holds_the_passes_runs_once_it_ends() {
        held(|| held(|| assert!(deferred(true) && deferred(false), "no pass while a paste is held")));
        assert!(!deferred(false), "the hold ends with the paste");
        assert!(AGAIN.take(), "the sort of the whole desktop is still owed");
    }

    #[test]
    fn files_that_arrive_during_a_pass_are_sorted_by_the_next_one() {
        let set = |v: &[&str]| v.iter().map(PathBuf::from).collect::<HashSet<_>>();
        let seen = seen_after((set(&["a", "b", "late"]), vec![]), &set(&["a", "b"]), &set(&["old"]), &set(&["b"]));
        assert_eq!(seen, set(&["a"]), "a file listed only after the pass stays unseen, a waiting one too");
        assert_eq!(
            seen_after((set(&["x"]), vec![]), &set(&[]), &set(&["x"]), &set(&[])),
            set(&["x"]),
            "files the app put there itself stay seen"
        );
        assert_eq!(
            rebound(Some(set(&["a"])), Some(set(&["a", "waiting"]))),
            Some(set(&["a"])),
            "Explorer restarting does not mark waiting files seen"
        );
        assert_eq!(rebound(None, Some(set(&["a"]))), Some(set(&["a"])));
        assert_eq!(
            rebound_to(Some(set(&["C:/Desk/a"])), Some(set(&["D:/OneDrive/Desk/b"])), false),
            Some(set(&["D:/OneDrive/Desk/b"])),
            "a moved Desktop starts from its own listing"
        );
    }

    #[test]
    fn a_file_rewritten_all_day_does_not_hold_back_the_others() {
        assert_eq!(wait_for(false, false), Some(CHANGED_MS));
        assert_eq!(wait_for(false, true), Some(CHANGED_MS), "files still arriving push the pass back");
        assert_eq!(wait_for(true, false), Some(TOUCHED_MS));
        assert_eq!(wait_for(true, true), None, "a file being written never pushes back a pass already asked");
    }

    #[test]
    fn a_file_that_keeps_waiting_is_retried_less_often() {
        let p = HashSet::from([PathBuf::from("busy.docx")]);
        let waits: Vec<u32> = (0..12).map(|_| retry_in(&p)).collect();
        assert_eq!(waits[..6], [RETRY_MS; 6]);
        assert_eq!(waits[6..], [6000, 12000, 24000, 48000, RETRY_MAX, RETRY_MAX]);
        assert_eq!(retry_in(&HashSet::from([PathBuf::from("new.txt")])), RETRY_MS, "new files start fast again");
    }

    #[test]
    fn hidden_and_half_written_files_stay_on_the_desktop() {
        let d = std::env::temp_dir().join(format!("rdi-rules-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let old = d.join("old.txt");
        fs::write(&old, "x").unwrap();
        let hidden = d.join("hidden.txt");
        fs::write(&hidden, "h").unwrap();
        crate::win::silent("attrib").arg("+h").arg(&hidden).status().unwrap();
        assert!(movable(&old) && !movable(&hidden) && !movable(&d.join("a.crdownload")) && !movable(&d.join(OWN_SHORTCUT)));
        fs::remove_dir_all(d).unwrap();
    }
}
