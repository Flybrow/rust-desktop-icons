use super::{BORDER, PEEK, anim, flagged, layout, read, render, update, view};
use crate::domain::side::Side;
use crate::win::{cursor_pos, scale, window_rect};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::PtInRect,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(super) fn enter(h: HWND) {
    if view(h, |v| !std::mem::replace(&mut v.inside, true)) == Some(true) {
        anim::start(h);
        bar_hover(h);
        if !anim::animating(h) {
            super::items::warm(h);
        }
        unsafe { SetTimer(Some(h), PEEK, 200, None) };
    }
}

fn bar_hover(h: HWND) {
    let paints = read(h, |f| (f.look.bar_hover && !f.rolled) || f.active().portal.is_some()) == Some(true) || super::media::page(h);
    let private = crate::app::with(|a| a.cfg.privacy.hover_paints()) == Some(true);
    if paints || private {
        super::render(h);
    }
}

pub(super) fn keep_open(h: HWND, f: impl FnOnce()) {
    flagged(h, |v| &mut v.busy, f);
}

fn pulled(v: &mut crate::app::View) -> bool {
    v.drag.is_some() || v.band.is_some() || v.gap_drag.is_some() || v.resize.is_some()
}

pub(super) fn check(h: HWND) {
    let (x, y) = cursor_pos();
    let on = crate::win::root_at((x, y));
    let inside = unsafe { PtInRect(&window_rect(h), POINT { x, y }) }.as_bool() && (on == h || super::media::engine_at(h, on));
    if inside && super::media::veiled(h) {
        reveal(h, super::cursor(h));
    }
    let held = |v: &mut crate::app::View| pulled(v) || v.edit.is_some() || v.note.is_some() || v.busy;
    if inside || view(h, held) != Some(false) {
        return;
    }
    let _ = unsafe { KillTimer(Some(h), PEEK) };
    super::press::cancel(h);
    let revealed = crate::app::with(|a| a.cfg.privacy.hover_paints()) == Some(true);
    let _ = unsafe { KillTimer(Some(h), REVEAL) };
    let plain = !anim::cached(h);
    let ((shown, out), reach) = view(h, |v| {
        (v.inside, v.hold, v.bar_tab, v.labels, v.arm) = (false, false, None, None, false);
        if revealed || plain {
            v.frame = None;
        }
        ((std::mem::take(&mut v.reveal), std::mem::take(&mut v.out)), std::mem::take(&mut v.reach))
    })
    .unwrap_or_default();
    if shown && out {
        anim::start(h);
        return layout::apply(h);
    }
    anim::start(h);
    let grown = reach > 0
        && super::fence_of(h).is_some_and(|f| {
            let r = window_rect(h);
            layout::size(h, &f) != (r.right - r.left, r.bottom - r.top)
        });
    if grown && !anim::animating(h) {
        return layout::apply(h);
    }
    bar_hover(h);
    if shown {
        render(h);
    }
}

pub(super) const REVEAL: usize = 11;
const REVEAL_MS: u32 = 250;

fn edge(h: HWND, p: (i32, i32)) -> Option<(bool, bool)> {
    if !layout::borderless(h) || super::media::decked(h) || view(h, |v| v.edit.is_some()) != Some(false) {
        return None;
    }
    let full = crate::domain::side::Geo { bar: layout::bar(h), ..layout::geo_now(h) };
    let (y, border) = (full.canonical(p).1.1, scale(h, BORDER));
    let (shown, out) = view(h, |v| (v.reveal, v.out))?;
    Some((y < border, shown && if out { y < full.bar + border } else { full.along_bar(p).is_some() }))
}

pub(super) fn reveal(h: HWND, p: (i32, i32)) {
    let Some((touch, keep)) = edge(h, p) else { return };
    match view(h, |v| v.reveal) {
        Some(true) if !keep => show(h, false),
        Some(false) if touch && view(h, |v| !std::mem::replace(&mut v.arm, true)) == Some(true) => unsafe {
            SetTimer(Some(h), REVEAL, REVEAL_MS, None);
        },
        _ => {}
    }
}

pub(super) fn armed(h: HWND) {
    let _ = unsafe { KillTimer(Some(h), REVEAL) };
    if view(h, |v| std::mem::take(&mut v.arm) && !pulled(v)) != Some(true) {
        return;
    }
    let (x, y) = cursor_pos();
    let inside = unsafe { PtInRect(&window_rect(h), POINT { x, y }) }.as_bool();
    if inside && view(h, |v| v.reveal) == Some(false) && edge(h, super::cursor(h)).is_some_and(|(touch, _)| touch) {
        show(h, true);
    }
}

fn show(h: HWND, on: bool) {
    let r = window_rect(h);
    let rest = (r.left, r.top, r.right, r.bottom);
    let w = crate::win::work_area(&r);
    let room = on && layout::side(h).room(rest, layout::bar(h), (w.left, w.top, w.right, w.bottom));
    let was = view(h, |v| {
        let was = v.reveal && v.out;
        (v.reveal, v.out) = (on, room);
        was
    });
    if was == Some(true) || room { layout::apply(h) } else { render(h) }
}

pub(super) fn toggle(h: HWND) {
    let up = super::fence_of(h).filter(|f| f.rolled && layout::side(h) == Side::Bottom);
    let top = up.map(|f| layout::origin(h, &f, layout::open_size(h, &f)).1);
    view(h, |v| {
        v.hold = v.inside;
        if top.is_some() {
            (v.side, v.frame) = (Side::Top, None);
        }
    });
    update(h, |f| {
        f.rolled ^= true;
        f.y = top.unwrap_or(f.y);
    });
    anim::start(h);
}
