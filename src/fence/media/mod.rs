mod add;
mod bar;
mod control;
mod deck;
mod float;
mod given;
mod load;
mod menu;
mod more;
mod mouse;
mod reel;
mod say;
mod screen;
mod show;
mod slides;

use super::{MISSING, MISSING_MS, fade, fence_of, layout, read, render, shot::Shot, view};
use crate::{
    app::with,
    domain::{
        Fence,
        media::{
            Media, Source,
            border::{Area, Border},
        },
        motions::Motion,
    },
    win::{now_ms, scale},
};
use load::{Ask, Found, Got};
use std::{path::PathBuf, sync::atomic::Ordering::Relaxed};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::SetTimer,
};

pub use add::show as show_media;
pub use add::{WM_READY, new, ready};
pub(super) use add::{bring, join, new_tab, paste, present};
pub(super) use bar::{bar_click, keys, on_bar};
pub use deck::register_class;
pub(super) use deck::{DECK, fading, rest, tick, up};
pub use float::refill;
pub(super) use float::{afloat, corner, cramped, decked, filled, floor, shape, shy, veiled};
pub(super) use given::{dragged, offered, stray, takes};
pub(super) use load::dirs;
pub(super) use menu::{entries, handle};
pub(super) use mouse::{SHUT, arrows, double, down, key, track, wheel};
pub use reel::{heard, turned, watch, watch_soon};
pub(super) use say::notice;
pub use screen::engine;
pub(super) use screen::{engine_at, paned, sync};
pub use show::{Show, Shows, State, prune};
pub(super) use slides::{SLIDE, due, uncovered};

pub(super) const WM_SHOWN: u32 = super::loader::WM_LOADED + 1;

pub(super) fn tab(h: HWND) -> Option<(u64, Media)> {
    read(h, |f| Some((f.active().id, f.shown_media()?))).flatten()
}

pub(super) fn active(h: HWND) -> bool {
    read(h, |f| f.active().media.is_some()) == Some(true)
}

pub(super) fn page(h: HWND) -> bool {
    show(h, |s| s.page()) == Some(true)
}

pub(super) fn border(h: HWND, m: &Media) -> Border {
    if page(h) && !filled(h) { m.border.gripped() } else { m.border }
}

fn show<R>(h: HWND, f: impl FnOnce(&mut Show) -> R) -> Option<R> {
    let id = read(h, |f| f.active().media.is_some().then_some(f.active().id)).flatten()?;
    with(|a| a.shows.get_mut(&id).map(f)).flatten()
}

pub(super) fn current(h: HWND) -> Option<Source> {
    let (_, m) = tab(h)?;
    let shown = show(h, |s| s.state == State::Shown || s.state == State::Gone)?;
    let known = m.from.iter().find(|s| s.name() == m.play.at).cloned();
    known.or_else(|| (!m.play.at.is_empty()).then(|| Source::File(PathBuf::from(&m.play.at)))).filter(|_| shown)
}

fn hole(h: HWND, f: &Fence, m: &Media) -> Area {
    m.border.hole(layout::geo(h, layout::open_size(h, f)).body(), |v| scale(h, v))
}

fn opening(h: HWND) -> Option<Area> {
    let (_, m) = tab(h)?;
    let hole = m.border.hole(layout::geo_now(h).body(), |v| scale(h, v));
    show(h, |s| s.pic.as_ref().and_then(|p| p.snug(m.border, hole)).unwrap_or(hole))
}

pub(super) fn refresh(h: HWND) {
    let busy = show(h, |s| {
        let busy = s.awaited(h.0 as isize, now_ms());
        s.again |= busy;
        busy
    });
    if busy != Some(true) {
        ask(h, 0);
    }
}

pub(super) fn ask(h: HWND, by: i32) {
    let Some(f) = fence_of(h) else { return };
    let Some(media) = f.shown_media() else { return };
    let (tab, area) = (f.active().id, hole(h, &f, &media));
    let Some(ask) = with(|a| {
        let s = a.shows.entry(tab).or_default();
        s.owed += by;
        (s.began, s.again) = (Some((h.0 as isize, now_ms())), false);
        let fits = |p: &&Shot| p.fits(area) && p.fill == media.fill;
        let still = s.state == State::Shown && s.film.is_none();
        let known = s.pic.as_ref().filter(fits).filter(|_| still).map(|p| (p.key.clone(), p.stamp));
        let turn = s.turn.fetch_add(1, Relaxed) + 1;
        let room = (area.2 - area.0, area.3 - area.1);
        Ask { tab, turn, now: s.turn.clone(), index: s.index, by: s.owed, room, known, media }
    }) else {
        return;
    };
    crate::mail::work(h, WM_SHOWN, move || load::find(&ask));
}

