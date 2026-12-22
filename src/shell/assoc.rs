use crate::win::{bitmap, bitmap::Pixels, until_nul, wide};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        System::Com::CoTaskMemFree,
        UI::{
            Shell::{ASSOC_FILTER_RECOMMENDED, IAssocHandler, SHAssocEnumHandlers, SHDefExtractIconW, SHLoadIndirectString},
            WindowsAndMessaging::HICON,
        },
    },
    core::{PCWSTR, PWSTR},
};

pub const MAX: usize = 12;

pub struct App {
    pub id: String,
    pub name: String,
    pub icon: Option<Pixels>,
}

fn text(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let out = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    out
}

fn packaged(location: &str) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    unsafe { SHLoadIndirectString(PCWSTR(wide(location).as_ptr()), &mut buf, None) }.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(until_nul(&buf))))
}

fn face(h: &IAssocHandler, px: i32) -> Option<Pixels> {
    let (mut path, mut index) = (PWSTR::null(), 0);
    unsafe { h.GetIconLocation(&mut path, &mut index) }.ok()?;
    let file = text(path);
    if file.starts_with('@') {
        return super::thumb::thumbnail(&packaged(&file)?, px).map(|t| Pixels { w: t.w, h: t.h, px: t.px });
    }
    let mut icon = HICON::default();
    unsafe { SHDefExtractIconW(PCWSTR(wide(&file).as_ptr()), index, 0, Some(&mut icon), None, px as u32) }.ok().ok()?;
    (!icon.is_invalid()).then(|| bitmap::icon(icon)).flatten()
}

fn handlers(p: &Path) -> Vec<(String, String, IAssocHandler)> {
    let Some(ext) = p.extension().map(|e| format!(".{}", e.to_string_lossy())) else { return vec![] };
    let Ok(list) = (unsafe { SHAssocEnumHandlers(PCWSTR(wide(&ext).as_ptr()), ASSOC_FILTER_RECOMMENDED) }) else { return vec![] };
    let mut out = vec![];
    while out.len() < MAX {
        let (mut one, mut got) = ([None], 0u32);
        if unsafe { list.Next(&mut one, Some(&mut got)) }.is_err() || got == 0 {
            break;
        }
        let Some(handler) = one[0].take() else { break };
        let Ok(name) = (unsafe { handler.GetUIName() }).map(text) else { continue };
        let id = unsafe { handler.GetName() }.map(text).unwrap_or_default();
        if !name.is_empty() {
            out.push((format!("{id}|{name}"), name, handler));
        }
    }
    out
}

pub fn apps(p: &Path, px: i32) -> Vec<App> {
    #[cfg(debug_assertions)]
    crate::perf::slow("RDI_SLOW_APPS");
    handlers(p).into_iter().map(|(id, name, h)| App { icon: face(&h, px), id, name }).collect()
}

pub fn open(p: &Path, id: &str) -> bool {
    let found = handlers(p).into_iter().find(|h| h.0 == id).zip(super::data::object(&[p.to_path_buf()]));
    found.is_some_and(|((_, _, h), o)| unsafe { h.Invoke(&o) }.is_ok())
}
