use super::{
    given::{called, stream, usable},
    load,
    menu::holder,
    tab,
};
use crate::{
    app::{self, edit, with},
    domain::{
        Fence, Tab,
        media::{
            Link, Source,
            fit::{FILM, PHOTO, at_least, first_size, inside, whole},
        },
        start::{Place, Start},
    },
    fence::{fence_of, layout, tabs, update},
    i18n::T,
    report, shell,
    win::{cursor_pos, scale, scale_at, window_rect, work_area},
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::WM_APP,
};

pub const WM_READY: u32 = WM_APP + 26;

pub struct Ready {
    from: Vec<Source>,
    title: Option<String>,
    place: Place,
    size: Option<(i32, i32)>,
    alone: bool,
    guest: bool,
}

impl Ready {
    fn framed(&self) -> Place {
        match (self.place, self.size.filter(|_| self.alone)) {
            (Place::In(drawn), Some(size)) => {
                let least = [Fence::MIN.0, Fence::MIN.1].map(|v| scale_at((drawn[0], drawn[1]), v));
                Place::In(inside(size, drawn, least.into()))
            }
            (place, _) => place,
        }
    }

    fn fits_later(&self) -> bool {
        self.size.is_none() && (self.alone || matches!(self.place, Place::At(_)))
    }
}

fn typed(title: T, was: &str) -> Option<Link> {
    let mut text = was.to_string();
    loop {
        text = crate::prompt::link(title, &text)?;
        match stream(&text) {
            Some(Source::Link(l)) => return Some(l),
            _ => report::tell(T::LinkBad, &text),
        }
    }
}

pub(super) fn relink(h: HWND) {
    let Some((fence, (id, m))) = super::read(h, |f| f.id).zip(tab(h)) else { return };
    let Some(Source::Link(was)) = holder(&m).cloned() else { return };
    let Some(to) = typed(T::EditLink, &was.url) else { return };
    edit(|a| {
        let t = a.cfg.tab_mut(fence, id)?;
        if t.title == was.title() {
            t.title = to.title();
        }
        t.media.as_mut().map(|m| m.readdress(&was.url, to))
    });
    if let Some(h) = super::super::window(fence) {
        super::say::again(h);
        tabs::bind(h);
    }
}

fn pick(h: HWND, kind: Start) -> Vec<Source> {
    match kind {
        Start::Slides => shell::pick::folder(h).map(Source::File).into_iter().collect(),
        Start::Live => typed(T::StartLive, "").map(Source::Link).into_iter().collect(),
        _ => usable(shell::pick::media(h)),
    }
}

pub(super) fn files(h: HWND) {
    more(h, Start::Photos);
}

pub(super) fn more(h: HWND, kind: Start) {
    let Some((fence, id)) = super::read(h, |f| (f.id, f.active().id)) else { return };
    let list = pick(h, kind);
    if let Some(h) = super::super::window(fence) {
        put(h, id, list);
    }
}

fn put(h: HWND, id: u64, list: Vec<Source>) -> bool {
    let added = edit(|a| {
        let m = a.fence_of(h)?.tabs.iter_mut().find(|t| t.id == id)?.media.as_mut()?;
        let first = m.from.len();
        let more = m.add(list);
        if more {
            m.play.at = m.from[first].name();
            if let Some(s) = a.shows.get_mut(&id) {
                s.index = s.count;
            }
        }
        Some(more)
    });
    let added = added.flatten() == Some(true);
    if added {
        tabs::bind(h);
    }
    added
}

pub(in crate::fence) fn bring(h: HWND, tab: &Tab, paths: Vec<PathBuf>) {
    put(h, tab.id, usable(paths));
}

pub(in crate::fence) fn join(h: HWND, s: Source) {
    if let Some((id, _)) = tab(h) {
        put(h, id, vec![s]);
    }
}

pub(in crate::fence) fn paste(h: HWND) {
    let Some((id, _)) = tab(h) else { return };
    let files = shell::clip::get().map(|(files, _)| usable(files)).unwrap_or_default();
    if !files.is_empty() {
        put(h, id, files);
    } else if let Some(s) = shell::clip::text(h).and_then(|t| stream(&t)) {
        put(h, id, vec![s]);
    }
}

