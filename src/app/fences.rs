use super::{App, View, with};
use crate::{
    domain::{Fence, layouts::Around, media::Media},
    fence,
    i18n::T,
    report, shell, store,
    win::*,
};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

impl App {
    fn admit(&mut self, v: View) -> bool {
        let wanted = self.cfg.fence(v.id).is_some() && self.views.iter().all(|w| w.id != v.id);
        if wanted {
            self.views.push(v);
        }
        wanted
    }

    pub fn release(&mut self, fence: u64) -> Option<HWND> {
        let i = self.views.iter().position(|v| v.id == fence)?;
        Some(self.views.remove(i).hwnd)
    }
}

pub fn tidy(sound: bool) {
    let desks = shell::desktops().into_iter().filter(|_| crate::keep::live());
    let local = |p: &std::path::PathBuf| !shell::remote(&p.to_string_lossy());
    let portals = with(|a| {
        a.cfg.fences.iter().flat_map(|f| &f.tabs).filter(|t| t.portal.is_some()).map(store::tab_dir).filter(local).collect::<Vec<_>>()
    });
    let dirs: Vec<_> = store::tab_dirs().unwrap_or_default().into_iter().chain(desks).chain(portals.unwrap_or_default()).collect();
    for p in store::drop_parts(&dirs) {
        report::log(&format!("interrupted copy removed: {}", p.display()));
    }
    if sound {
        store::pins::prune(&with(|a| a.cfg.short.pins.clone()).unwrap_or_default());
        with(|a| store::prune_stills(&a.cfg));
        if with(|a| a.cfg.medias().any(Media::paged)) == Some(false) {
            crate::player::forget_web();
        }
    }
}

pub fn recover() -> bool {
    let dirs = store::filled_dirs();
    let w = work_area_at((0, 0));
    let at = (w.left + sys_scale(40), w.top + sys_scale(40));
    let found = with(|a| {
        let title = a.t(T::Recovered).to_string();
        a.cfg.recover(&dirs, &title, at).inspect(|_| a.save())
    });
    let Some(Some(id)) = found else { return false };
    report::log(&format!("orphan fence folders recovered into fence {id}"));
    super::check_save();
    true
}

pub fn duplicate(id: u64) {
    crate::visibility::end_peek();
    let Some((from, bar, margin)) = fence::around(id) else { return };
    let (area, others) = (sides(work_area(&from)), fence::footprints().into_iter().map(sides).collect::<Vec<_>>());
    let at = Around { area, from: sides(from), others: &others, gap: margin, bar, margin };
    let Some(f) = super::edit(|a| a.cfg.duplicate(id, &at, &crate::store::dir_ids())).flatten() else {
        return;
    };
    let errors = open(&f);
    crate::visibility::desks::sync();
    report::failures(T::ErrSave, &errors);
}

pub fn close(h: HWND) {
    unsafe { DestroyWindow(h).ok() };
}

pub(super) fn open(f: &Fence) -> Vec<String> {
    let dirs: Vec<_> = f.tabs.iter().filter(|t| t.files()).map(store::tab_dir).collect();
    let errors = store::ensure(&dirs);
    let Some(h) = fence::create(f) else {
        report::alert(T::ErrFenceWindow, &f.active().title);
        return errors;
    };
    if with(|a| a.admit(View::new(h, f))) != Some(true) {
        close(h);
        return errors;
    }
    if f.away.is_some() {
        fence::raise(h, true);
    }
    fence::bind(h);
    errors
}

pub fn rebuild() {
    crate::visibility::reveal();
    reopen();
}

pub fn reopen() {
    crate::visibility::end_peek();
    crate::fence::finish_notes();
    crate::fence::commit_edits();
    let at = front();
    let Some((old, fences)) = with(|a| (std::mem::take(&mut a.views), a.cfg.fences.clone())) else {
        return;
    };
    let held = old.iter().find(|v| v.hwnd == at).map(|v| v.id);
    old.into_iter().for_each(|v| close(v.hwnd));
    let errors: Vec<String> = fences.iter().flat_map(open).collect();
    crate::fence::bind_owner();
    crate::lasso::sync();
    crate::visibility::desks::sync();
    crate::visibility::rehide();
    held.and_then(fence::window).filter(|h| visible(*h)).into_iter().for_each(activate);
    report::failures(T::ErrSave, &errors);
}

#[cfg(test)]
#[test]
fn a_fence_never_has_two_windows() {
    use crate::domain::{Config, Look};
    let f = |id| Fence::new(id, "A", (0, 0, 300, 200), Look::default());
    let at = |h: isize| HWND(h as _);
    let mut a = App::new(Config { fences: vec![f(1), f(2)], ..Config::default() }, 0);
    let mut shown = |id, h| a.admit(View::new(at(h), &f(id)));
    assert!(shown(1, 10) && shown(2, 20));
    assert!(!shown(1, 11), "opened again while it was opening");
    assert!(!shown(3, 30), "deleted while it was opening");
    assert_eq!((a.release(1), a.release(1)), (Some(at(10)), None));
    assert_eq!(a.views.iter().map(|v| v.hwnd).collect::<Vec<_>>(), [at(20)]);
}
