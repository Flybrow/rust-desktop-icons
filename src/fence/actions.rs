use super::{fence_of, view};
use crate::{i18n::T, keep, report, rules, shell, store};
use std::path::Path;
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

pub fn evacuate(dir: &Path) -> Vec<String> {
    let Some(desk) = shell::desktop() else { return vec![String::from("Desktop")] };
    let (moved, errors) = store::evacuate(dir, &desk);
    moved.into_iter().for_each(|(_, p)| rules::brought_back(p));
    errors
}

fn ask(f: &crate::domain::Fence) -> Option<T> {
    if f.tabs.iter().any(|t| t.files()) {
        return Some(T::ConfirmDelete);
    }
    f.tabs.iter().any(|t| t.note.as_ref().is_some_and(|n| !n.is_empty())).then_some(T::ConfirmDeleteNote)
}

#[cfg(test)]
#[test]
fn a_fence_is_deleted_with_the_question_that_fits_what_it_holds() {
    use crate::domain::{Fence, Look, Tab};
    let with = |tabs: Vec<Tab>| ask(&Fence { tabs, ..Fence::new(1, "A", (0, 0, 300, 200), Look::default()) });
    let portal = || Tab { portal: Some("C:/x".into()), ..Tab::default() };
    let note = |t: &str| Tab { note: Some(t.into()), ..Tab::default() };
    assert!(with(vec![portal()]).is_none(), "no file moves to the desktop, the folder stays where it is");
    assert!(with(vec![portal(), note("")]).is_none());
    assert!(matches!(with(vec![portal(), note("milk")]), Some(T::ConfirmDeleteNote)));
    assert!(matches!(with(vec![portal(), Tab::default()]), Some(T::ConfirmDelete)));
}

pub(super) fn empty(h: HWND, tabs: &[crate::domain::Tab]) -> bool {
    view(h, |v| v.watches.clear());
    let dirs: Vec<_> = tabs.iter().filter(|t| t.files()).map(store::tab_dir).collect();
    let mut errors: Vec<String> = dirs.iter().flat_map(|d| evacuate(d)).chain(keep::bring_back(tabs)).collect();
    if !errors.is_empty() {
        errors.extend(store::ensure(&dirs));
        report::failures(T::ErrDelete, &errors);
        super::bind(h);
    }
    errors.is_empty()
}

pub(super) fn delete(h: HWND) {
    let Some((id, ask)) = super::read(h, |f| (f.id, ask(f))) else { return };
    if ask.is_some_and(|q| !crate::report::confirm(h, q)) {
        return;
    }
    let Some((h, f)) = super::window(id).and_then(|h| Some((h, fence_of(h)?))) else { return };
    if !empty(h, &f.tabs) {
        return;
    }
    crate::app::edit(|a| {
        a.views.retain(|v| v.hwnd != h);
        a.cfg.remove_fence(f.id);
    });
    keep::soon();
    super::system::released(&f.tabs);
    unsafe { DestroyWindow(h).ok() };
    super::sync_live();
    crate::settings::refresh();
}
