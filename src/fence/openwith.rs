use super::{fx, host, select};
use crate::{
    app::with,
    domain::motion::Kind,
    i18n::T,
    mail, report,
    shell::{self, assoc},
    win::*,
};
use std::{
    cell::RefCell,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    thread,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    Graphics::Gdi::{DeleteObject, HBITMAP},
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    UI::WindowsAndMessaging::{DeleteMenu, HMENU, MF_BYPOSITION, WM_APP},
};

pub(super) const WM_APPS: u32 = WM_APP + 1;
const APP: usize = 400;
const OTHER: usize = APP + assoc::MAX;

struct Open {
    ask: u64,
    list: HMENU,
    other: String,
    apps: Vec<assoc::App>,
    faces: Vec<HBITMAP>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn fill(list: HMENU, apps: Option<&[assoc::App]>, other: &str) -> Vec<HBITMAP> {
    while unsafe { DeleteMenu(list, 0, MF_BYPOSITION) }.is_ok() {}
    if apps.is_none() {
        grayed(list, "…");
    }
    let mut faces = vec![];
    for (i, app) in apps.into_iter().flatten().take(assoc::MAX).enumerate() {
        item(list, APP + i, &app.name, false);
        faces.extend(app.icon.as_ref().and_then(|p| decorate(list, APP + i, p)));
    }
    if apps.is_none_or(|a| !a.is_empty()) {
        separator(list);
    }
    item(list, OTHER, other, false);
    faces
}

pub(super) fn begin(h: HWND, p: &Path) -> LooseMenu {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let ask = NEXT.fetch_add(1, Ordering::Relaxed);
    let (list, other) = (menu(), with(|a| a.t(T::OtherApp).to_string()).unwrap_or_default());
    fill(list, None, &other);
    OPEN.set(Some(Open { ask, list, other, apps: vec![], faces: vec![] }));
    let (host, fence, p, px) = (host::for_menu(h).0 as isize, h.0 as isize, p.to_path_buf(), scale(h, 16));
    thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let apps = crate::perf::span("menu.apps", fence, || assoc::apps(&p, px));
        mail::post(HWND(host as _), WM_APPS, (ask, apps));
        if com {
            unsafe { CoUninitialize() };
        }
        crate::perf::flush();
    });
    LooseMenu::new(list)
}

pub(super) fn ready(owner: HWND, lp: LPARAM) {
    let Some((ask, apps)) = mail::take::<(u64, Vec<assoc::App>)>(lp) else { return };
    let list = OPEN.with_borrow_mut(|o| {
        let o = o.as_mut().filter(|o| o.ask == ask)?;
        o.faces = fill(o.list, Some(&apps), &o.other);
        o.apps = apps;
        Some(o.list)
    });
    if let Some(m) = list {
        crate::layered::menu::refresh(owner, m);
    }
}

pub(super) fn end() -> Vec<assoc::App> {
    let Some(o) = OPEN.take() else { return vec![] };
    o.faces.into_iter().for_each(|b| _ = unsafe { DeleteObject(b.into()) });
    o.apps
}

pub(super) fn handle(h: HWND, p: &Path, id: usize, apps: &[assoc::App]) -> bool {
    match id {
        OTHER => _ = shell::open_with(h, p),
        k if (APP..APP + apps.len()).contains(&k) => {
            let app = &apps[k - APP];
            if assoc::open(p, &app.id) {
                fx::start(h, [p.to_path_buf()], Kind::Launch);
                select::clear(h);
            } else {
                report::log(&format!("{} did not open {}", app.name, p.display()));
                shell::open_with(h, p);
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::DestroyMenu;

    #[test]
    fn the_open_with_list_waits_then_shows_the_apps_above_the_other_choice() {
        let list = menu();
        let read = || entries(list).into_iter().map(|e| (e.text, e.off, e.sep)).collect::<Vec<_>>();
        fill(list, None, "Other…");
        assert_eq!(read(), [("…".into(), true, false), (String::new(), true, true), ("Other…".into(), false, false)]);
        let icon = Some(bitmap::Pixels { w: 1, h: 1, px: vec![0xFF00_00FF] });
        let app = |n: &str, icon| assoc::App { id: n.into(), name: n.into(), icon };
        let faces = fill(list, Some(&[app("Tom & Jerry", icon), app("B", None)]), "Other…");
        assert_eq!(faces.len(), 1);
        assert_eq!(read().iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["Tom & Jerry", "B", "", "Other…"]);
        assert_eq!(entries(list).iter().map(|e| e.id).collect::<Vec<_>>(), [APP, APP + 1, 0, OTHER]);
        fill(list, Some(&[]), "Other…");
        assert_eq!(read(), [("Other…".into(), false, false)], "no app: only the Windows dialog is offered");
        faces.into_iter().for_each(|b| _ = unsafe { DeleteObject(b.into()) });
        unsafe { DestroyMenu(list).ok() };
    }
}
