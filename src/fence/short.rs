use super::{browse, edit, gaps, icon, keys, loader, media, moveto, native, openwith, press, select};
use crate::{
    app::{App, with},
    domain::{
        order::Gap,
        press::locked_verb,
        short::{Command, Entry, listable},
        system::Sys,
    },
    i18n::{self, T},
    layered::glyph as g,
    report, shell,
    shell::menu::OWN,
    win::*,
};
use std::path::{Path, PathBuf};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::HMENU};

const PIN: usize = 100;
const SPACE: usize = 200;
const LINE: usize = 201;
const UNFACE: usize = 202;
const MORE: usize = 300;

pub(super) fn on_item(h: HWND, t: &Path, at: (i32, i32)) {
    let picked = crate::perf::span("menu.focus", h.0 as isize, || select::focus(h, &t.to_path_buf()));
    match loader::gap(t) {
        true => gaps::menu_for(h, &select::gaps(h), at),
        false => show(h, &picked, at, false),
    }
}

pub(super) fn show(h: HWND, paths: &[PathBuf], at: (i32, i32), keyboard: bool) {
    let shift = !keyboard && key_down(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT);
    let light = with(|a| a.cfg.short.on).unwrap_or(false) && !shift;
    if !light || paths.is_empty() || paths.iter().any(|p| Sys::of(p).is_some()) {
        return native::show(h, paths, at, false);
    }
    let one = paths.first().filter(|_| paths.len() == 1);
    let folder = one.is_some_and(|p| p.is_dir());
    let locked = press::locked(h);
    let face = one.is_some_and(|p| with(|a| a.cfg.face(p).is_some()) == Some(true));
    let (gap_ok, films) = (gaps::allowed(h), paths.iter().all(|p| media::offered(p)));
    let (sub, mut targets) = moveto::submenu(h);
    let document = one.filter(|p| !folder && listable(&crate::store::name(p)));
    let list = document.filter(|_| with(|a| a.cfg.short.shows(Entry::OpenWith, locked)) == Some(true)).map(|p| openwith::begin(h, p));
    let mut faces = vec![];
    let Some((m, rtl, pins, moving)) = with(|a| {
        let s = a.cfg.short.clone();
        let able = |e: Entry| (e != Entry::Insert || gap_ok) && (e != Entry::Show || films);
        let fits = |e: Entry| s.shows(e, locked) && e.fits(paths.len(), folder) && able(e);
        let m = menu();
        let add = |a: &mut App, e: Entry, glyph: char| {
            if fits(e) {
                a.entry(m, e as usize + 1, i18n::entry(e), false, glyph);
            }
        };
        add(a, Entry::Open, g::OPEN);
        match &list {
            Some(list) => a.sub(m, T::OpenWith, list.get(), g::OPEN_WITH),
            None => add(a, Entry::OpenWith, g::OPEN_WITH),
        }
        add(a, Entry::Show, g::PICTURE);
        for (i, c) in s.pins.iter().enumerate().filter(|(_, c)| c.usable(locked)) {
            item(m, PIN + i, c.label(), false);
            faces.extend(crate::store::pins::icon(c).and_then(|p| decorate(m, PIN + i, &p)));
        }
        add(a, Entry::Location, g::folder());
        separator(m);
        add(a, Entry::Cut, g::CUT);
        add(a, Entry::Copy, g::COPY);
        add(a, Entry::Rename, g::RENAME);
        add(a, Entry::Delete, g::DELETE);
        let moving = fits(Entry::MoveTo);
        if moving {
            a.sub(m, T::MoveTo, sub.get(), g::folder());
        }
        separator(m);
        add(a, Entry::Icon, g::IMAGE);
        if face && fits(Entry::Icon) {
            item(m, UNFACE, a.t(T::RestoreIcon), false);
        }
        if fits(Entry::Insert) {
            gaps::sub(a, m, (SPACE, LINE));
        }
        add(a, Entry::Properties, g::INFO);
        separator(m);
        a.entry(m, MORE, T::MoreOptions, false, g::MORE);
        Some((m, a.rtl(), s.pins, moving))
    })
    .flatten() else {
        return;
    };
    if moving {
        sub.keep();
    }
    if let Some(list) = list {
        list.keep();
    }
    tidy(m);
    shell::menu::warm(&paths[0]);
    let (h, id) = super::menu::track(h, m, at, rtl);
    faces.into_iter().for_each(|b| _ = unsafe { windows::Win32::Graphics::Gdi::DeleteObject(b.into()) });
    let apps = openwith::end();
    let first = || paths.first().cloned();
    if one.is_some_and(|p| openwith::handle(h, p, id, &apps)) {
        return;
    }
    match id {
        0 => {}
        MORE => native::show(h, paths, at, true),
        SPACE => gaps::insert(h, Gap::Space, one.map(|p| p.as_path())),
        LINE => gaps::insert(h, Gap::Line, one.map(|p| p.as_path())),
        UNFACE => one.iter().for_each(|p| icon::restore(p)),
        k if (PIN..PIN + pins.len()).contains(&k) => run(h, paths, &pins[k - PIN], at),
        k if k >= OWN as usize && k - (OWN as usize) < targets.len() => {
            moveto::run(h, paths.to_vec(), targets.swap_remove(k - OWN as usize))
        }
        k => match Entry::ALL.get(k.wrapping_sub(1)) {
            Some(Entry::Open) => open(h, paths),
            Some(Entry::OpenWith) => first().iter().for_each(|p| _ = shell::open_with(h, p)),
            Some(Entry::Show) => media::present(paths.to_vec()),
            Some(Entry::Location) => first().iter().for_each(|p| shell::locate(p)),
            Some(Entry::Cut) => keys::copy(paths, true),
            Some(Entry::Copy) => keys::copy(paths, false),
            Some(Entry::Rename) => first().iter().for_each(|p| edit::item(h, p)),
            Some(Entry::Delete) => keys::delete(h, paths, key_down(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT)),
            Some(Entry::Icon) => first().iter().for_each(|p| icon::pick(h, p)),
            Some(Entry::Properties) => _ = shell::properties(paths),
            _ => {}
        },
    }
}

