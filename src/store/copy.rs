use super::{
    files::busy,
    path::{copy_new, inside, put_new, rename_new, unique_by, verbatim},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::SystemTime,
};
use windows::{
    Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, SetFileAttributesW},
    core::PCWSTR,
};

pub const PART: &str = ".rdi.part";

pub const STAGED: &str = "new.rdi.part";

const FLUSHERS: usize = 16;

const HELD: std::time::Duration = std::time::Duration::from_millis(30);

fn delete(p: &Path) -> io::Result<()> {
    fs::remove_file(p).or_else(|e| {
        let mut perm = fs::symlink_metadata(p)?.permissions();
        if !perm.readonly() {
            return Err(e);
        }
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(p, perm)?;
        fs::remove_file(p)
    })
}

#[derive(Default)]
struct Copied {
    made: Vec<PathBuf>,
    files: Vec<(PathBuf, PathBuf, u64, Option<SystemTime>)>,
    dirs: Vec<PathBuf>,
    kept: Vec<PathBuf>,
    attrs: Vec<(PathBuf, u32)>,
}

fn copy_all(src: &Path, dst: &Path, c: &mut Copied) -> io::Result<()> {
    let m = fs::symlink_metadata(src)?;
    if m.file_type().is_symlink() {
        c.kept.push(src.to_path_buf());
        return Ok(());
    }
    if !m.is_dir() {
        copy_new(src, dst)?;
        c.made.push(dst.to_path_buf());
        c.files.push((src.to_path_buf(), dst.to_path_buf(), m.len(), m.modified().ok()));
        return Ok(());
    }
    fs::create_dir(dst)?;
    c.made.push(dst.to_path_buf());
    c.dirs.push(src.to_path_buf());
    for e in fs::read_dir(src)? {
        let e = e?;
        copy_all(&e.path(), &dst.join(e.file_name()), c)?;
    }
    let attrs = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x7;
    if attrs != 0 {
        c.attrs.push((dst.to_path_buf(), attrs));
    }
    Ok(())
}

pub(super) fn copying(e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::AlreadyExists { io::Error::other(e) } else { e }
}

pub(super) fn rmdir(p: &Path) -> io::Result<()> {
    fs::remove_dir(p).or_else(|e| {
        let mut perm = fs::symlink_metadata(p)?.permissions();
        if !perm.readonly() || fs::read_dir(p)?.next().is_some() {
            return Err(e);
        }
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(p, perm)?;
        fs::remove_dir(p)
    })
}

fn unmake(made: &[PathBuf]) {
    for p in made.iter().rev() {
        let _ = if p.is_dir() { rmdir(p) } else { delete(p) };
    }
}

fn staged(dst: &Path) -> io::Result<PathBuf> {
    let dir = dst.parent().ok_or(io::ErrorKind::InvalidInput)?;
    Ok(unique_by(dir, STAGED.as_ref(), |p| p.symlink_metadata().is_ok()))
}

fn stage(src: &Path, dst: &Path, c: &mut Copied) -> io::Result<PathBuf> {
    let tmp = staged(dst)?;
    let done = copy_all(src, &tmp, c).map_err(copying).and_then(|_| rename_new(&tmp, dst));
    done.map(|_| tmp).inspect_err(|_| unmake(&c.made))
}

pub fn passing(p: &Path) -> bool {
    inside(p, &std::env::temp_dir())
}

pub fn copy_into(src: &Path, dir: &Path) -> io::Result<PathBuf> {
    if src.is_dir() && inside(dir, src) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(dir)?;
    let name = src.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let mut c = Copied::default();
    let dst = put_new(dir, name, |dst| {
        c = Copied::default();
        stage(&verbatim(src)?, &verbatim(dst)?, &mut c).map(|_| ())
    })?;
    if !c.kept.is_empty() {
        let _ = fs::remove_dir_all(&dst);
        return Err(kept(&c));
    }
    if dst.is_dir() {
        crate::undo::seal()
    } else {
        crate::undo::copied(&dst)
    }
    Ok(dst)
}

