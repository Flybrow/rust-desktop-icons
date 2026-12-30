use super::{TABS, WM_CHANGED, actions, fence_of, layout, loader, read, reload, to_client, update, update_tab, view, window};
use crate::{
    app::with,
    domain::{Tab, grid, media::Source, start::Start, system::Sys},
    i18n::T,
    keep, report, shell, store,
};
use std::path::PathBuf;
use windows::Win32::Foundation::*;

pub fn bind(h: HWND) {
    let Some(tabs) = read(h, |f| f.tabs.clone()) else { return };
    layout::orient(h);
    view(h, |v| {
        v.scroll = 0;
        v.cache.retain(|(id, _)| tabs.iter().any(|t| t.id == *id));
        v.lanes.keep(|id| tabs.iter().any(|t| t.id == id));
    });
    rewatch(h);
    reload(h);
}

pub(super) fn rewatch(h: HWND) {
    let Some((tabs, keep)) = with(|a| Some((a.fence_of(h)?.tabs.clone(), a.cfg.keep_on_desktop))).flatten() else { return };
    view(h, |v| {
        v.watches.clear();
        v.desk_watch = desk_watch(&tabs);
    });
    let (mut watches, mut blind, mut roots) = (vec![], vec![], vec![]);
    for (i, t) in tabs.iter().enumerate().take(TABS).filter(|(_, t)| t.note.is_none()) {
        let msg = WM_CHANGED + i as u32;
        if let Some(m) = &t.media {
            let (near, far) = super::media::dirs(m);
            watches.extend(near.iter().filter_map(|d| shell::Watch::new(h, d, msg)));
            blind.extend(far.then_some(i));
            continue;
        }
        let dir = store::tab_dir(t);
        let remote = shell::remote(&dir.to_string_lossy());
        if remote {
            blind.push(i);
        } else if t.portal.is_some() {
            roots.push((t.id, i, dir.clone(), super::roots::of(&dir)));
        }
        match (!remote).then(|| shell::Watch::new(h, &dir, msg)).flatten() {
            Some(w) => watches.push(w),
            None if !keep && !remote && dir.is_dir() => {
                report::log(&format!("cannot watch {}, polled every {} s", dir.display(), super::POLL_MS / 1000));
                blind.push(i);
            }
            None => {}
        }
        let desks = if t.pins.is_empty() { vec![] } else { shell::desktops() };
        let recycle = t.system.contains(&Sys::RecycleBin).then(|| Sys::RecycleBin.path());
        watches.extend(desks.iter().chain(recycle.as_ref()).filter_map(|d| shell::Watch::new(h, d, msg)));
    }
    let active = with(|a| a.fence_of(h).map(|f| f.tab)).flatten().unwrap_or(0);
    watches.extend(super::browse::watch(h, active));
    if super::browse::current(h).is_some_and(|d| shell::remote(&d.to_string_lossy())) && !blind.contains(&active) {
        blind.push(active);
    }
    let polled = !blind.is_empty() || !roots.is_empty();
    view(h, |v| (v.watches, v.blind, v.roots) = (watches, blind, roots));
    match polled {
        true => _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(h), super::POLL, super::POLL_MS, None) },
        false => _ = unsafe { windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(h), super::POLL) },
    }
}

pub(super) fn desk_watch(tabs: &[Tab]) -> (Vec<u64>, Vec<PathBuf>) {
    let pinned: Vec<u64> = tabs.iter().filter(|t| !t.pins.is_empty()).map(|t| t.id).collect();
    let desks = if pinned.is_empty() { vec![] } else { shell::desktops() };
    (pinned, desks)
}

pub(super) fn at(h: HWND, p: (i32, i32)) -> Option<usize> {
    if super::filter::active(h) {
        return None;
    }
    let (n, g) = (read(h, |f| f.tabs.len())?, layout::geo_now(h));
    g.along_bar(p).filter(|_| n > 1).and_then(|a| grid::split(g.length(), n, a))
}

pub(super) fn click(h: HWND, screen: (i32, i32)) -> bool {
    let Some(i) = at(h, to_client(h, screen)) else { return false };
    if super::browse::on_arrow(h, screen) || crate::win::dragged(h, screen) {
        return false;
    }
    select(h, i);
    true
}

pub(super) fn hover(h: HWND, screen: (i32, i32)) {
    let seg = at(h, to_client(h, screen));
    let entered = view(h, |v| std::mem::replace(&mut v.bar_tab, seg) != seg && v.edit.is_none() && v.note.is_none()) == Some(true);
    if let Some(i) = seg.filter(|_| entered && super::browse::current(h).is_none()) {
        select(h, i);
    }
}

pub(super) fn off_bar(h: HWND) {
    view(h, |v| v.bar_tab = None);
}

pub(super) fn select(h: HWND, i: usize) {
    if read(h, |f| f.tab == i || i >= f.tabs.len()) != Some(false) {
        return;
    }
    super::edit::leave(h);
    super::note::finish(h);
    super::select::drop_gap(h);
    super::columns::up(h);
    super::slide::cancel(h);
    let from = fence_of(h).and_then(|f| super::anim::extent(h, &f));
    let left = with(|a| {
        let f = a.fence_of(h).filter(|f| f.tab != i && i < f.tabs.len())?;
        let (old, was) = (f.active().id, std::mem::replace(&mut f.tab, i));
        Some((old, a.view(h)?.fx.tab_at(was, super::pacer::now())))
    })
    .flatten();
    let Some((old, was)) = left else { return };
    let Some((hit, browsed)) = swap(h, old) else { return };
    super::fx::tab(h, was);
    match from {
        Some(from) if hit => super::anim::grow(h, from),
        None if hit => layout::apply(h),
        _ => super::render(h),
    }
    if browsed {
        bind(h)
    } else if super::media::active(h) {
        loader::fill(h)
    } else if hit {
        loader::thumbs(h);
        super::roots::probe(h);
    } else {
        loader::fill(h)
    }
}

