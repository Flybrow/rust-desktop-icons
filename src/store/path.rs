use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};
use windows::{
    Win32::Storage::FileSystem::{COPY_FILE_FAIL_IF_EXISTS, CopyFileExW, MOVE_FILE_FLAGS, MoveFileExW},
    core::PCWSTR,
};

const TRIES: usize = 100;

pub fn unique(dir: &Path, name: &OsStr) -> PathBuf {
    unique_by(dir, name, |p| p.exists())
}

pub fn candidates<'a>(dir: &'a Path, name: &'a OsStr) -> impl Iterator<Item = PathBuf> + 'a {
    let p = Path::new(name);
    let stem = p.file_stem().unwrap_or(name).to_string_lossy().into_owned();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    std::iter::once(dir.join(name)).chain((2..).map(move |n| dir.join(format!("{stem} ({n}){ext}"))))
}

pub fn unique_by(dir: &Path, name: &OsStr, taken: impl Fn(&Path) -> bool) -> PathBuf {
    candidates(dir, name).find(|p| !taken(p)).unwrap_or_else(|| dir.join(name))
}

pub fn put_new(dir: &Path, name: &OsStr, mut put: impl FnMut(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let mut lost: Vec<PathBuf> = vec![];
    loop {
        let dst = unique_by(dir, name, |p| p.symlink_metadata().is_ok() || lost.iter().any(|l| l == p));
        match put(&dst) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && lost.len() < TRIES => lost.push(dst),
            r => return r.map(|_| dst),
        }
    }
}

fn long(p: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    Ok(verbatim(p)?.as_os_str().encode_wide().chain([0]).collect())
}

pub(super) fn verbatim(p: &Path) -> io::Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let full = match (p.parent().filter(|d| !d.as_os_str().is_empty()), p.file_name()) {
        (Some(dir), Some(name)) => std::path::absolute(dir)?.join(name),
        _ => std::path::absolute(p)?,
    };
    let abs: Vec<u16> = full.as_os_str().encode_wide().collect();
    let w = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let out = if abs.starts_with(&w(r"\\?\")) {
        abs
    } else if let Some(unc) = abs.strip_prefix(&w(r"\\")[..]) {
        [w(r"\\?\UNC\"), unc.to_vec()].concat()
    } else {
        [w(r"\\?\"), abs].concat()
    };
    Ok(std::ffi::OsString::from_wide(&out).into())
}

fn os(e: windows::core::Error) -> io::Error {
    let code = e.code().0 as u32;
    if code >> 16 == 0x8007 { io::Error::from_raw_os_error((code & 0xFFFF) as i32) } else { io::Error::other(e) }
}

pub fn rename_new(src: &Path, dst: &Path) -> io::Result<()> {
    let (s, d) = (long(src)?, long(dst)?);
    unsafe { MoveFileExW(PCWSTR(s.as_ptr()), PCWSTR(d.as_ptr()), MOVE_FILE_FLAGS(0)) }.map_err(os)
}

pub fn copy_new(src: &Path, dst: &Path) -> io::Result<()> {
    let (s, d) = (long(src)?, long(dst)?);
    unsafe { CopyFileExW(PCWSTR(s.as_ptr()), PCWSTR(d.as_ptr()), None, None, None, COPY_FILE_FAIL_IF_EXISTS) }.map_err(os)
}

fn canon(p: &Path) -> PathBuf {
    let mut cur = p.to_path_buf();
    let mut rest = vec![];
    loop {
        if let Ok(c) = fs::canonicalize(&cur) {
            return rest.iter().rev().fold(c, |acc, n| acc.join(n));
        }
        match (cur.file_name().map(|n| n.to_os_string()), cur.parent().map(Path::to_path_buf)) {
            (Some(name), Some(up)) => {
                rest.push(name);
                cur = up;
            }
            _ => return p.to_path_buf(),
        }
    }
}

pub(super) fn inside(dir: &Path, src: &Path) -> bool {
    canon(dir).starts_with(canon(src))
}