pub(super) fn discard(h: HWND) {
    deck::gone(h);
    with(|a| {
        let own = |s: &&mut Show| s.reel.as_ref().is_some_and(|r| r.owner == Some(h.0 as isize));
        a.shows.values_mut().filter(own).for_each(|s| s.reel = None);
    });
    crate::mail::drain::<Got>(h, WM_SHOWN);
}

fn accept(h: HWND, got: Got, here: bool) -> Option<bool> {
    with(|a| {
        let s = a.shows.get_mut(&got.tab)?;
        let was = (s.state, s.count > 1);
        (s.owed, s.began, s.count) = (0, None, got.count);
        let mut fresh = false;
        s.state = match got.found {
            Found::Nothing if got.count == 0 => State::Empty,
            Found::Nothing => State::Gone,
            Found::Same => State::Shown,
            Found::Photo(p) => {
                s.swap(Some(*p), None);
                fresh = true;
                State::Shown
            }
            Found::Film(f, p) => {
                fresh = s.film(f, *p);
                State::Shown
            }
        };
        let now = s.state;
        if now == State::Shown {
            s.index = got.index;
        } else {
            s.swap(None, None);
        }
        if let Some(at) = got.at.filter(|_| now == State::Shown) {
            let tab = a.cfg.fences.iter_mut().flat_map(|f| &mut f.tabs).find(|t| t.id == got.tab);
            if let Some(m) = tab.and_then(|t| t.media.as_mut()).filter(|m| m.play.at != at) {
                m.play.paused &= m.play.at.is_empty();
                (m.play.at, m.play.pos) = (at, 0.);
            }
        }
        let v = a.view(h)?;
        let first = here && v.shown.replace((got.tab, None)) != Some((got.tab, None));
        let changed = first || fresh || was != (now, got.count > 1);
        if changed {
            v.frame = None;
        }
        Some(changed)
    })
    .flatten()
}

pub(super) fn receive(h: HWND, lp: LPARAM) {
    let Some(got) = crate::mail::take::<Got>(lp) else { return };
    let (id, by) = (got.tab, got.by);
    if with(|a| a.shows.get(&id).is_some_and(|s| s.turn.load(Relaxed) == got.turn)) != Some(true) {
        return;
    }
    let (here, was, bar) = (tab(h).is_some_and(|t| t.0 == id), show(h, |s| s.state), page(h));
    let turns = matches!(&got.found, Found::Photo(p) if show(h, |s| s.pic.as_ref().is_none_or(|o| (&o.key, o.stamp) != (&p.key, p.stamp))) == Some(true));
    let from = if here && turns { fade::still(h, Motion::Photos) } else { None };
    let changed = accept(h, got, here) == Some(true);
    if !here {
        return;
    }
    let (state, again) = show(h, |s| (s.state, std::mem::take(&mut s.again))).unwrap_or_default();
    view(h, |v| v.missing = state == State::Gone);
    if state == State::Gone {
        let _ = unsafe { SetTimer(Some(h), MISSING, MISSING_MS, None) };
    }
    if page(h) != bar {
        layout::orient(h);
        layout::apply(h);
    }
    if let Some(at) = show(h, |s| if s.page() { s.fit.take() } else { None }).flatten() {
        add::grow(h, at);
    }
    match from {
        Some(from) => fade::begin(h, from, if by == 0 || slides::by_hand(h) { fade::SOON } else { fade::SLOW }),
        None if changed => render(h),
        None => {}
    }
    if was == Some(State::Gone) && state == State::Shown {
        super::tabs::rewatch(h);
    }
    if show(h, |s| s.film.is_some()) == Some(true) {
        watch_soon();
    }
    slides::arm(h);
    if again {
        ask(h, 0);
    } else {
        crate::tray::timers::trim_soon();
    }
}

pub(super) fn fronted(to: HWND) {
    float::fronted(to);
    reel::fronted();
}

pub(super) fn settle(h: HWND) {
    if view(h, |v| v.drag.is_some()) != Some(false) {
        return;
    }
    let Some(f) = fence_of(h) else { return };
    let Some(m) = f.shown_media() else { return };
    let area = hole(h, &f, &m);
    if show(h, |s| s.began.is_none() && s.film.is_none() && s.pic.as_ref().is_some_and(|p| !p.fits(area) || p.fill != m.fill)) == Some(true)
    {
        ask(h, 0);
    }
}
