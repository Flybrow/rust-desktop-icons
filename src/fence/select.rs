use super::{ghost, items, layout, render, system, to_screen, view};
use crate::{
    app::with,
    domain::motion::Kind,
    domain::pins::key,
    domain::system::Sys,
    i18n::T,
    keep, report, rules, shell,
    shell::Landing,
    store,
    win::{cursor_pos, dragged},
};
use std::{collections::HashSet, path::PathBuf};
use windows::Win32::{
    Foundation::*,
    UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
};

fn content(h: HWND, p: (i32, i32)) -> (i32, i32) {
    let scroll = view(h, |v| v.scroll).unwrap_or(0);
    let (x, y) = layout::geo_now(h).to_content(p);
    (x, y + scroll)
}

pub(super) fn all(h: HWND) {
    let paths = view(h, |v| v.items.iter().map(|i| i.path.clone()).collect()).unwrap_or_default();
    replace(h, paths);
}

pub(super) fn replace(h: HWND, paths: HashSet<PathBuf>) {
    let fresh: Vec<PathBuf> = view(h, |v| paths.iter().filter(|p| !v.selected.contains(*p)).cloned().collect()).unwrap_or_default();
    view(h, |v| v.selected = paths);
    super::fx::start(h, fresh, Kind::Select);
    render(h);
}

pub(super) fn clear(h: HWND) {
    if view(h, |v| !v.selected.is_empty()) == Some(true) {
        replace(h, HashSet::new());
    }
}

pub(super) fn away(h: HWND, to: HWND) {
    super::browse::left(h, to);
    if super::browse::away(h, to) {
        clear(h);
    }
}

fn picked(h: HWND, gap: bool) -> Vec<PathBuf> {
    let chosen = |v: &crate::app::View, i: &crate::app::Item| v.selected.contains(&i.path) && super::loader::gap(&i.path) == gap;
    view(h, |v| v.items.iter().filter(|i| chosen(v, i)).map(|i| i.path.clone()).collect()).unwrap_or_default()
}

pub(super) fn selection(h: HWND) -> Vec<PathBuf> {
    picked(h, false)
}

pub(super) fn gaps(h: HWND) -> Vec<PathBuf> {
    picked(h, true)
}

pub(super) fn focus(h: HWND, p: &PathBuf) -> Vec<PathBuf> {
    if !view(h, |v| v.selected.contains(p)).unwrap_or(false) {
        replace(h, HashSet::from([p.clone()]));
    }
    selection(h)
}

fn drag(h: HWND, paths: &[PathBuf], at: (i32, i32)) {
    let sys: Vec<Sys> = paths.iter().filter_map(|p| Sys::of(p)).collect();
    if sys.len() == paths.len() {
        return system::drag(h, at, sys);
    }
    let paths = &paths.iter().filter(|p| Sys::of(p).is_none()).cloned().collect::<Vec<_>>();
    rules::expect_on_desktop(paths);
    let image = ghost::at(h, at);
    let pinned = keep::on() && with(|a| a.cfg.pin_keys()).is_some_and(|k| paths.iter().any(|p| k.contains(&key(p))));
    let apart = !pinned && store::leaves_the_drive(paths);
    let desk = if pinned {
        Landing::Ours
    } else if apart {
        Landing::Moves
    } else {
        Landing::Explorer
    };
    with(|a| a.sys_drag = sys.clone());
    let out = shell::drag_out(h, paths, image, false, desk);
    super::slide::cancel(h);
    let sys = with(|a| std::mem::take(&mut a.sys_drag)).unwrap_or_default();
    let here = out.at.is_some_and(|p| super::hwnds().contains(&crate::win::root_at(p)));
    if out.at.is_none() || here {
        rules::unexpect_on_desktop(paths);
    }
    if out.over_desktop && !sys.is_empty() {
        system::place(&sys, None, true);
        items::reload_all();
    }
    if out.landed {
        let at = out.at.unwrap_or_else(cursor_pos);
        let (moved, errors) = keep::release(paths, at);
        if apart {
            keep::show_at(moved, at);
        }
        items::reload_all();
        report::failures(T::ErrMove, &errors);
    } else if !here && paths.iter().any(|p| !p.exists()) {
        crate::undo::forget();
    }
}

