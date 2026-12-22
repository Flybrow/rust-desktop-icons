use super::{batch::Batch, movable};
use crate::{app::with, domain::matching::expired, i18n::T, keep, report, store, tray};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const TIMER: usize = tray::timers::AGE;
const FIRST_MS: u32 = 60_000;
const EVERY_MS: u32 = 3_600_000;
const BUDGET: usize = 2000;

thread_local! {
    static FAILED: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
    static MOVED: RefCell<HashMap<(u64, String), SystemTime>> = Default::default();
}

fn every(normal: u32) -> u32 {
    std::env::var("RDI_AGE_MS").ok().filter(|_| cfg!(debug_assertions)).and_then(|v| v.parse().ok()).unwrap_or(normal)
}

pub fn start() {
    tray::timers::set(TIMER, Some(every(FIRST_MS)));
}

fn newest(p: &Path, m: fs::Metadata, budget: &mut usize, recent: SystemTime) -> Option<SystemTime> {
    let mut t = m.modified().ok()?;
    if m.is_dir() {
        for e in fs::read_dir(p).ok()? {
            if t > recent {
                break;
            }
            *budget = budget.checked_sub(1)?;
            let e = e.ok()?;
            t = t.max(newest(&e.path(), e.metadata().ok()?, budget, recent)?);
        }
    }
    Some(t)
}

fn age_within(p: &Path, days: u32, budget: &mut usize) -> Option<u64> {
    let recent = SystemTime::now().checked_sub(std::time::Duration::from_secs(days as u64 * 86_400)).unwrap_or(SystemTime::UNIX_EPOCH);
    newest(p, fs::symlink_metadata(p).ok()?, budget, recent)?.elapsed().ok().map(|d| d.as_secs())
}

fn age(p: &Path, days: u32) -> Option<u64> {
    age_within(p, days, &mut { BUDGET })
}

pub fn run() {
    if crate::win::buttons_down() || crate::fence::renaming() {
        return tray::timers::set(TIMER, Some(super::RETRY_MS));
    }
    crate::undo::apart(|| {
        expire();
        super::games::recheck();
    });
}

fn prune() {
    FAILED.with(|f| f.borrow_mut().retain(|p| p.exists()));
}

fn dated(p: &Path) -> Option<SystemTime> {
    fs::symlink_metadata(p).ok()?.modified().ok()
}

fn sent(tab: u64, p: &Path, at: Option<SystemTime>) {
    if let Some(t) = at {
        MOVED.with(|m| m.borrow_mut().insert((tab, store::name(p).to_lowercase()), t));
    }
}

fn put_back(tab: u64, p: &Path) -> bool {
    MOVED.with(|m| m.borrow().get(&(tab, store::name(p).to_lowercase())).is_some_and(|t| Some(*t) == dated(p)))
}

fn expire() {
    tray::timers::set(TIMER, Some(every(EVERY_MS)));
    prune();
    let Some(cfg) = with(|a| a.cfg.clone()) else { return };
    let keep = cfg.keep_on_desktop && keep::live();
    let (mut batch, mut errors) = (Batch::new(keep), vec![]);
    for (f, t, e) in cfg.due() {
        let (Some(tab), Some(to)) = (cfg.tab(f, t), cfg.tab(e.fence, e.tab)) else { continue };
        let items: Vec<PathBuf> =
            if keep { tab.pins.iter().map(|p| p.path.clone()).collect() } else { store::list(&store::tab_dir(tab)).unwrap_or_default() };
        let stays = |p: &Path| !movable(p) || put_back(t, p) || !to.takes(&store::name(p), p.is_dir());
        for p in items.into_iter().filter(|p| !stays(p) && age(p, e.days).is_some_and(|a| expired(a, e.days))) {
            let at = dated(&p);
            match batch.put(&cfg, &p, (e.fence, e.tab)) {
                Ok(true) => {
                    sent(t, &p, at);
                    batch.from(f)
                }
                Ok(false) => {}
                Err((x, true)) => report::log(&x),
                Err((x, _)) if FAILED.with(|f| f.borrow_mut().insert(p.clone())) => errors.push(x),
                Err((x, _)) => report::log(&x),
            }
        }
    }
    errors.extend(batch.finish());
    report::failures(T::ErrMove, &errors);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::windows::fs::OpenOptionsExt, time::Duration};

    fn aged(p: &Path, days: u64) {
        let f = fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(days * 86_400)).unwrap();
    }

    #[test]
    fn a_folder_is_as_old_as_its_newest_file() {
        let d = std::env::temp_dir().join(format!("rdi-age-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let deep = d.join("project").join("src");
        fs::create_dir_all(&deep).unwrap();
        fs::write(d.join("old.txt"), "o").unwrap();
        fs::write(deep.join("new.rs"), "n").unwrap();
        aged(&d.join("old.txt"), 90);
        aged(&deep, 90);
        aged(&d.join("project"), 90);
        assert!(age(&d.join("old.txt"), 30).is_some_and(|a| a >= 89 * 86_400));
        assert!(age(&d.join("project"), 30).is_some_and(|a| a < 86_400));
        aged(&deep.join("new.rs"), 60);
        assert!(age(&d.join("project"), 30).is_some_and(|a| (59 * 86_400..61 * 86_400).contains(&a)));
        assert!(age(&d.join("missing"), 30).is_none());
        (0..50).for_each(|i| fs::write(deep.join(format!("f{i}")), "x").unwrap());
        [&deep, &d.join("project")].iter().for_each(|p| aged(p, 90));
        let mut left = 40;
        assert!(age_within(&d.join("project"), 30, &mut left).is_some() && left >= 35, "one recent file is enough: {left}");
        (0..50).for_each(|i| aged(&deep.join(format!("f{i}")), 60));
        assert_eq!(age_within(&d.join("project"), 30, &mut 40), None, "a folder too big to check is left alone");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_change_deep_inside_a_project_keeps_it_young() {
        let d = std::env::temp_dir().join(format!("rdi-deep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let inner = d.join(r"src\main\java\com\acme\app");
        fs::create_dir_all(&inner).unwrap();
        fs::write(inner.join("App.java"), "x").unwrap();
        inner.ancestors().take_while(|p| p.starts_with(&d)).for_each(|p| aged(p, 90));
        assert!(age(&d, 30).is_some_and(|a| a < 86_400), "the file saved today counts, however deep it is");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_brought_back_is_not_taken_again_until_it_changes() {
        let d = std::env::temp_dir().join(format!("rdi-back-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("Old.txt");
        fs::write(&p, "x").unwrap();
        aged(&p, 90);
        assert!(!put_back(7, &p));
        sent(7, &p, dated(&p));
        assert!(put_back(7, &p) && put_back(7, &d.join("old.TXT")) && !put_back(8, &p), "only the tab it left");
        aged(&p, 60);
        assert!(!put_back(7, &p), "a file saved since then follows the rule again");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_rule_of_thousands_of_years_is_not_a_crash() {
        let file = std::env::current_exe().unwrap();
        assert!([200_000, u32::MAX].iter().all(|days| age(&file, *days).is_some()));
    }

    #[test]
    fn failures_of_files_that_are_gone_are_forgotten() {
        let here = std::env::temp_dir();
        FAILED.with(|f| f.borrow_mut().extend([here.join("rdi-gone-file.txt"), here.clone()]));
        prune();
        assert_eq!(FAILED.with(|f| f.borrow().clone()), HashSet::from([here]), "the set never grows with files that left");
    }
}
