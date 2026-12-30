use super::{State, add, control, float, mouse, show, slides, tab};
use crate::{
    app::App,
    domain::{
        Fence,
        media::{Fill, Media, SPEEDS, Source, border::Border},
        start::Start,
    },
    fence::{fence_of, layout, tabs, update},
    i18n::{self, T},
    layered::glyph as g,
    win::*,
};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::HMENU};

const PLAY: usize = 303;
const MUTE: usize = 304;
const LOOP: usize = 305;
const APART: usize = 306;
const FULL: usize = 307;
const PREV: usize = 300;
const NEXT: usize = 301;
const OPEN: usize = 302;
const PUT: usize = 310;
const REMOVE: usize = 313;
const RELINK: usize = 314;
const FRAME: usize = 320;
const SPEED: usize = 330;
const SHUFFLE: usize = 340;
const FILL: usize = 341;
const WHOLE: usize = 342;
const FIT: usize = 343;
const BACK: usize = 344;

fn sources(a: &mut App) -> HMENU {
    let m = menu();
    a.entry(m, PUT, T::MediaAdd, false, g::PICTURE);
    a.entry(m, PUT + 1, T::MediaAddFolder, false, g::folder());
    a.entry(m, PUT + 2, T::MediaAddLink, false, g::PORTAL);
    m
}

fn pause(secs: u32) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs / 60),
        _ => format!("{} h", secs / 3600),
    }
}

pub(super) fn holder(m: &Media) -> Option<&Source> {
    let at = std::path::Path::new(&m.play.at);
    m.from.iter().find(|s| s.name() == m.play.at).or_else(|| m.from.iter().find(|s| s.path().is_some_and(|p| at.starts_with(p))))
}

pub(in crate::fence) fn entries(a: &mut App, m: HMENU, f: &Fence) {
    let Some(media) = f.active().media.as_ref() else { return };
    let s = a.shows.get(&f.active().id);
    let (many, shown, whole) =
        s.map_or((false, false, false), |s| (s.count > 1, s.state == State::Shown, s.pic.as_ref().is_some_and(|p| p.whole)));
    let film = s.is_some_and(|s| s.film.is_some());
    if shown {
        a.entry(m, OPEN, T::Open, false, g::OPEN);
    }
    if film {
        let paused = media.play.paused;
        a.entry(m, PLAY, if paused { T::Play } else { T::Pause }, false, if paused { g::PLAY } else { g::PAUSE });
        a.entry(m, MUTE, T::Muted, media.play.muted, g::MUTE);
        if !many {
            a.entry(m, LOOP, T::Repeat, !media.once, g::REPEAT);
        }
    }
    if many {
        a.entry(m, PREV, T::Previous, false, g::CHEVRON_LEFT);
        a.entry(m, NEXT, T::Next, false, g::CHEVRON_RIGHT);
    }
    if shown {
        a.entry(m, FULL, T::FullScreen, f.full(), g::FULL);
        match f.away.is_some() {
            true => a.entry(m, APART, T::BackToDesk, false, g::UNPIN),
            false => a.entry(m, APART, T::KeepOnTop, false, g::PIN),
        }
    }
    separator(m);
    let list = sources(a);
    if let Some(source) = holder(media) {
        separator(list);
        if source.path().is_none() {
            a.entry(list, RELINK, T::EditLink, false, g::RENAME);
        }
        let name = source.path().map_or_else(|| source.name(), crate::store::name);
        item(list, REMOVE, &format!("{} ({name})", a.t(T::MediaRemove)), false);
    }
    a.sub(m, T::MediaList, list, g::PICTURE);
    if many {
        let speeds = menu();
        for (i, secs) in SPEEDS.into_iter().enumerate() {
            let label = if secs == 0 { a.t(T::SlideStay).to_string() } else { pause(secs) };
            item(speeds, SPEED + i, &label, media.secs == secs);
        }
        separator(speeds);
        item(speeds, SHUFFLE, a.t(T::Shuffle), media.shuffle);
        a.sub(m, T::Slideshow, speeds, g::SPEED);
    }
    let frames = menu();
    for (i, b) in Border::ALL.into_iter().enumerate() {
        item(frames, FRAME + i, a.t(i18n::border(b)), media.border == b);
    }
    a.sub(m, T::Frame, frames, g::IMAGE);
    let size = menu();
    item(size, FILL, a.t(T::FillFence), shown && !whole);
    item(size, WHOLE, a.t(T::ShowWhole), shown && whole);
    separator(size);
    if shown {
        item(size, FIT, a.t(T::FitFence), false);
    }
    item(size, BACK, a.t(T::MediaBack), media.back);
    a.sub(m, T::Framing, size, g::SIZE);
}

