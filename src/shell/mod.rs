pub mod assoc;
mod autostart;
pub mod clip;
mod data;
pub mod desktop;
pub mod details;
mod dnd;
pub mod hide;
mod icons;
mod ids;
mod link;
pub mod menu;
mod ops;
pub mod pick;
mod reg;
pub mod system;
mod task;
pub mod thumb;
pub mod vdesk;
mod verbs;
pub mod vwatch;
pub mod wallpaper;
mod watch;

use crate::win::wide_path;
pub use autostart::{RUN, set_autostart, sync_autostart};
pub use data::files;
pub use dnd::{DragImage, Landing, drag_out, drop_target};
pub use icons::{draw_icon, forget_moving};
pub use ids::{file_id, file_ids};
#[cfg(test)]
pub use link::link_into;
pub use link::{bring_all, bring_into, document, folder_target, holds_files, launches, link_info, located, to_the_bin};
pub use ops::{delete, recycle, transfer, transfer_to};
pub use reg::{NEW_ARG, PORTAL_ARG, RELAUNCH_ARG, UNINSTALL_ARG, cloud_roots, games, light_theme, machine, set_desktop_verbs};
use std::path::{Path, PathBuf};
pub use verbs::{face, locate, open_with, pick_icon, properties};
pub use watch::{Watch, notify_moved, touched_only};
use windows::{
    Win32::{
        Globalization::GetUserDefaultLocaleName,
        Storage::FileSystem::*,
        System::Com::CoTaskMemFree,
        UI::{
            Shell::*,
            WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL},
        },
    },
    core::*,
};

pub fn single_click() -> bool {
    let mut s = SHELLFLAGSTATE::default();
    unsafe { SHGetSettings(&mut s, SSF_DOUBLECLICKINWEBVIEW.0) };
    let bits = s._bitfield;
    bits & 0x20 == 0
}

pub fn locale() -> &'static str {
    static LOCALE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LOCALE.get_or_init(|| {
        let mut b = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(&mut b) } as usize;
        String::from_utf16_lossy(&b[..n.saturating_sub(1)])
    })
}

fn known(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from).filter(|p| p.is_dir())
    }
}

pub fn desktop() -> Option<PathBuf> {
    known(&FOLDERID_Desktop)
}

pub fn remote(path: &str) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_REMOTE: u32 = 4;
    let root = format!("{}\\", path.get(..2).unwrap_or_default());
    crate::domain::names::network(path)
        || (path.get(1..2) == Some(":") && unsafe { GetDriveTypeW(PCWSTR(crate::win::wide(&root).as_ptr())) } == DRIVE_REMOTE)
}

pub fn desktops() -> Vec<PathBuf> {
    [known(&FOLDERID_Desktop), known(&FOLDERID_PublicDesktop)].into_iter().flatten().collect()
}

pub fn desktop_of(dir: &Path) -> Option<PathBuf> {
    desktops().into_iter().find(|d| same_path(d, dir))
}

pub fn listed(dirs: &[PathBuf]) -> std::result::Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let (mut all, mut failed) = (vec![], vec![]);
    for (i, d) in dirs.iter().enumerate() {
        let fail = |e: std::io::Error| format!("cannot list {} ({e})", d.display());
        match crate::store::list(d).map_err(fail) {
            Ok(found) => all.extend(found),
            Err(e) if i == 0 => return Err(e),
            Err(e) => {
                crate::report::log(&e);
                failed.push(d.clone());
            }
        }
    }
    Ok((all, failed))
}

pub fn on_desktop(p: &Path) -> Option<usize> {
    desktops().iter().position(|d| p.parent().is_some_and(|q| same_path(q, d)))
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    let text = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    text(a) == text(b)
        || alike(a, b) && matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if text(&x) == text(&y))
}

fn alike(a: &Path, b: &Path) -> bool {
    let leaf = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
    let short = |p: &Path| leaf(p).is_some_and(|n| n.contains('~'));
    leaf(a) == leaf(b) || short(a) || short(b)
}

#[cfg(test)]
#[test]
fn paths_with_other_names_are_told_apart_without_touching_the_disk() {
    let p = |s: &str| std::path::PathBuf::from(s);
    assert!(!alike(&p(r"\\server\share\a.txt"), &p(r"C:\Users\Me\Desktop")), "different names: no canonicalize, no network round trip");
    assert!(alike(&p(r"C:\Users\Me\Desktop"), &p(r"D:\Redirected\DESKTOP")));
    assert!(alike(&p(r"C:\PROGRA~1\App"), &p(r"C:\Program Files\App")) && alike(&p(r"C:\Users\LONGNA~1"), &p(r"C:\Users\Long name")));
    assert!(same_path(&p(r"C:\Windows\"), &p(r"c:\windows")));
}

pub fn info(p: &Path) -> (i32, Vec<u16>) {
    let mut i = SHFILEINFOW::default();
    let w = wide_path(p);
    let flags = SHGFI_SYSICONINDEX | SHGFI_DISPLAYNAME;
    unsafe { SHGetFileInfoW(PCWSTR(w.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut i), size_of::<SHFILEINFOW>() as u32, flags) };
    let name = crate::win::until_nul(&i.szDisplayName);
    (i.iIcon, if name.is_empty() { crate::store::name(p).encode_utf16().collect() } else { name.to_vec() })
}

pub fn open(p: &Path) {
    let sys = crate::domain::system::Sys::of(p);
    let w = sys.map_or_else(|| wide_path(p), |s| wide_path(Path::new(s.folder())));
    let dir = p.parent().filter(|_| sys.is_none() && p.is_file()).map(wide_path);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_LOG_USAGE,
        lpFile: PCWSTR(w.as_ptr()),
        lpDirectory: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    #[cfg(debug_assertions)]
    crate::perf::slow("RDI_SLOW_OPEN");
    let _ = unsafe { ShellExecuteExW(&mut info) };
    crate::perf::mark("opened", 0, 0.);
}
