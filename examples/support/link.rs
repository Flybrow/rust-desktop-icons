use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile},
        UI::Shell::{IShellLinkW, SHParseDisplayName, ShellLink},
    },
    core::{Interface, PCWSTR, w},
};

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

fn save(dst: &Path, aim: impl FnOnce(&IShellLinkW)) {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        aim(&link);
        link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide(dst).as_ptr()), true).unwrap();
    }
}

pub fn shortcut(target: &Path, dst: &Path) {
    save(dst, |link| unsafe { link.SetPath(PCWSTR(wide(target).as_ptr())).unwrap() });
}

#[allow(dead_code)]
pub fn to_the_bin(dst: &Path) {
    save(dst, |link| unsafe {
        let mut id = std::ptr::null_mut();
        SHParseDisplayName(w!("::{645FF040-5081-101B-9F08-00AA002F954E}"), None, &mut id, 0, None).unwrap();
        link.SetIDList(id).unwrap();
    });
}