pub(in crate::fence) fn new_tab(h: HWND, kind: Start) {
    let Some(fence) = super::read(h, |f| f.id) else { return };
    let from = pick(h, kind);
    if let Some(h) = super::super::window(fence).filter(|_| !from.is_empty()) {
        let title = load::title(&from);
        tabs::add_media(h, title, from);
    }
}

fn open_new(from: Vec<Source>, place: Place, guest: bool) {
    let Some(tray) = crate::tray::hwnd().filter(|_| !from.is_empty()) else { return };
    crate::mail::work(tray, WM_READY, move || {
        let all = load::listed(&from);
        let size = all.first().and_then(Source::path).and_then(|p| shell::picture::Picture::open(p).ok()).map(|p| p.size());
        Some(Ready { title: load::title(&from), place, size, alone: all.len() == 1, guest, from })
    });
}

pub fn ready(lp: LPARAM) {
    let Some(r) = crate::mail::take::<Ready>(lp) else { return };
    let (place, later) = (r.framed(), r.fits_later());
    let size = r.size.map_or(FILM, |s| first_size(s, PHOTO));
    let made = crate::undo::step(|| app::new_media(r.from, r.title, (place, size), !r.alone));
    if let Some(tab) = made.filter(|_| later) {
        with(|a| a.shows.entry(tab).or_default().fit = Some(place));
    }
    made.filter(|_| r.guest).and_then(crate::fence::window).into_iter().for_each(super::float::visit);
}

pub(in crate::fence) fn present(paths: Vec<PathBuf>) {
    open_new(usable(paths), cursor_pos().into(), true);
}

pub fn show(list: Vec<OsString>) {
    let of = |one: &OsString| match one.to_str().filter(|t| t.contains("://")) {
        Some(t) => stream(t).into_iter().collect(),
        None => usable(vec![PathBuf::from(one)]),
    };
    let from: Vec<Source> = list.iter().flat_map(of).collect();
    match from.is_empty() {
        true => report::tell(T::LinkBad, &list.first().map(|p| called(Path::new(p))).unwrap_or_default()),
        false => open_new(from, cursor_pos().into(), true),
    }
}

pub(super) fn shaped(h: HWND, f: &Fence, size: (i32, i32), like: (i32, i32)) -> (i32, i32) {
    let border = f.active().media.as_ref().map(|m| super::border(h, m)).unwrap_or_default();
    let body = layout::geo(h, layout::open_size(h, f)).body();
    let (w, ht) = border.fitted(like, size, |v| scale(h, v));
    (f.w + w - (body.2 - body.0), f.h + ht - (body.3 - body.1))
}

pub(super) fn settle(h: HWND, size: (i32, i32), at: Place) {
    let Some(f) = fence_of(h) else { return };
    let like = match at {
        Place::At(_) => <[i32; 2]>::from(first_size(size, FILM)).map(|v| scale(h, v)).into(),
        Place::In(_) => whole(size, layout::geo(h, layout::open_size(h, &f)).body()),
    };
    let (w, ht) = shaped(h, &f, size, at_least(like, super::float::least(h).unwrap_or_default()));
    place(h, (f.x + (f.w - w) / 2, f.y + (f.h - ht) / 2), (w, ht));
}

pub(super) fn grow(h: HWND, at: Place) {
    if let Some(size) = super::show(h, |s| s.link().and_then(|l| l.page()).map(|p| p.size())).flatten() {
        settle(h, size, at);
        super::super::anim::start(h);
        super::watch_soon();
    }
}

pub(super) fn place(h: HWND, (x, y): (i32, i32), (w, ht): (i32, i32)) {
    let a = work_area(&window_rect(h));
    let (x, y) = (x.clamp(a.left, (a.right - w).max(a.left)), y.clamp(a.top, (a.bottom - ht).max(a.top)));
    update(h, |f| (f.x, f.y, f.w, f.h) = (x, y, w, ht));
}

pub fn new(h: HWND, kind: Start, place: Place) {
    open_new(pick(h, kind), place, false);
}
