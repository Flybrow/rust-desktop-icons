use crate::{domain::pins::key, win::wide_path};
use std::{collections::HashMap, path::Path};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Storage::FileSystem::*,
    },
    core::PCWSTR,
};

fn open(p: &Path, access: u32) -> Option<HANDLE> {
    let w = wide_path(p);
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    unsafe { CreateFileW(PCWSTR(w.as_ptr()), access, share, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) }.ok()
}

pub fn file_id(p: &Path) -> u64 {
    let Some(h) = open(p, 0) else { return 0 };
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    let ok = unsafe { GetFileInformationByHandle(h, &mut i) }.is_ok();
    let _ = unsafe { CloseHandle(h) };
    if ok { (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64 } else { 0 }
}

pub fn file_ids(dir: &Path) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    let Some(h) = open(dir, FILE_LIST_DIRECTORY.0) else { return out };
    let mut buf = vec![0u64; 8192];
    let mut class = FileIdBothDirectoryRestartInfo;
    while unsafe { GetFileInformationByHandleEx(h, class, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32) }.is_ok() {
        class = FileIdBothDirectoryInfo;
        let mut at = buf.as_ptr() as *const u8;
        loop {
            let (next, id, name) = unsafe {
                let e = at as *const FILE_ID_BOTH_DIR_INFO;
                let name = std::slice::from_raw_parts((&raw const (*e).FileName) as *const u16, (*e).FileNameLength as usize / 2);
                ((*e).NextEntryOffset as usize, (*e).FileId as u64, String::from_utf16_lossy(name))
            };
            out.insert(key(&dir.join(name)), id);
            if next == 0 {
                break;
            }
            at = unsafe { at.add(next) };
        }
    }
    let _ = unsafe { CloseHandle(h) };
    out
}

#[cfg(test)]
#[test]
fn a_folder_gives_the_id_of_each_file_without_opening_them() {
    let d = std::env::temp_dir().join(format!("rdi-ids-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let files: Vec<_> = (0..700).map(|i| d.join(format!("a long enough name for several reads \u{e9} {i}.txt"))).collect();
    files.iter().for_each(|f| std::fs::write(f, "x").unwrap());
    let ids = file_ids(&d);
    assert_eq!(files.iter().filter(|f| file_id(f) != 0 && ids.get(&key(f)) == Some(&file_id(f))).count(), 700);
    std::fs::write(d.join("new"), "y").unwrap();
    std::fs::rename(d.join("new"), &files[0]).unwrap();
    assert_ne!(ids[&key(&files[0])], file_ids(&d)[&key(&files[0])], "a program that saves by replacing the file changes it");
    std::fs::remove_dir_all(&d).unwrap();
    assert!(file_ids(&d).is_empty());
}
