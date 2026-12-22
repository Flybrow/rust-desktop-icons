use std::{os::windows::ffi::OsStrExt, path::Path, path::PathBuf};
use windows::{
    Win32::{Foundation::HWND, UI::Shell::*},
    core::PCWSTR,
};

fn list(paths: &[PathBuf]) -> Vec<u16> {
    paths.iter().flat_map(|p| p.as_os_str().encode_wide().chain([0])).chain([0]).collect()
}

fn run(h: Option<HWND>, func: u32, paths: &[PathBuf], to: Option<&[PathBuf]>, flags: FILEOPERATION_FLAGS) -> bool {
    if paths.is_empty() {
        return false;
    }
    let (from, dest) = (list(paths), to.map(list));
    let mut op = SHFILEOPSTRUCTW {
        hwnd: h.unwrap_or_default(),
        wFunc: func,
        pFrom: PCWSTR(from.as_ptr()),
        pTo: dest.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
        fFlags: flags.0 as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

fn verb(cut: bool) -> u32 {
    if cut { FO_MOVE } else { FO_COPY }
}

pub fn delete(h: HWND, paths: &[PathBuf], permanent: bool) -> bool {
    run(Some(h), FO_DELETE, paths, None, if permanent { FILEOPERATION_FLAGS(0) } else { FOF_ALLOWUNDO })
}

pub fn recycle(p: &Path) -> std::io::Result<()> {
    let flags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT;
    let stopped = || std::io::Error::from_raw_os_error(windows::Win32::Foundation::ERROR_CANCELLED.0 as i32);
    run(None, FO_DELETE, &[p.to_path_buf()], None, flags).then_some(()).ok_or_else(stopped)
}

pub fn transfer(h: HWND, paths: &[PathBuf], dest: &Path, cut: bool) -> bool {
    std::fs::create_dir_all(dest).is_ok()
        && run(Some(h), verb(cut), paths, Some(&[dest.to_path_buf()]), FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION)
}

pub fn transfer_to(h: HWND, paths: &[PathBuf], dests: &[PathBuf], cut: bool) -> bool {
    paths.len() == dests.len() && run(Some(h), verb(cut), paths, Some(dests), FOF_ALLOWUNDO | FOF_MULTIDESTFILES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_file_pasted_into_a_missing_folder_keeps_its_name() {
        let d = std::env::temp_dir().join(format!("rdi-ops-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        for cut in [false, true] {
            let (src, dir) = (d.join("report.txt"), d.join(format!("gone-{cut}")));
            fs::write(&src, "r").unwrap();
            assert!(transfer(HWND::default(), std::slice::from_ref(&src), &dir, cut));
            assert_eq!(fs::read_to_string(dir.join("report.txt")).unwrap(), "r", "not a file named like the folder");
            assert_eq!(src.exists(), !cut);
        }
        fs::remove_dir_all(d).unwrap();
    }
}
