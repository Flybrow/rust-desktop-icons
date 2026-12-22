use super::{pin_of, soon};
use crate::{
    app::{change, with},
    domain::{
        Tab,
        pins::{Pin, key},
    },
    rules, shell, store,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
use windows::Win32::Foundation::HWND;

fn commit(fence: u64, tab: u64, paths: Vec<PathBuf>) {
    paths.iter().cloned().for_each(rules::ignore);
    let pins: Vec<Pin> = paths.into_iter().map(pin_of).collect();
    change(|c| c.pin(fence, tab, pins));
    soon();
}

pub fn stays(p: &Path, pinned: &HashSet<String>) -> bool {
    shell::on_desktop(p).is_some() || pinned.contains(&key(p))
}

pub fn place(paths: &[PathBuf], fence: u64, tab: u64) -> Vec<String> {
    let Some(desk) = shell::desktop() else { return vec!["Desktop".into()] };
    let pinned = with(|a| a.cfg.pin_keys()).unwrap_or_default();
    let (mut done, mut errors) = (vec![], vec![]);
    for p in paths {
        let result = if stays(p, &pinned) {
            Ok(p.clone())
        } else if store::in_fences(p) {
            store::move_into(p, &desk).map_err(|e| e.to_string())
        } else {
            shell::bring_into(p, &desk).map_err(|e| e.to_string())
        };
        match result {
            Ok(dst) => done.push(dst),
            Err(e) => errors.push(format!("{} ({e})", store::name(p))),
        }
    }
    commit(fence, tab, done);
    errors
}

fn freed(paths: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
    let Some(desk) = shell::desktop() else { return (vec![], vec!["Desktop".into()]) };
    let (mut out, mut left, mut errors) = (vec![], vec![], vec![]);
    for p in paths.iter().filter(|p| crate::domain::system::Sys::of(p).is_none()) {
        match if shell::on_desktop(p).is_some() { Ok(p.clone()) } else { store::move_into(p, &desk).map_err(|e| e.to_string()) } {
            Ok(d) => {
                left.push(p.clone());
                out.push(d);
            }
            Err(e) => errors.push(format!("{} ({e})", store::name(p))),
        }
    }
    out.iter().cloned().for_each(rules::ignore);
    change(|c| {
        c.unpin(&left);
        c.unpin(&out);
    });
    (out, errors)
}

pub fn bring_back(tabs: &[Tab]) -> Vec<String> {
    let astray = |p: &PathBuf| shell::on_desktop(p).is_none() && p.exists();
    let pins: Vec<PathBuf> = tabs.iter().flat_map(|t| &t.pins).map(|p| p.path.clone()).filter(astray).collect();
    if pins.is_empty() {
        return vec![];
    }
    let (out, errors) = freed(&pins);
    rules::uncover_soon(out);
    errors
}

pub fn release(paths: &[PathBuf], at: (i32, i32)) -> (Vec<PathBuf>, Vec<String>) {
    let (out, errors) = freed(paths);
    if super::on() {
        super::show_at(out.clone(), at);
    }
    (out, errors)
}

pub fn paste(h: HWND, files: &[PathBuf], cut: bool, fence: u64, tab: u64) -> (bool, bool, Vec<String>) {
    let Some(desk) = shell::desktop() else { return (false, false, vec!["Desktop".into()]) };
    let (drives, files): (Vec<PathBuf>, Vec<PathBuf>) = files.iter().cloned().partition(|p| p.file_name().is_none());
    let pinned = with(|a| a.cfg.pin_keys()).unwrap_or_default();
    let (mut local, other): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|p| cut && stays(p, &pinned));
    let (linked, errors) = shell::bring_all(&drives, &desk);
    local.extend(linked);
    let here = !local.is_empty();
    if here {
        commit(fence, tab, local);
    }
    if other.is_empty() {
        return (errors.is_empty(), here, errors);
    }
    let mut dests: Vec<PathBuf> = vec![];
    for p in &other {
        let name = p.file_name().unwrap_or_default();
        let dst = store::unique_by(&desk, name, |d| d.exists() || dests.iter().any(|x| x == d));
        dests.push(dst);
    }
    rules::held(|| {
        let ok = shell::transfer_to(h, &other, &dests, cut);
        let arrived: Vec<PathBuf> = dests.into_iter().filter(|d| d.exists()).collect();
        let any = here || !arrived.is_empty();
        commit(fence, tab, arrived);
        (ok, any, errors)
    })
}

#[cfg(test)]
#[test]
fn a_pinned_file_outside_the_desktop_is_placed_without_moving() {
    let (old, other) = (PathBuf::from(r"D:\Old Desktop\a.txt"), PathBuf::from(r"D:\Old Desktop\b.txt"));
    let pinned = HashSet::from([key(&old)]);
    assert!(stays(&old, &pinned) && !stays(&other, &pinned));
    assert!(shell::desktop().is_none_or(|d| stays(&d.join("any.txt"), &pinned)));
}
