mod cloud;
pub mod cover;
mod dll;
mod inject;
mod keeper;
mod migrate;
mod place;

use crate::{
    app::{change, with},
    domain::pins::{GRACE_MS, Listing, Missing, Pin, key},
    fence, rules, shell,
    win::now_ms,
};
pub use cloud::offer as offer_cloud;
pub use inject::reply;
pub use keeper::{SOON, TICK, apply, restore, show_at, shutdown, soon, tick};
pub use migrate::{WM_KEEP, drain, finish, resume, settle, sync};
pub use place::{bring_back, paste, place, release, stays};
use std::{cell::RefCell, collections::HashMap, path::PathBuf};

thread_local! {
    static MISSING: RefCell<Missing> = RefCell::new(Missing::default());
}

pub fn live() -> bool {
    !cfg!(debug_assertions) || std::env::var_os("RDI_REAL_DESKTOP").is_some()
}

pub fn on() -> bool {
    with(|a| a.cfg.keep_on_desktop).unwrap_or(false)
}

pub fn pin_of(path: PathBuf) -> Pin {
    Pin { id: shell::file_id(&path), path }
}

pub fn toggle() {
    change(|c| c.keep_on_desktop ^= true);
    sync(true);
    crate::undo::forget();
}

fn ids(desks: &[PathBuf]) -> HashMap<String, u64> {
    desks.iter().flat_map(|d| shell::file_ids(d)).collect()
}

fn listing() -> Option<Listing> {
    shell::desktop()?;
    let desks = shell::desktops();
    let (found, failed) = shell::listed(&desks).ok()?;
    if !failed.is_empty() {
        return None;
    }
    let ids = ids(&desks);
    let id = |p: &PathBuf| ids.get(&key(p)).copied().filter(|id| *id != 0).unwrap_or_else(|| shell::file_id(p));
    let entries = found.into_iter().map(|p| (id(&p), p)).map(|(id, p)| (p, id));
    Some(Listing::new(entries.collect(), desks))
}

fn identify() {
    let ids = ids(&shell::desktops());
    if with(|a| a.cfg.clone().identify(&ids)) == Some(true) {
        change(|c| _ = c.identify(&ids));
    }
}

pub fn reconcile() {
    let Some(pins) = with(|a| a.cfg.fences.iter().flat_map(|f| f.tabs.iter().map(|t| (f.id, t.id, t.pins.clone()))).collect::<Vec<_>>())
    else {
        return;
    };
    if pins.iter().all(|p| p.2.is_empty()) {
        return MISSING.with_borrow_mut(Missing::clear);
    }
    if pins.iter().all(|(_, _, p)| p.iter().all(|p| p.path.exists())) {
        MISSING.with_borrow_mut(Missing::clear);
        return identify();
    }
    let Some(listing) = listing() else { return };
    let now = now_ms() as u64;
    let mut changed = vec![];
    MISSING.with_borrow_mut(|m| {
        m.prune(pins.iter().flat_map(|(_, _, p)| p));
        for (f, t, p) in &pins {
            let (next, held) = listing.follow(p, m, now, |p| p.exists());
            held.into_iter().for_each(rules::ignore);
            if &next != p {
                changed.push((*f, *t, next));
            }
        }
        if m.any() {
            keeper::after(GRACE_MS as u32 + 50);
        }
    });
    if changed.is_empty() {
        return;
    }
    change(|c| changed.into_iter().for_each(|(f, t, p)| c.repinned(f, t, p)));
    fence::reload_all();
}
