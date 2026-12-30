use super::{WM_CHANGED, view};
use crate::shell;
use std::{path::Path, thread};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{Shell::SHCNE_UPDATEDIR, WindowsAndMessaging::PostMessageW},
};

pub(super) type Id = Option<u64>;

pub(super) fn of(dir: &Path) -> Id {
    dir.is_dir().then(|| {
        let id = shell::file_id(dir);
        if shell::file_id(dir) == id { id } else { 0 }
    })
}

pub(super) fn replaced(known: Id, now: Id) -> bool {
    match (known, now) {
        (Some(a), Some(b)) => a != b && a != 0 && b != 0,
        (a, b) => a.is_some() != b.is_some(),
    }
}

pub(super) fn probe(h: HWND) {
    let roots = view(h, |v| v.roots.clone()).unwrap_or_default();
    if roots.is_empty() {
        return;
    }
    let hwnd = h.0 as isize;
    thread::spawn(move || {
        for (_, i, _, _) in roots.iter().filter(|(_, _, dir, known)| replaced(*known, of(dir))) {
            let changed = LPARAM(SHCNE_UPDATEDIR.0 as isize);
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_CHANGED + *i as u32, WPARAM(0), changed) };
        }
    });
}

pub fn probe_all() {
    for h in super::hwnds() {
        probe(h);
        super::backdrop::due(h);
    }
}

#[cfg(test)]
#[test]
fn a_folder_made_again_is_another_folder() {
    let d = std::env::temp_dir().join(format!("rdi-root-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let first = of(&d);
    assert!(first.is_some() && !replaced(first, of(&d)));
    std::fs::remove_dir(&d).unwrap();
    assert!(of(&d).is_none() && replaced(first, None) && replaced(None, first) && !replaced(None, None));
    std::fs::create_dir_all(&d).unwrap();
    assert!(replaced(first, of(&d)));
    assert!(!replaced(Some(0), first) && !replaced(first, Some(0)), "a drive without lasting ids never binds its portals in a loop");
    std::fs::remove_dir(&d).unwrap();
}
