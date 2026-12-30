use super::App;
use crate::{domain::note::fonts, i18n::T, win::*};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::LPARAM,
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::{GetMenuItemCount, HMENU},
    },
    core::*,
};

thread_local! {
    static HAS: RefCell<HashMap<String, bool>> = RefCell::default();
}

unsafe extern "system" fn found(lf: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, l: LPARAM) -> i32 {
    let out = unsafe { &mut *(l.0 as *mut Vec<(String, bool)>) };
    let (name, set) = unsafe { (&(*lf).lfFaceName, (*lf).lfCharSet) };
    out.push((String::from_utf16_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())]), set == SYMBOL_CHARSET));
    1
}

fn families(name: &str) -> Vec<(String, bool)> {
    let mut lf = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (d, c) in lf.lfFaceName.iter_mut().zip(name.encode_utf16().take(31)) {
        *d = c;
    }
    let mut out: Vec<(String, bool)> = vec![];
    unsafe {
        let dc = GetDC(None);
        EnumFontFamiliesExW(dc, &lf, Some(found), LPARAM(&mut out as *mut Vec<(String, bool)> as isize), 0);
        ReleaseDC(None, dc);
    }
    out
}

pub fn installed_fonts() -> Vec<(String, bool)> {
    families("")
}

pub fn note_font() -> &'static str {
    let has = HAS.with(|c| *c.borrow_mut().entry(fonts::DEFAULT.into()).or_insert_with(|| !families(fonts::DEFAULT).is_empty()));
    if has { fonts::DEFAULT } else { fonts::FALLBACK }
}

pub fn make(name: &str, px: i32, weight: u32, flags: u32) -> HFONT {
    let face = HSTRING::from(name);
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight as i32,
            flags & 1,
            flags >> 1 & 1,
            flags >> 2 & 1,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            FF_DONTCARE.0 as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

impl Drop for App {
    fn drop(&mut self) {
        for f in self.fonts.all() {
            let _ = unsafe { DeleteObject(f.into()) };
        }
    }
}

impl App {
    pub fn font(&mut self, px: i32, weight: u32) -> HFONT {
        self.styled(px, weight, 0)
    }

    pub fn styled(&mut self, px: i32, weight: u32, flags: u32) -> HFONT {
        self.face(fonts::FALLBACK, (px, weight, flags), true)
    }

    pub fn icon_font(&mut self, px: i32) -> HFONT {
        self.face("Segoe MDL2 Assets", (px, 400, 0), true)
    }

    pub fn typeface(&mut self, name: &str, px: i32, weight: u32, flags: u32) -> HFONT {
        self.face(name, (px, weight, flags), false)
    }

    fn face(&mut self, name: &str, (px, weight, flags): (i32, u32, u32), kept: bool) -> HFONT {
        let (f, old) = self.fonts.get((fonts::id(name), px, weight, flags), kept, || make(name, px, weight, flags));
        if let Some(old) = old {
            let _ = unsafe { windows::Win32::Graphics::Gdi::DeleteObject(old.into()) };
        }
        f
    }

    pub fn entry(&mut self, m: HMENU, id: usize, k: T, checked: bool, ch: char) {
        item(m, id, self.t(k), checked);
        glyph(m, id as u32, false, ch);
    }

    pub fn choice(&mut self, m: HMENU, id: usize, (title, note): (T, T), ch: char) {
        choice(m, id, self.t(title), self.t(note));
        glyph(m, id as u32, false, ch);
    }

    pub fn sub(&mut self, m: HMENU, k: T, child: HMENU, ch: char) {
        submenu(m, self.t(k), child);
        glyph(m, unsafe { GetMenuItemCount(Some(m)) }.max(1) as u32 - 1, true, ch);
    }
}
