use crate::win::wide_path;
use std::path::Path;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::Shell::{Common::ITEMIDLIST, *},
    },
    core::PCWSTR,
};

const NOISE: u32 = SHCNE_FREESPACE.0 | SHCNE_EXTENDED_EVENT.0;

fn events(dir: &Path) -> i32 {
    let system = crate::domain::system::Sys::of(dir).is_some();
    (SHCNE_ALLEVENTS.0 & if system { u32::MAX } else { !NOISE }) as i32
}

pub fn touched_only(event: isize) -> bool {
    matches!(SHCNE_ID(event as u32 & SHCNE_ALLEVENTS.0), SHCNE_UPDATEITEM | SHCNE_ATTRIBUTES)
}

pub struct Watch(u32, *mut ITEMIDLIST);

impl Watch {
    pub fn new(h: HWND, dir: &Path, msg: u32) -> Option<Self> {
        let w = wide_path(dir);
        unsafe {
            let pidl = ILCreateFromPathW(PCWSTR(w.as_ptr()));
            if pidl.is_null() {
                return None;
            }
            let entry = SHChangeNotifyEntry { pidl, fRecursive: false.into() };
            let id = SHChangeNotifyRegister(h, SHCNRF_ShellLevel | SHCNRF_InterruptLevel, events(dir), msg, 1, &entry);
            if id == 0 {
                ILFree(Some(pidl));
                return None;
            }
            Some(Self(id, pidl))
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SHChangeNotifyDeregister(self.0);
            ILFree(Some(self.1));
        }
    }
}

fn notify(event: SHCNE_ID, p: &Path) {
    let w = wide_path(p);
    unsafe { SHChangeNotify(event, SHCNF_PATHW, Some(w.as_ptr() as _), None) };
}

pub fn notify_moved(src: &Path, dst: &Path) {
    let (gone, made) = if dst.is_dir() { (SHCNE_RMDIR, SHCNE_MKDIR) } else { (SHCNE_DELETE, SHCNE_CREATE) };
    notify(gone, src);
    notify(made, dst);
    for dir in [src.parent(), dst.parent()].into_iter().flatten() {
        notify(SHCNE_UPDATEDIR, dir);
    }
}

#[cfg(test)]
#[test]
fn a_file_deleted_elsewhere_never_reloads_a_fence() {
    let folder = events(Path::new(r"C:\Users\me\Desktop")) as u32;
    assert_eq!(folder & (SHCNE_FREESPACE.0 | SHCNE_EXTENDED_EVENT.0), 0, "every deletion on the drive sends these to every folder");
    let kept = [SHCNE_CREATE, SHCNE_DELETE, SHCNE_RENAMEITEM, SHCNE_UPDATEITEM, SHCNE_UPDATEDIR, SHCNE_UPDATEIMAGE, SHCNE_ASSOCCHANGED];
    assert!(kept.iter().all(|e| folder & e.0 != 0));
    assert_eq!(events(&crate::domain::system::Sys::RecycleBin.path()) as u32, SHCNE_ALLEVENTS.0, "the bin changes its icon on them");
    assert!(touched_only(SHCNE_UPDATEITEM.0 as isize) && touched_only((SHCNE_ATTRIBUTES.0 | SHCNE_INTERRUPT.0) as i32 as isize));
    assert!(!touched_only(SHCNE_CREATE.0 as isize) && !touched_only(SHCNE_UPDATEDIR.0 as isize) && !touched_only(0));
}
