use super::pick;
use crate::{
    domain::system::Sys,
    win::{active, explorer_runs, until_nul, wide, wide_path},
};
use std::path::Path;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::*,
            WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL},
        },
    },
    core::{PCWSTR, PWSTR},
};

fn run(file: &Path, dir: Option<&Path>, args: Option<&str>) -> bool {
    let (file, dir, args) = (wide_path(file), dir.map(wide_path), args.map(wide));
    let text = |w: &Option<Vec<u16>>| w.as_ref().map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_LOG_USAGE,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: text(&args),
        lpDirectory: text(&dir),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    unsafe { ShellExecuteExW(&mut info) }.is_ok()
}

fn unclaimed(p: &Path) -> bool {
    let ext = wide(&p.extension().map_or(".".into(), |e| format!(".{}", e.to_string_lossy())));
    let (mut buf, mut n) = ([0u16; 1024], 1024);
    let out = Some(PWSTR(buf.as_mut_ptr()));
    let found = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_COMMAND, PCWSTR(ext.as_ptr()), None, out, &mut n) }.is_ok();
    found && String::from_utf16_lossy(until_nul(&buf)).to_lowercase().contains("openwith.exe")
}

pub fn open(p: &Path) {
    let sys = Sys::of(p);
    let file = sys.is_none() && p.is_file();
    #[cfg(debug_assertions)]
    crate::perf::slow("RDI_SLOW_OPEN");
    if file && !explorer_runs() && unclaimed(p) {
        open_with(active(), p);
    } else {
        run(sys.map_or(p, |s| Path::new(s.folder())), p.parent().filter(|_| file), None);
    }
    crate::perf::mark("opened", 0, 0.);
}

pub fn open_with(h: HWND, p: &Path) -> bool {
    if !explorer_runs() {
        return pick::program(h).is_some_and(|app| run(&app, p.parent(), Some(&format!("\"{}\"", p.display()))));
    }
    let w = wide_path(p);
    let info = OPENASINFO { pcszFile: PCWSTR(w.as_ptr()), oaifInFlags: OAIF_EXEC | OAIF_ALLOW_REGISTRATION, ..Default::default() };
    crate::undo::paused(|| unsafe { SHOpenWithDialog(Some(h), &info) }).is_ok()
}

#[cfg(test)]
#[test]
fn a_type_no_program_opens_is_told_apart() {
    assert!(unclaimed(Path::new(r"C:\a.rdi-nobody")) && unclaimed(Path::new(r"C:\no extension")));
    assert!(!unclaimed(Path::new(r"C:\a.txt")) && !unclaimed(Path::new(r"C:\a.exe")) && !unclaimed(Path::new(r"C:\a.lnk")));
}