fn tidy(m: HMENU) {
    use windows::Win32::UI::WindowsAndMessaging::{DeleteMenu, GetMenuItemCount, GetMenuItemID, MF_BYPOSITION};
    let separator = |pos: i32| unsafe { GetMenuItemID(m, pos) } == 0;
    for pos in (0..unsafe { GetMenuItemCount(Some(m)) }).rev() {
        let last = pos == unsafe { GetMenuItemCount(Some(m)) } - 1;
        if separator(pos) && (pos == 0 || last || separator(pos - 1)) {
            let _ = unsafe { DeleteMenu(m, pos as u32, MF_BYPOSITION) };
        }
    }
}

fn open(h: HWND, paths: &[PathBuf]) {
    match paths {
        [one] => browse::open(h, one, false),
        _ => {
            paths.iter().for_each(|p| shell::open(p));
            super::fx::start(h, paths.to_vec(), crate::domain::motion::Kind::Launch);
            select::clear(h);
        }
    }
}

fn run(h: HWND, paths: &[PathBuf], c: &Command, at: (i32, i32)) {
    let Some(native) = shell::menu::build(paths, true) else { return };
    let Some(id) = native.find(c) else { return report::tell(T::PinMissing, c.label()) };
    if crate::store::pins::icon(c).is_none() {
        super::native::keep_face(c, native.face(id));
    }
    let verb = native.verb(id);
    match verb.to_ascii_lowercase().as_str() {
        v if press::locked(h) && locked_verb(v) => {}
        "rename" => paths.first().iter().for_each(|p| edit::item(h, p)),
        _ => super::native::run_verb(&native, id, h, at, paths),
    }
}
