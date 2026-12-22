use super::{
    copy::{relocate, rmdir},
    path::{inside, put_new, rename_new},
};
use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

const PASSES: usize = 5;

pub fn locked(p: &Path) -> io::Result<(fs::File, Vec<u8>)> {
    use std::{io::Read, os::windows::fs::OpenOptionsExt};
    let mut f = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(p)?;
    let mut bytes = vec![];
    f.read_to_end(&mut bytes)?;
    Ok((f, bytes))
}

pub fn synced(tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = fs::File::create(tmp)?;
    io::Write::write_all(&mut f, bytes)?;
    f.sync_all()
}

pub fn busy(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(32 | 33))
}

pub fn held(e: &io::Error, p: &Path) -> bool {
    busy(e) || e.kind() == io::ErrorKind::PermissionDenied && p.is_dir()
}

pub(super) fn free(p: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x1_0000;
    match fs::OpenOptions::new().access_mode(DELETE).open(p) {
        Err(e) if busy(&e) => Err(e),
        _ => Ok(()),
    }
}

pub fn move_into(src: &Path, dir: &Path) -> io::Result<PathBuf> {
    move_named(src, dir, src.file_name().ok_or(io::ErrorKind::InvalidInput)?)
}

pub fn move_named(src: &Path, dir: &Path, name: &OsStr) -> io::Result<PathBuf> {
    if src.is_dir() && inside(dir, src) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(dir)?;
    let dst = put_new(dir, name, |dst| {
        rename_new(src, dst)
            .or_else(|e| if e.kind() == io::ErrorKind::CrossesDevices { free(src).and_then(|_| relocate(src, dst)) } else { Err(e) })
    })?;
    crate::shell::notify_moved(src, &dst);
    crate::undo::moved(src, &dst);
    crate::app::refaced(src, &dst);
    Ok(dst)
}

pub fn evacuate(dir: &Path, to: &Path) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
    evacuate_with(dir, to, |_| {})
}

pub fn evacuate_with(dir: &Path, to: &Path, mut each: impl FnMut(&Path)) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
    let (mut moved, mut errors) = (vec![], vec![]);
    for _ in 0..PASSES {
        let (now, failed) = empty_out(dir, to, &mut each);
        let more = !now.is_empty();
        moved.extend(now);
        errors = failed;
        if !errors.is_empty() || rmdir(dir).is_ok() || !more || !filled(dir) {
            break;
        }
    }
    if errors.is_empty() && filled(dir) {
        errors.push(dir.display().to_string());
    }
    (moved, errors)
}

fn filled(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut r| r.next().is_some())
}

fn empty_out(dir: &Path, to: &Path, mut each: impl FnMut(&Path)) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
    let (mut moved, mut errors) = (vec![], vec![]);
    let entries = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (moved, errors),
        Err(e) => return (moved, vec![format!("{} ({e})", dir.display())]),
    };
    for e in entries {
        match e.map(|e| e.path()) {
            Ok(p) => match move_into(&p, to) {
                Ok(n) => {
                    each(&n);
                    moved.push((p, n))
                }
                Err(err) => errors.push(format!("{} ({err})", super::name(&p))),
            },
            Err(err) => errors.push(format!("{} ({err})", dir.display())),
        }
    }
    (moved, errors)
}