fn swap(h: HWND, old: u64) -> Option<(bool, bool)> {
    with(|a| {
        let (new, media) = a.fence_of(h).map(|f| (f.active().id, f.active().media.is_some()))?;
        let v = a.view(h)?;
        (v.fade, v.arrow) = (None, (false, 0));
        let browsed = !std::mem::take(&mut v.browse).is_empty();
        super::filter::clear(v);
        let items = std::mem::take(&mut v.items);
        v.cache.retain(|(id, _)| *id != old);
        if v.shown.take() == Some((old, None)) && !v.missing {
            v.cache.push((old, loader::bare(items)));
        }
        (v.scroll, v.floor, v.missing, v.hover, v.frame) = (0, 0, false, None, None);
        v.fx.clear();
        let found = v.cache.iter().position(|(id, _)| *id == new).map(|k| v.cache.remove(k).1);
        let hit = found.is_some() || media;
        v.shown = hit.then_some((new, None));
        v.items = found.unwrap_or_default();
        Some((hit, browsed))
    })
    .flatten()
}

fn add(h: HWND, (title, name): (Option<String>, T), make: impl FnOnce(u64, &str) -> Tab) -> bool {
    super::note::finish(h);
    let Some((old, full)) = read(h, |f| (f.active().id, f.tabs.len() >= TABS)) else { return false };
    if full {
        report::tell(T::TooManyTabs, "");
        return false;
    }
    let Some(dir) = crate::app::edit(|a| {
        let title = title.unwrap_or_else(|| a.t(name).into());
        let tab = make(a.cfg.next_id(&store::dir_ids()), &title);
        let f = a.fence_of(h)?;
        f.add_tab(tab).then(|| f.active().files().then(|| store::tab_dir(f.active())))
    })
    .flatten() else {
        return false;
    };
    report::failures(T::ErrSave, &store::ensure(&dir.into_iter().collect::<Vec<_>>()));
    swap(h, old);
    update(h, |_| {});
    bind(h);
    true
}

pub(super) fn start(h: HWND, s: Start) {
    match s {
        Start::Icons => _ = add(h, (None, T::NewTab), |id, title| Tab { id, title: title.into(), ..Tab::default() }),
        Start::Folder => {
            if let Some((dir, title)) = shell::pick::named_folder(h) {
                add(h, (title, T::NewTab), |id, title| Tab { id, title: title.into(), portal: Some(dir), ..Tab::default() });
            }
        }
        Start::Note => {
            if add(h, (None, T::Note), Tab::note) {
                super::note::begin(h);
            }
        }
        Start::Photos | Start::Slides | Start::Live => super::media::new_tab(h, s),
    }
}

pub(super) fn add_media(h: HWND, title: Option<String>, from: Vec<Source>) {
    add(h, (title, T::MediaList), |id, title| Tab::media(id, title, from));
}

pub(super) fn filter(h: HWND) {
    let Some((current, fence, tab)) = read(h, |f| (f.active().filter.clone(), f.id, f.active().id)) else { return };
    let Some(text) = crate::prompt::filter(&current) else { return };
    let Some(h) = window(fence) else { return };
    update_tab(h, tab, |t| t.filter = text);
    reload(h);
}

pub(super) fn shift(h: HWND, by: isize) {
    super::note::finish(h);
    let moved = crate::app::edit(|a| {
        let f = a.fence_of(h)?;
        let i = f.tab.min(f.tabs.len() - 1);
        f.move_tab(by).then_some((i, f.tab))
    });
    let Some((i, j)) = moved.flatten() else { return };
    view(h, |v| {
        v.dirty.iter_mut().for_each(|d| {
            *d = if *d == i {
                j
            } else if *d == j {
                i
            } else {
                *d
            }
        })
    });
    rewatch(h);
    layout::apply(h);
}

pub(super) fn remove(h: HWND) {
    super::note::finish(h);
    let ask = |t: &Tab| match &t.note {
        Some(n) => (!n.is_empty()).then_some(T::ConfirmDeleteNote),
        None => t.files().then_some(T::ConfirmDeleteTab),
    };
    let Some((fence, id, ask)) = read(h, |f| (f.tabs.len() > 1).then(|| (f.id, f.active().id, ask(f.active())))).flatten() else {
        return;
    };
    if ask.is_some_and(|q| !crate::report::confirm(h, q)) {
        return;
    }
    let Some((h, tab)) = window(fence).and_then(|h| {
        let f = fence_of(h).filter(|f| f.tabs.len() > 1)?;
        Some((h, f.tabs.into_iter().find(|t| t.id == id)?))
    }) else {
        return;
    };
    if !actions::empty(h, std::slice::from_ref(&tab)) {
        return;
    }
    crate::app::change(|c| c.remove_tab(fence, tab.id));
    swap(h, tab.id);
    layout::apply(h);
    keep::soon();
    super::system::released(std::slice::from_ref(&tab));
    bind(h);
    crate::settings::refresh();
}
