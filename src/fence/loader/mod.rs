mod read;

use super::{TABS, WM_CHANGED, layout, read as fence, view};
use crate::{
    app::{Item, View, with},
    domain::{
        Tab,
        lanes::{Key, Why},
        order,
    },
    shell, store,
};
use read::{How, Read, Thumbs};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    thread,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(super) const WM_LOADED: u32 = WM_CHANGED + TABS as u32;
struct Batch {
    loaded: Option<(Key, u64, Read)>,
    lane: usize,
    began: u64,
    last: bool,
}

pub(super) fn gap(p: &Path) -> bool {
    order::gap(&store::name(p)).is_some()
}

fn far(t: &Tab) -> bool {
    let dir = store::tab_dir(t);
    [Some(&dir), t.pins.first().map(|p| &p.path)].into_iter().flatten().any(|p| shell::remote(&p.to_string_lossy()))
}

pub(super) fn bare(mut items: Vec<Item>) -> Vec<Item> {
    items.iter_mut().for_each(|i| i.thumb = None);
    items
}

pub(super) fn thumbs(h: HWND) {
    let wanted = view(h, |v| v.items.iter().any(|i| read::thumbable(&i.path))) == Some(true);
    if let Some(tab) = fence(h, |f| f.look.thumbs.then(|| f.active().clone())).flatten().filter(|_| wanted) {
        again(h, vec![tab]);
    }
}

pub(super) fn request(h: HWND, tabs: Vec<Tab>) {
    ask(h, tabs, Why::Changed);
}

pub(super) fn again(h: HWND, tabs: Vec<Tab>) {
    ask(h, tabs, Why::Again);
}

pub(super) fn fill(h: HWND) {
    ask(h, fence(h, |f| f.active().clone()).into_iter().collect(), Why::Shown);
}

fn ask(h: HWND, mut tabs: Vec<Tab>, why: Why) {
    let Some(active) = fence(h, |f| f.active().id) else { return };
    let shows = tabs.iter().any(|t| t.media.is_some() && t.id == active);
    tabs.retain(|t| t.media.is_none());
    if shows {
        super::media::refresh(h);
    }
    let open = super::browse::current(h).is_some();
    let mut lanes: [Vec<(Key, Tab)>; 2] = Default::default();
    for t in tabs {
        let under = open && t.id == active;
        if under {
            let inner = super::browse::tab(h, t.clone());
            lanes[far(&inner) as usize].push(((t.id, false), inner));
        }
        lanes[far(&t) as usize].push(((t.id, under), t));
    }
    lanes.iter_mut().for_each(|jobs| jobs.retain(|(key, _)| why.wants(key)));
    for (lane, jobs) in lanes.into_iter().enumerate().filter(|(_, j)| !j.is_empty()) {
        start(h, (lane, active), jobs, why);
    }
}

fn start(h: HWND, (lane, active): (usize, u64), jobs: Vec<(Key, Tab)>, why: Why) {
    let began = crate::win::now_ms() as u64;
    let Some(look) = fence(h, |f| f.look.clone()) else { return };
    let keys: Vec<Key> = jobs.iter().map(|j| j.0).collect();
    let Some(gens) = view(h, |v| v.lanes.admit(lane, &keys, why, began)).flatten() else { return };
    let faces = with(|a| a.cfg.faces()).unwrap_or_default();
    let shown = (active, false);
    let prev = |v: &mut View| v.all().iter().filter_map(|i| Some((i.path.clone(), i.thumb.clone()?))).collect::<Thumbs>();
    let mut jobs: Vec<(Key, u64, (Tab, i32), How)> = jobs
        .into_iter()
        .zip(gens)
        .map(|((key, t), g)| {
            let mode = t.mode(look.list);
            let px = super::modes::metrics_of(h, &look, mode).1;
            let thumbs = (look.thumbs && key == shown).then_some(px);
            let prev = thumbs.and_then(|_| view(h, prev)).unwrap_or_default();
            (key, g, (t, px), (thumbs, mode.rich(), prev))
        })
        .collect();
    jobs.sort_by_key(|j| j.0 != shown);
    crate::perf::mark("load", h.0 as isize, jobs.len() as f64);
    let hwnd = h.0 as isize;
    thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let n = jobs.len();
        for (i, (key, g, (t, px), how)) in jobs.into_iter().enumerate() {
            let read = || (key, g, read::load(&t, px, how, &faces));
            let loaded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).ok();
            crate::mail::post(HWND(hwnd as _), WM_LOADED, Batch { loaded, lane, began, last: i + 1 == n });
        }
        if com {
            unsafe { CoUninitialize() };
        }
        crate::perf::flush();
    });
}