pub(super) fn down(h: HWND, p: (i32, i32), ctrl: bool, shift: bool) {
    let fresh = super::press::begin(h);
    let Some(path) = items::item_at(h, p) else {
        let c = content(h, p);
        with(|a| {
            a.view(h).map(|v| {
                v.band = Some((c, c));
                if !ctrl {
                    v.selected.clear();
                }
                v.band_base = v.selected.clone();
            })
        });
        unsafe { SetCapture(h) };
        return render(h);
    };
    if ctrl {
        if view(h, |v| v.selected.insert(path.clone()) || !v.selected.remove(&path)) == Some(true) {
            super::fx::start(h, [path], Kind::Select);
        }
        return render(h);
    }
    if super::loader::gap(&path) {
        return gap_down(h, path, p);
    }
    let press = super::press::of(h, &path, p, shift, fresh);
    let paths = focus(h, &path);
    super::fx::hold(h, Some(path.clone()));
    let dragged = crate::perf::span("press.held", h.0 as isize, || dragged(h, to_screen(h, p)));
    super::fx::hold(h, None);
    if dragged {
        render(h);
    }
    match dragged {
        true if press.locked => {}
        true => drag(h, &paths, p),
        false => {
            super::fx::start(h, [path.clone()], Kind::Press);
            replace(h, HashSet::from([path.clone()]));
            super::press::released(h, path, press);
        }
    }
}

pub(super) fn track(h: HWND, p: (i32, i32)) -> bool {
    if view(h, |v| v.gap_drag.is_some()) == Some(true) {
        super::slide::over(h, p);
        return true;
    }
    if view(h, |v| v.band.is_none()) != Some(false) {
        return false;
    }
    let c = content(h, p);
    let w = layout::geo_now(h).grid_w();
    let shape = super::shape(h, w);
    let done = with(|a| {
        let flow = layout::flow(a, h, w, shape)?;
        let v = a.view(h)?;
        let (start, _) = v.band?;
        v.band = Some((start, c));
        let hit: HashSet<PathBuf> = flow.in_rect((start.0, start.1, c.0, c.1)).into_iter().map(|i| v.items[i].path.clone()).collect();
        let next: HashSet<PathBuf> = hit.union(&v.band_base).cloned().collect();
        let fresh: Vec<PathBuf> = next.difference(&v.selected).cloned().collect();
        v.selected = next;
        Some(fresh)
    });
    let Some(fresh) = done.flatten() else { return false };
    super::fx::start(h, fresh, Kind::Select);
    render(h);
    true
}

fn gap_down(h: HWND, path: PathBuf, p: (i32, i32)) {
    replace(h, HashSet::from([path.clone()]));
    if dragged(h, to_screen(h, p)) && super::gaps::allowed(h) {
        view(h, |v| v.gap_drag = Some(path.clone()));
        super::slide::begin(h, &[path]);
        unsafe { SetCapture(h) };
    }
}

fn gap_drop(h: HWND, gap: PathBuf, (x, y): (i32, i32)) {
    if !unsafe { windows::Win32::Graphics::Gdi::PtInRect(&crate::win::client_rect(h), POINT { x, y }) }.as_bool() {
        return super::slide::cancel(h);
    }
    if super::slide::commit(h) {
        return;
    }
    let target = items::item_at(h, (x, y)).filter(|t| *t != gap);
    super::arrange::move_within(h, &[gap], target);
}

pub(super) fn drop_gap(h: HWND) -> bool {
    if view(h, |v| v.gap_drag.take()).flatten().is_none() {
        return false;
    }
    let _ = unsafe { ReleaseCapture() };
    super::slide::cancel(h);
    true
}

pub(super) fn up(h: HWND, p: (i32, i32)) {
    if let Some(gap) = view(h, |v| v.gap_drag.take()).flatten() {
        let _ = unsafe { ReleaseCapture() };
        return gap_drop(h, gap, p);
    }
    if with(|a| a.view(h).and_then(|v| v.band.take())).flatten().is_some() {
        let _ = unsafe { ReleaseCapture() };
        render(h);
    }
}