pub(super) fn change(h: HWND, f: impl FnOnce(&mut Media)) {
    update(h, |x| _ = x.active_mut().media.as_mut().map(f));
    let whole = tab(h).is_some_and(|(_, m)| m.fill != Fill::Cover);
    if show(h, |s| s.film.is_some() && s.pic.as_mut().is_some_and(|p| std::mem::replace(&mut p.whole, whole) != whole)) == Some(true) {
        super::reel::redraw(h);
    }
    slides::arm(h);
}

fn refit(h: HWND) {
    let Some(size) = show(h, |s| s.pic.as_ref().map(|p| p.size)).flatten() else { return };
    let Some(f) = fence_of(h) else { return };
    let body = layout::geo(h, layout::open_size(h, &f)).body();
    add::place(h, (f.x, f.y), add::shaped(h, &f, size, (body.2 - body.0, body.3 - body.1)));
    super::super::anim::start(h);
}

pub(super) fn remove(h: HWND) {
    let Some((_, m)) = tab(h) else { return };
    let Some(gone) = holder(&m).cloned() else { return };
    crate::app::edit(|a| a.fence_of(h).and_then(|f| f.active_mut().media.as_mut()).map(|m| m.from.retain(|s| *s != gone)));
    tabs::bind(h);
}

pub(in crate::fence) fn handle(h: HWND, id: usize) -> bool {
    match id {
        PREV => slides::step(h, -1),
        NEXT => slides::step(h, 1),
        OPEN => mouse::open(h),
        PLAY => control::toggle(h),
        MUTE => control::mute(h),
        LOOP => change(h, |m| m.once ^= true),
        APART => float::toggle(h),
        FULL => float::full(h),
        k @ PUT..REMOVE => add::more(h, Start::MEDIA[k - PUT]),
        REMOVE => remove(h),
        RELINK => add::relink(h),
        k @ FRAME..SPEED => _ = Border::ALL.get(k - FRAME).map(|b| change(h, |m| m.border = *b)),
        k @ SPEED..SHUFFLE => _ = SPEEDS.get(k - SPEED).map(|s| change(h, |m| m.secs = *s)),
        SHUFFLE => change(h, |m| m.shuffle ^= true),
        FILL => change(h, |m| m.fill = Fill::Cover),
        WHOLE => change(h, |m| m.fill = Fill::Whole),
        FIT => refit(h),
        BACK => change(h, |m| m.back ^= true),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_leaves_with_the_source_it_came_from() {
        let file = |p: &str| Source::File(p.into());
        let mut m = Media { from: vec![file(r"C:\a.jpg"), file(r"D:\Trip")], ..Media::default() };
        m.play.at = r"C:\a.jpg".into();
        assert_eq!(holder(&m), Some(&m.from[0]));
        m.play.at = r"D:\Trip\day 1\b.jpg".into();
        assert_eq!(holder(&m), Some(&m.from[1]));
        m.play.at = r"D:\Tripod.jpg".into();
        assert_eq!(holder(&m), None);
    }

    #[test]
    fn every_choice_of_the_menus_has_its_own_number() {
        assert!(FRAME + Border::ALL.len() <= SPEED && SPEED + SPEEDS.len() <= SHUFFLE && PUT + Start::MEDIA.len() == REMOVE);
        assert_eq!(SPEEDS.map(pause), ["0 s", "5 s", "10 s", "30 s", "1 min", "5 min", "30 min", "1 h"]);
    }
}
