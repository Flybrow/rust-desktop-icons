use super::games;
use crate::shell;
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const AWAIT: Duration = Duration::from_secs(600);

type Awaited = (Instant, Option<(u64, SystemTime)>);

thread_local! {
    static AWAITED: RefCell<HashMap<PathBuf, Awaited>> = Default::default();
}

fn signature(p: &Path) -> Option<(u64, SystemTime)> {
    let m = fs::metadata(p).ok()?;
    if m.is_dir() { Some((u64::MAX, UNIX_EPOCH)) } else { Some((m.len(), m.modified().ok()?)) }
}

pub fn expect_on_desktop(paths: &[PathBuf]) {
    if let Some(desk) = shell::desktop() {
        paths.iter().filter_map(|p| Some((p, p.file_name()?))).for_each(|(p, n)| expect(desk.join(n), p));
    }
}

pub fn unexpect_on_desktop(paths: &[PathBuf]) {
    if let Some(desk) = shell::desktop() {
        unexpect_in(&desk, paths);
    }
}

fn unexpect_in(desk: &Path, paths: &[PathBuf]) {
    AWAITED.with(|w| paths.iter().filter_map(|p| p.file_name()).for_each(|n| _ = w.borrow_mut().remove(&desk.join(n))));
}

pub(super) fn expect(dest: PathBuf, src: &Path) {
    games::forget(&dest);
    let sig = signature(src);
    AWAITED.with(|w| w.borrow_mut().insert(dest, (Instant::now(), sig)));
}

pub(super) fn awaited(p: &Path) -> bool {
    AWAITED.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|_, (at, _)| at.elapsed() < AWAIT);
        let found = w.get(p).is_some_and(|(_, sig)| sig.is_some() && *sig == signature(p));
        if found {
            w.remove(p);
        }
        found
    })
}

#[cfg(test)]
mod tests {
    use super::{super::seen_after, *};
    use std::collections::HashSet;

    #[test]
    fn a_file_the_app_put_aside_for_the_desktop_stays_there_even_after_a_pass() {
        let d = std::env::temp_dir().join(format!("rdi-await-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("fence")).unwrap();
        let (src, dest) = (d.join("fence").join("cut.txt"), d.join("cut.txt"));
        fs::write(&src, "mine").unwrap();
        expect(dest.clone(), &src);
        let passed = seen_after((HashSet::new(), vec![]), &HashSet::new(), &HashSet::from([dest.clone()]), &HashSet::new());
        assert!(!passed.contains(&dest), "a pass before the paste forgets it in seen");
        fs::copy(&src, &dest).unwrap();
        assert!(awaited(&dest), "but it is still expected, so the paste does not count as a new file");
        assert!(!awaited(&dest), "once seen it is no longer awaited");
        expect(dest.clone(), &src);
        fs::write(&dest, "a new download with the same name").unwrap();
        assert!(!awaited(&dest), "another file with that name is sorted as usual");
        fs::remove_file(&dest).unwrap();
        expect(dest.clone(), &src);
        fs::write(&dest, "half").unwrap();
        assert!(!awaited(&dest), "a paste still being copied does not match yet");
        fs::remove_file(&dest).unwrap();
        fs::copy(&src, &dest).unwrap();
        assert!(awaited(&dest), "it is still expected once the copy is complete");
        let (folder, copy) = (d.join("fence").join("Photos"), d.join("Photos"));
        fs::create_dir_all(&folder).unwrap();
        expect(copy.clone(), &folder);
        std::thread::sleep(Duration::from_millis(1100));
        fs::create_dir_all(&copy).unwrap();
        assert!(awaited(&copy), "a folder copied out of a fence gets a new date but is still the one expected");
        expect(copy.clone(), &folder);
        unexpect_in(&d, std::slice::from_ref(&folder));
        assert!(!awaited(&copy), "a folder dragged to another fence is not awaited on the desktop afterwards");
        fs::remove_dir_all(&d).unwrap();
    }
}
