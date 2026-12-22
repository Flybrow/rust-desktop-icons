use crate::{domain::kind::transient, store};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SETTLE: Duration = Duration::from_secs(10);
pub(super) const BIG_WAIT: Duration = Duration::from_secs(600);
const BUDGET: usize = 4000;
const ONLINE_ONLY: u32 = 0x1000 | 0x4_0000 | 0x40_0000;

thread_local! {
    static SINCE: RefCell<HashMap<PathBuf, Instant>> = Default::default();
}

fn fresh(p: &Path, budget: &mut usize) -> bool {
    let Ok(m) = fs::symlink_metadata(p) else { return true };
    if [m.modified(), m.created()].into_iter().flatten().filter_map(|t| t.elapsed().ok()).any(|age| age < SETTLE) {
        return true;
    }
    m.is_dir()
        && fs::read_dir(p).is_ok_and(|r| {
            r.flatten().any(|e| {
                *budget = budget.saturating_sub(1);
                *budget == 0 || fresh(&e.path(), budget)
            })
        })
}

pub(super) fn settled(p: &Path, waited: Duration) -> bool {
    settles(p, BUDGET, waited)
}

fn settles(p: &Path, mut budget: usize, waited: Duration) -> bool {
    fs::metadata(p).is_ok() && (!fresh(p, &mut budget) || budget == 0 && waited >= BIG_WAIT)
}

pub(super) fn reserved(p: &Path, waited: Duration) -> bool {
    let coming = |d: &Path| store::list(d).is_ok_and(|l| l.iter().any(|f| transient(f.extension().and_then(|e| e.to_str()))));
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == 0) && (waited < BIG_WAIT || p.parent().is_some_and(coming))
}

pub(super) fn online_only(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & ONLINE_ONLY != 0)
}

pub(super) fn waited(p: &Path) -> Duration {
    SINCE.with(|s| s.borrow().get(p).map_or(Duration::ZERO, |t| t.elapsed()))
}

pub(super) fn still_waiting(pending: &HashSet<PathBuf>) {
    SINCE.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|p, _| pending.contains(p));
        pending.iter().for_each(|p| _ = s.entry(p.clone()).or_insert_with(Instant::now));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::{File, FileTimes},
        os::windows::fs::{FileTimesExt, OpenOptionsExt},
        time::SystemTime,
    };

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rdi-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn set(p: &Path, t: FileTimes) {
        File::options().write(true).custom_flags(0x0200_0000).open(p).unwrap().set_times(t).unwrap();
    }

    fn age(p: &Path) {
        let past = SystemTime::now() - Duration::from_secs(60);
        set(p, FileTimes::new().set_modified(past).set_created(past));
    }

    #[test]
    fn files_wait_until_written() {
        let d = dir("ready");
        let (new, old, copied) = (d.join("new.txt"), d.join("old.txt"), d.join("copied.txt"));
        for p in [&new, &old, &copied] {
            fs::write(p, "x").unwrap();
        }
        age(&old);
        set(&copied, FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(60)));
        let settled = |p: &Path| settled(p, Duration::ZERO);
        assert!(!settled(&new) && settled(&old) && !settled(&copied) && !settled(&d.join("missing")));
        let (folder, inner) = (d.join("folder"), d.join(r"folder\1\2\3\4\5\6"));
        fs::create_dir_all(&inner).unwrap();
        fs::write(inner.join("big.bin"), "x").unwrap();
        let dirs = || inner.ancestors().take_while(|p| p.starts_with(&folder));
        dirs().for_each(age);
        assert!(!settled(&folder), "a folder still being filled deep inside waits");
        age(&inner.join("big.bin"));
        dirs().for_each(age);
        assert!(settled(&folder));
        assert!(fresh(&folder, &mut 1), "a folder too big to scan whole is not taken as settled");
        assert!(!settles(&folder, 1, Duration::from_secs(60)), "at first");
        assert!(settles(&folder, 1, BIG_WAIT), "but a big folder is sorted once it has waited long enough");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_empty_file_a_program_will_fill_is_left_alone() {
        let d = dir("reserved");
        let (empty, full, part) = (d.join("big.zip"), d.join("a.txt"), d.join("x1y2.zip.part"));
        fs::write(&empty, "").unwrap();
        fs::write(&full, "x").unwrap();
        assert!(reserved(&empty, Duration::from_secs(60)) && !reserved(&full, Duration::ZERO));
        assert!(!reserved(&empty, BIG_WAIT), "a file that stays empty is sorted in the end");
        fs::write(&part, "half").unwrap();
        assert!(reserved(&empty, BIG_WAIT), "but never while a download runs beside it");
        assert!(!reserved(&d, Duration::ZERO) && !reserved(&d.join("missing"), Duration::ZERO));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_that_is_only_online_is_recognised_without_reading_it() {
        let d = dir("online");
        let (here, away) = (d.join("here.txt"), d.join("away.txt"));
        [&here, &away].iter().for_each(|p| fs::write(p, "x").unwrap());
        use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, SetFileAttributesW};
        let w = crate::win::wide_path(&away);
        unsafe { SetFileAttributesW(windows::core::PCWSTR(w.as_ptr()), FILE_ATTRIBUTE_OFFLINE) }.unwrap();
        assert!(online_only(&away) && !online_only(&here) && !online_only(&d));
        fs::remove_dir_all(d).unwrap();
    }
}
