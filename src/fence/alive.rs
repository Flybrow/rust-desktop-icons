use super::{anim, fade, fence_of, hwnds, layout, media, pacer, render, view, wallpaper};
use crate::{
    domain::{Fence, live::SLOW_MS, motions::Motion},
    shell::wallpaper::Shot,
    win::mouse_held,
};
use std::rc::Rc;
use windows::Win32::Foundation::HWND;

pub enum Eye {
    None,
    Away,
    Busy,
    Open { fast: bool },
}

fn slow(h: HWND, f: &Fence) -> bool {
    !f.look.glass || f.active().media.is_some() || view(h, |v| v.unroll < 1.) == Some(true)
}

fn all() -> impl Iterator<Item = (HWND, Fence)> {
    hwnds().into_iter().filter_map(|h| Some((h, fence_of(h).filter(wallpaper::behind)?)))
}

pub fn eye() -> Eye {
    let all: Vec<_> = all().collect();
    if all.is_empty() {
        return Eye::None;
    }
    crate::shell::dark::watch();
    if pacer::busy() || mouse_held() {
        return Eye::Busy;
    }
    let mut seen = all.iter().filter(|(h, _)| media::uncovered(*h) > 0).peekable();
    if seen.peek().is_none() { Eye::Away } else { Eye::Open { fast: seen.any(|(h, f)| !slow(*h, f)) } }
}

fn resting(h: HWND) -> bool {
    let free = view(h, |v| !v.inside && !v.busy && v.drag.is_none() && v.edit.is_none() && v.note.is_none());
    free == Some(true) && !anim::animating(h) && !fade::running(h) && media::uncovered(h) > 0
}

fn relit(h: HWND, f: &Fence, new: &Rc<Shot>) -> bool {
    let slow = slow(h, f);
    let area = if f.look.glass { layout::area(h, f, layout::open_size(h, f)) } else { layout::rest(h, f) };
    let same = view(h, |v| v.lit.clone())
        .flatten()
        .is_some_and(|old| Rc::ptr_eq(&old, new) || slow && new.born - old.born < SLOW_MS as f64 || !new.differs(&old, area));
    if same {
        return false;
    }
    let from = if f.active().media.is_none() { fade::still(h, Motion::Live) } else { None };
    view(h, |v| (v.wall, v.frost, v.frame, v.lit) = (None, None, None, Some(new.clone())));
    match from {
        Some(from) => fade::melt(h, from),
        None => render(h),
    }
    true
}

pub fn relight(new: &Rc<Shot>) -> bool {
    let free: Vec<_> = all().filter(|(h, _)| resting(*h)).collect();
    free.iter().fold(false, |any, (h, f)| relit(*h, f, new) || any)
}