fn kept(c: &Copied) -> io::Error {
    let names: Vec<String> = c.kept.iter().map(|p| super::name(p)).collect();
    io::Error::other(format!("kept in place, changed or linked: {}", names.join(", ")))
}

pub(super) fn flush(p: &Path) -> io::Result<()> {
    let sync = || fs::OpenOptions::new().write(true).open(p)?.sync_all();
    let open = || {
        let mut done = sync();
        for _ in 0..5 {
            if !done.as_ref().is_err_and(busy) {
                break;
            }
            std::thread::sleep(HELD);
            done = sync();
        }
        done.or_else(|e| if busy(&e) { Ok(()) } else { Err(e) })
    };
    let perm = fs::symlink_metadata(p)?.permissions();
    if !perm.readonly() {
        return open();
    }
    let mut free = perm.clone();
    #[allow(clippy::permissions_set_readonly_false)]
    free.set_readonly(false);
    fs::set_permissions(p, free)?;
    open().and(fs::set_permissions(p, perm))
}

fn settled(files: &[PathBuf], flush: &(impl Fn(&Path) -> io::Result<()> + Sync)) -> Vec<bool> {
    let next = AtomicUsize::new(0);
    let done: Vec<AtomicBool> = files.iter().map(|_| AtomicBool::new(false)).collect();
    let work = || {
        while let Some(i) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < files.len()) {
            done[i].store(flush(&files[i]).is_ok(), Ordering::Relaxed);
        }
    };
    std::thread::scope(|s| {
        for _ in 1..files.len().min(FLUSHERS) {
            let _ = std::thread::Builder::new().spawn_scoped(s, work);
        }
        work();
    });
    done.into_iter().map(AtomicBool::into_inner).collect()
}

pub(super) fn relocate(src: &Path, dst: &Path) -> io::Result<()> {
    relocate_with(src, dst, || {}, flush)
}

pub(super) fn relocate_with(
    src: &Path,
    dst: &Path,
    copied: impl FnOnce(),
    flush: impl Fn(&Path) -> io::Result<()> + Sync,
) -> io::Result<()> {
    let (src, dst) = (&verbatim(src)?, &verbatim(dst)?);
    if fs::symlink_metadata(src)?.file_type().is_symlink() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut c = Copied::default();
    let tmp = stage(src, dst, &mut c)?;
    let real =
        |p: &PathBuf| p.strip_prefix(&tmp).map_or(p.clone(), |r| if r.as_os_str().is_empty() { dst.to_path_buf() } else { dst.join(r) });
    c.made = c.made.iter().map(real).collect();
    copied();
    let files: Vec<_> = std::mem::take(&mut c.files).into_iter().map(|(f, t, l, m)| (f, real(&t), l, m)).collect();
    let safe = settled(&files.iter().map(|f| f.1.clone()).collect::<Vec<_>>(), &flush);
    for ((from, to, len, time), safe) in files.into_iter().zip(safe) {
        let same = fs::symlink_metadata(&from).is_ok_and(|m| m.len() == len && m.modified().ok() == time);
        let there = fs::symlink_metadata(&to).is_ok_and(|m| m.len() == len);
        if !same || !there || !safe || delete(&from).is_err() {
            let _ = delete(&to);
            c.kept.push(from);
        }
    }
    for d in c.dirs.iter().rev() {
        let _ = rmdir(d);
    }
    if c.kept.is_empty() && fs::read_dir(src).is_ok_and(|mut r| r.next().is_some()) {
        c.kept.push(src.to_path_buf());
    }
    if c.kept.is_empty() {
        for (d, a) in &c.attrs {
            let _ = unsafe { SetFileAttributesW(PCWSTR(crate::win::wide_path(&real(d)).as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(*a)) };
        }
        return Ok(());
    }
    for p in c.made.iter().rev().filter(|p| p.is_dir()) {
        let _ = rmdir(p);
    }
    if dst.exists() {
        crate::undo::seal();
    }
    Err(kept(&c))
}
