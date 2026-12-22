use super::cover::window;
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        System::{
            Com::IDataObject,
            Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE},
        },
        UI::{
            Shell::{BHID_DataObject, Common::ITEMIDLIST, ILCreateFromPathW, SHCreateShellItemArrayFromIDLists, SHDoDragDrop},
            WindowsAndMessaging::WS_EX_TOPMOST,
        },
    },
    core::{HSTRING, PCWSTR},
};

fn object(paths: &[PathBuf]) -> Option<IDataObject> {
    let ids: Vec<*const ITEMIDLIST> =
        paths.iter().map(|p| unsafe { ILCreateFromPathW(PCWSTR(HSTRING::from(p.as_path()).as_ptr())) } as *const _).collect();
    unsafe { SHCreateShellItemArrayFromIDLists(&ids).ok()?.BindToHandler(None, &BHID_DataObject).ok() }
}

pub fn drag_files(h: HWND, paths: &[PathBuf]) {
    if let Some(data) = object(paths) {
        let _ = unsafe { SHDoDragDrop(Some(h), &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK) };
    }
}

pub fn explorer(r: RECT, paths: &[&Path]) -> HWND {
    window(r, WS_EX_TOPMOST, paths.iter().map(|p| p.to_path_buf()).collect())
}
