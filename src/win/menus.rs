use super::*;

pub fn menu() -> HMENU {
    unsafe { CreatePopupMenu().unwrap_or_default() }
}

pub struct LooseMenu(HMENU);

impl LooseMenu {
    pub fn new(m: HMENU) -> Self {
        LooseMenu(m)
    }

    pub fn get(&self) -> HMENU {
        self.0
    }

    pub fn keep(self) -> HMENU {
        let m = self.0;
        std::mem::forget(self);
        m
    }
}

impl Drop for LooseMenu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

pub fn literal(text: &str) -> String {
    text.replace('&', "&&")
}

pub fn item(m: HMENU, id: usize, text: &str, checked: bool) {
    let label = if checked { format!("{}\t\u{2713}", literal(text)) } else { literal(text) };
    unsafe { AppendMenuW(m, MF_STRING, id, PCWSTR(wide(&label).as_ptr())).ok() };
}

pub fn choice(m: HMENU, id: usize, title: &str, note: &str) {
    item(m, id, &format!("{title}\n{note}"), false);
}

pub fn grayed(m: HMENU, text: &str) {
    unsafe { AppendMenuW(m, MF_STRING | MF_GRAYED | MF_DISABLED, 0, PCWSTR(wide(&literal(text)).as_ptr())).ok() };
}

pub fn decorate(m: HMENU, id: usize, p: &super::bitmap::Pixels) -> Option<HBITMAP> {
    let b = super::bitmap::make(p)?;
    let info = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, hbmpItem: b, ..Default::default() };
    unsafe { SetMenuItemInfoW(m, id as u32, false, &info).ok() };
    Some(b)
}

pub fn glyph(m: HMENU, item: u32, by_position: bool, ch: char) {
    let info = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA, dwItemData: ch as usize, ..Default::default() };
    unsafe { SetMenuItemInfoW(m, item, by_position, &info).ok() };
}

pub fn bitmap_at(m: HMENU, pos: u32) -> Option<HBITMAP> {
    bitmap_of(m, pos, true)
}

pub fn bitmap_of(m: HMENU, item: u32, by_place: bool) -> Option<HBITMAP> {
    let mut info = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, ..Default::default() };
    unsafe { GetMenuItemInfoW(m, item, by_place, &mut info) }.ok()?;
    Some(info.hbmpItem).filter(|b| super::bitmap::real(*b))
}

pub fn submenu(m: HMENU, text: &str, child: HMENU) {
    unsafe { AppendMenuW(m, MF_POPUP, child.0 as usize, PCWSTR(wide(&literal(text)).as_ptr())).ok() };
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub id: usize,
    pub text: String,
    pub note: String,
    pub glyph: Option<char>,
    pub bitmap: Option<HBITMAP>,
    pub check: bool,
    pub sub: Option<HMENU>,
    pub sep: bool,
    pub off: bool,
}

impl Entry {
    pub fn tall(&self) -> bool {
        !self.note.is_empty()
    }
}

pub fn shown(raw: &str) -> (String, bool) {
    let (text, rest) = raw.split_once('\t').unwrap_or((raw, ""));
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '&' if chars.peek() == Some(&'&') => out.push(chars.next().unwrap_or('&')),
            '&' => {}
            c => out.push(c),
        }
    }
    (out, rest.contains('\u{2713}'))
}

pub fn entries(m: HMENU) -> Vec<Entry> {
    (0..unsafe { GetMenuItemCount(Some(m)) }.max(0) as u32)
        .map(|i| {
            let mut buf = [0u16; 512];
            let mut info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING | MIIM_DATA | MIIM_BITMAP,
                dwTypeData: PWSTR(buf.as_mut_ptr()),
                cch: buf.len() as u32 - 1,
                ..Default::default()
            };
            let _ = unsafe { GetMenuItemInfoW(m, i, true, &mut info) };
            let (text, ticked) = shown(&String::from_utf16_lossy(&buf[..(info.cch as usize).min(buf.len())]));
            let (text, note) = text.split_once('\n').unwrap_or((&text, ""));
            let sub = (!info.hSubMenu.is_invalid()).then_some(info.hSubMenu);
            let empty = sub.is_some_and(|s| unsafe { GetMenuItemCount(Some(s)) } <= 0);
            Entry {
                id: info.wID as usize,
                text: text.into(),
                note: note.into(),
                glyph: char::from_u32(info.dwItemData as u32).filter(|c| *c > ' '),
                bitmap: Some(info.hbmpItem).filter(|b| super::bitmap::real(*b)),
                check: ticked || info.fState.contains(MFS_CHECKED),
                sub: sub.filter(|_| !empty),
                sep: info.fType.contains(MFT_SEPARATOR),
                off: info.fState.contains(MFS_DISABLED) || empty,
            }
        })
        .collect()
}

pub fn separator(m: HMENU) {
    unsafe { AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null()).ok() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_label_loses_its_accelerator_and_shows_its_check() {
        assert_eq!(shown("&Rename"), ("Rename".into(), false));
        assert_eq!(shown("Tom && Jerry\t\u{2713}"), ("Tom & Jerry".into(), true));
        assert_eq!(shown(&format!("{}\t\u{2713}", literal("A&B"))), ("A&B".into(), true), "what item() writes reads back");
        assert_eq!(shown("Plain"), ("Plain".into(), false));
    }

    #[test]
    fn a_choice_carries_its_explanation() {
        let m = menu();
        choice(m, 3, "Cats & dogs", "Shown on the desktop");
        item(m, 4, "Plain", false);
        let e = entries(m);
        assert_eq!((e[0].id, e[0].text.as_str(), e[0].note.as_str()), (3, "Cats & dogs", "Shown on the desktop"));
        assert_eq!((e[1].text.as_str(), e[1].note.as_str()), ("Plain", ""));
        unsafe { DestroyMenu(m).ok() };
    }

    #[test]
    fn a_menu_nobody_attached_is_destroyed() {
        let lost = LooseMenu::new(menu());
        let raw = lost.get();
        drop(lost);
        assert!(!unsafe { IsMenu(raw) }.as_bool(), "a submenu left out of its menu is freed");
        let kept = LooseMenu::new(menu()).keep();
        assert!(unsafe { IsMenu(kept) }.as_bool());
        unsafe { DestroyMenu(kept).ok() };
    }

    #[test]
    fn an_empty_submenu_reads_as_a_disabled_entry() {
        let (m, full, empty) = (menu(), menu(), menu());
        item(full, 7, "Other fence", true);
        submenu(m, "Group with", empty);
        submenu(m, "Show on", full);
        let e = entries(m);
        assert!(e[0].off && e[0].sub.is_none(), "nothing to open, so nothing stays lit");
        assert!(!e[1].off && e[1].sub.is_some() && entries(e[1].sub.unwrap())[0].check);
        unsafe { DestroyMenu(m).ok() };
    }
}