pub(super) fn retry(h: HWND) {
    if view(h, |v| v.missing) == Some(true) {
        if let Some(tab) = fence(h, |f| f.active().clone()) {
            again(h, vec![tab]);
        }
    } else {
        let _ = unsafe { KillTimer(Some(h), super::MISSING) };
    }
}

pub(super) fn discard(h: HWND) {
    crate::mail::drain::<Batch>(h, WM_LOADED);
}

pub(super) fn receive(h: HWND, lp: LPARAM) {
    let Some(batch) = crate::mail::take::<Batch>(lp) else { return };
    let ended = |v: &mut View| if batch.last { v.lanes.finished(batch.lane, batch.began) } else { vec![] };
    let keys = view(h, ended).unwrap_or_default();
    let queued = |f: &crate::domain::Fence| f.tabs.iter().filter(|t| keys.iter().any(|k| k.0 == t.id)).cloned().collect::<Vec<_>>();
    let Some((active, waiting)) = fence(h, |f| (f.active().id, queued(f))) else { return };
    let (mut back, mut arrived) = (false, vec![]);
    let mut show = |v: &mut View, loaded: (Key, u64, Read)| {
        let (key, g, Read { items, missing, root }) = loaded;
        let mut changed = false;
        let (id, under) = key;
        if (under && v.browse.is_empty()) || !v.lanes.current(key, g) {
            return false;
        }
        if under || id != active || v.browse.is_empty() {
            if let Some((.., known)) = v.roots.iter_mut().find(|r| r.0 == id) {
                back |= root.is_some() && super::roots::replaced(*known, root);
                *known = root;
            }
            v.cache.retain(|(t, _)| *t != id);
        }
        if under || id != active {
            if !missing {
                v.cache.push((id, bare(items)));
            }
            return false;
        }
        let was = std::mem::replace(&mut v.missing, missing);
        back |= was && !missing;
        changed |= was != missing;
        if missing {
            let _ = unsafe { SetTimer(Some(h), super::MISSING, super::MISSING_MS, None) };
        }
        let present: HashSet<&PathBuf> = items.iter().map(|i| &i.path).collect();
        v.selected.retain(|p| present.contains(p));
        let key = Some((id, v.browse.last().cloned()));
        if v.all() != items {
            (changed, v.hover) = (true, None);
        }
        let before = v.all();
        if v.shown == key && items.len() > before.len() {
            let old: HashSet<&PathBuf> = before.iter().map(|i| &i.path).collect();
            arrived.extend(items.iter().filter(|i| !old.contains(&i.path)).map(|i| i.path.clone()));
        }
        changed |= v.shown != key;
        v.shown = key;
        super::filter::show(v, items);
        changed
    };
    let changed = batch.loaded.and_then(|loaded| view(h, |v| show(v, loaded))) == Some(true);
    if batch.last || changed {
        view(h, |v| v.pace.done(changed));
    }
    if back {
        super::tabs::rewatch(h);
        super::reload(h);
    }
    super::fx::start(h, arrived, crate::domain::motion::Kind::Arrive);
    if changed {
        layout::apply(h);
    }
    if waiting.is_empty() {
        crate::tray::timers::trim_soon();
    } else {
        ask(h, waiting, Why::Queued(&keys));
    }
}
