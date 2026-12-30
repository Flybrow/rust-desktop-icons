use crate::{domain::media::patterns, i18n::T};
use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    },
    core::{HSTRING, PCWSTR},
};

unsafe fn path(item: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

unsafe fn result(d: &IFileDialog, h: HWND) -> Option<PathBuf> {
    unsafe {
        crate::undo::paused(|| d.Show(Some(h))).ok()?;
        path(&d.GetResult().ok()?)
    }
}

unsafe fn only(d: &IFileDialog, name: &str, patterns: &str) -> Option<()> {
    let (name, spec) = (HSTRING::from(name), HSTRING::from(patterns));
    let filter = [COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }];
    unsafe { d.SetFileTypes(&filter).ok() }
}

unsafe fn json(d: &IFileDialog) -> Option<()> {
    unsafe {
        only(d, "JSON", "*.json")?;
        d.SetDefaultExtension(&HSTRING::from("json")).ok()
    }
}

unsafe fn opener(more: FILEOPENDIALOGOPTIONS) -> Option<IFileOpenDialog> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM | more).ok()?;
        Some(d)
    }
}

unsafe fn shown(h: HWND, films: bool, more: FILEOPENDIALOGOPTIONS) -> Option<IFileOpenDialog> {
    let name = crate::app::text(if films { T::MediaList } else { T::KImages });
    unsafe {
        let d = opener(FOS_FILEMUSTEXIST | more)?;
        only(&d, &name, &patterns(films))?;
        crate::undo::paused(|| d.Show(Some(h))).ok()?;
        Some(d)
    }
}

pub fn media(h: HWND) -> Vec<PathBuf> {
    if let Some(p) = scripted() {
        return p.to_string_lossy().split('|').map(PathBuf::from).collect();
    }
    let all = || unsafe {
        let found = shown(h, true, FOS_ALLOWMULTISELECT)?.GetResults().ok()?;
        Some((0..found.GetCount().ok()?).filter_map(|i| path(&found.GetItemAt(i).ok()?)).collect())
    };
    all().unwrap_or_default()
}

pub fn picture(h: HWND) -> Option<PathBuf> {
    scripted().or_else(|| unsafe { path(&shown(h, false, FILEOPENDIALOGOPTIONS(0))?.GetResult().ok()?) })
}

pub fn folder(h: HWND) -> Option<PathBuf> {
    scripted().or_else(|| unsafe { result(&opener(FOS_PICKFOLDERS)?.into(), h) })
}

pub fn program(h: HWND) -> Option<PathBuf> {
    let [title, kind] = [T::OtherApp, T::KApps].map(crate::app::text);
    scripted().or_else(|| unsafe {
        let d = opener(FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS)?;
        d.SetTitle(&HSTRING::from(title.trim_end_matches('…'))).ok()?;
        only(&d, &kind, "*.exe;*.lnk;*.cmd;*.bat")?;
        if let Ok(menu) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_CommonPrograms, KF_FLAG_DEFAULT, None) {
            let _ = d.SetFolder(&menu);
        }
        result(&d.into(), h)
    })
}

pub fn named_folder(h: HWND) -> Option<(PathBuf, Option<String>)> {
    folder(h).map(|d| (d.clone(), d.file_name().map(|n| n.to_string_lossy().into_owned())))
}

fn scripted() -> Option<PathBuf> {
    std::env::var_os("RDI_PICK").filter(|_| cfg!(debug_assertions)).map(PathBuf::from)
}

pub fn open_json(h: HWND) -> Option<PathBuf> {
    scripted().or_else(|| unsafe {
        let d = opener(FOS_FILEMUSTEXIST)?.into();
        json(&d)?;
        result(&d, h)
    })
}

pub fn save_json(h: HWND, name: &str) -> Option<PathBuf> {
    if let Some(p) = scripted() {
        return Some(p);
    }
    unsafe {
        let d: IFileDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT).ok()?;
        json(&d)?;
        d.SetFileName(&HSTRING::from(name)).ok()?;
        result(&d, h)
    }
}
