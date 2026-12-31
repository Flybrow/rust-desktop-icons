use super::{App, fences::open, with};
use crate::{
    domain::{
        Fence, Tab,
        inherit::Field,
        media::Source,
        screens::Rect,
        start::{Place, Start},
    },
    fence,
    i18n::{self, T},
    layered::{glyph as g, menu::track},
    report, shell,
    win::*,
};
use std::path::PathBuf;
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::HMENU};

const PLAIN: (i32, i32) = (360, 240);
const EMPTY: i32 = 110;

fn face(s: Start) -> char {
    match s {
        Start::Icons => g::VIEW,
        Start::Folder => g::folder(),
        Start::Note => g::NOTE,
        Start::Photos => g::PICTURE,
        Start::Slides => g::SLIDES,
        Start::Live => g::VIDEO,
    }
}

pub fn kinds(a: &mut App, base: usize, but: Option<Start>) -> HMENU {
    let m = menu();
    for (i, s) in Start::ALL.into_iter().enumerate().filter(|(_, s)| but != Some(*s)) {
        if s.parted() {
            separator(m);
        }
        a.choice(m, base + i, i18n::start(s), face(s));
    }
    m
}

pub fn choose(owner: HWND) {
    let Some((m, rtl)) = with(|a| (kinds(a, 1, None), a.rtl())) else { return };
    let at = cursor_pos();
    if let Some(s) = track(owner, m, at, rtl).checked_sub(1).and_then(Start::at) {
        make(owner, s, at);
    }
}

pub fn make(owner: HWND, s: Start, place: impl Into<Place>) {
    let place = place.into();
    match s {
        Start::Icons => create((None, T::Fence), (place, PLAIN), |_| {}).into_iter().for_each(fence::name_new),
        Start::Folder => {
            if let Some((dir, title)) = shell::pick::named_folder(owner) {
                create((title, T::Fence), (place, PLAIN), |f| f.tabs[0].portal = Some(dir));
            }
        }
        Start::Note => {
            let made = create((None, T::Note), (place, PLAIN), |f| f.tabs[0] = Tab::note(f.id, &f.tabs[0].title));
            made.into_iter().for_each(fence::edit_note);
        }
        Start::Photos | Start::Slides | Start::Live => fence::new_media(owner, s, place),
    }
}

pub fn gather(around: Rect, icons: Vec<PathBuf>) {
    if let Some(id) = create((None, T::Fence), (Place::In(around), PLAIN), |_| {}) {
        fence::gather(id, icons);
        fence::name_new(id);
    }
}

pub fn new_fence() {
    make(HWND::default(), Start::Icons, cursor_pos());
}

pub fn new_media(from: Vec<Source>, title: Option<String>, at: (Place, (i32, i32)), muted: bool) -> Option<u64> {
    create((title, T::MediaList), at, |f| {
        f.tabs[0] = Tab::media(f.id, &f.tabs[0].title, from);
        f.tabs[0].media.iter_mut().for_each(|m| m.play.muted = muted);
        f.set(Field::Borderless, |l| l.borderless = true);
    })
}

fn put(f: &mut Fence, place: Place, (w, h): (i32, i32)) {
    match place {
        Place::At(p) => {
            let (s, area) = (|v| scale_at(p, v), work_area_at(p));
            (f.w, f.h) = (s(w), s(h));
            let shown = if f.auto_height() { s(EMPTY) } else { f.h };
            f.x = (p.0 - f.w / 2).clamp(area.left, (area.right - f.w).max(area.left));
            f.y = (p.1 - shown / 2).clamp(area.top, (area.bottom - f.h).max(area.top));
        }
        Place::In(r) => {
            [f.x, f.y, f.w, f.h] = r;
            if f.auto_height() {
                f.set(Field::AutoHeight, |l| l.auto_height = false);
            }
        }
    }
}

fn create((title, name): (Option<String>, T), (place, size): (Place, (i32, i32)), fill: impl FnOnce(&mut Fence)) -> Option<u64> {
    crate::visibility::end_peek();
    crate::visibility::reveal();
    let f = super::edit(|a| {
        let title = title.unwrap_or_else(|| a.t(name).to_string());
        let mut f = Fence::new(a.cfg.next_id(&crate::store::dir_ids()), &title, Default::default(), a.cfg.look.clone());
        fill(&mut f);
        put(&mut f, place, size);
        a.cfg.fences.push(f.clone());
        f
    })?;
    report::failures(T::ErrSave, &open(&f));
    if let Place::In(_) = place {
        crate::lasso::clear_soon(f.id);
        fence::window(f.id).into_iter().for_each(activate);
    }
    Some(f.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Look;

    #[test]
    fn a_fence_drawn_on_the_desktop_keeps_the_size_of_its_box() {
        let made = |look: Look, place: Place| {
            let mut f = Fence::new(1, "A", Default::default(), look);
            put(&mut f, place, PLAIN);
            f
        };
        let f = made(Look::default(), Place::In([40, 60, 500, 90]));
        assert_eq!((f.rect(), f.auto_height()), ([40, 60, 500, 90], false), "its height no longer follows what it holds");
        assert_eq!(f.custom.as_deref(), Some(&[Field::AutoHeight][..]), "this fence only");
        let f = made(Look { auto_height: false, ..Look::default() }, Place::In([40, 60, 500, 90]));
        assert_eq!((f.rect(), f.custom.as_deref()), ([40, 60, 500, 90], Some(&[][..])));
        let f = made(Look::default(), Place::At((0, 0)));
        assert!(f.auto_height() && f.w > 0 && f.h > 0);
    }

    #[test]
    fn each_kind_of_fence_has_its_own_face_and_words() {
        let faces: std::collections::HashSet<char> = Start::ALL.into_iter().map(face).collect();
        assert_eq!(faces.len(), Start::ALL.len());
        for lang in 0..i18n::LANGS.len() {
            let said = |s| [i18n::start(s).0, i18n::start(s).1].map(|t| i18n::get(lang, t));
            let all: std::collections::HashSet<&str> = Start::ALL.into_iter().flat_map(said).collect();
            assert_eq!(all.len(), 2 * Start::ALL.len(), "{}", i18n::LANGS[lang].0);
            for s in Start::ALL {
                let asks = i18n::get(lang, i18n::start(s).0).ends_with('…');
                assert_eq!(
                    asks,
                    !matches!(s, Start::Icons | Start::Note),
                    "{} {s:?}: only what asks something first ends with …",
                    i18n::LANGS[lang].0
                );
            }
        }
    }
}
