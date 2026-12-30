use super::{
    fade, layout, read, render,
    shot::{How, Shot},
    view,
};
use crate::{
    app::with,
    domain::{Fence, media::Fill, motions::Motion, side::Side},
    mail,
};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(super) const WM_BACK: u32 = super::media::WM_SHOWN + 1;
pub(super) const BACK: usize = 13;
const RETRY_MS: u32 = 60_000;

type Size = (i32, i32);
type Wanted = (PathBuf, Size);

#[derive(Default)]
pub struct Backdrop {
    shot: Option<Rc<Shot>>,
    asked: Option<Wanted>,
    sizes: Vec<(u64, Size)>,
}

pub(super) struct Back {
    pub shot: Rc<Shot>,
    pub room: Size,
    pub at: (i32, i32),
}

struct Got(Wanted, Option<Shot>);

impl Backdrop {
    fn room(&self) -> Size {
        self.sizes.iter().fold((0, 0), |a, (_, s)| (a.0.max(s.0), a.1.max(s.1)))
    }

    fn seen(&mut self, tab: u64, size: Size) -> Size {
        self.sizes.retain(|(t, s)| *t != tab && s.0 == size.0);
        self.sizes.push((tab, size));
        self.room()
    }

    fn holds(&self, (path, (w, h)): &Wanted) -> bool {
        self.shot.as_ref().is_some_and(|s| Path::new(&s.key) == path && s.fits((0, 0, *w, *h)))
    }
}

fn wanted(f: &Fence) -> Option<&PathBuf> {
    f.look.picture.as_ref().filter(|_| f.active().media.is_none())
}

pub(super) fn shown(h: HWND, f: &Fence, at: (i32, i32), opened: Size) -> Option<Back> {
    let path = wanted(f)?;
    let (x, y, w, ht) = layout::area(h, f, opened);
    let side = layout::side(h);
    let (x0, y0, x1, y1) = side.strip((x, y, x + w, y + ht), layout::outside(h));
    let size = (x1 - x0, y1 - y0);
    view(h, |v| {
        let room = v.back.seen(f.active().id, size);
        let shot = v.back.shot.clone().filter(|s| Path::new(&s.key) == path)?;
        let dx = if side == Side::Right { room.0 - size.0 } else { 0 };
        let dy = if side == Side::Bottom { room.1 - size.1 } else { 0 };
        Some(Back { shot, room, at: (at.0 - x0 + dx, at.1 - y0 + dy) })
    })
    .flatten()
}

pub(super) fn settle(h: HWND) {
    let Some((path, none)) = read(h, |f| (wanted(f).cloned(), f.look.picture.is_none())) else { return };
    let ask = view(h, |v| {
        if none {
            v.back = Backdrop::default();
        }
        let wanted = (path?, v.back.room());
        let known = v.drag.is_some() || v.back.asked.as_ref() == Some(&wanted) || v.back.holds(&wanted);
        (!known).then(|| v.back.asked.insert(wanted).clone())
    });
    if let Some(wanted) = ask.flatten() {
        mail::work(h, WM_BACK, move || {
            let shot = Shot::take(&wanted.0, How { fill: Fill::Cover, framed: false }, wanted.1);
            Some(Got(wanted, shot))
        });
    }
}

pub(super) fn receive(h: HWND, lp: LPARAM) {
    let Some(Got(wanted, shot)) = mail::take::<Got>(lp) else { return };
    if view(h, |v| v.back.asked.as_ref() == Some(&wanted)) != Some(true) {
        return;
    }
    if shot.is_none() {
        unsafe { SetTimer(Some(h), BACK, RETRY_MS, None) };
    }
    let picked = view(h, |v| v.back.shot.as_ref().is_none_or(|s| Path::new(&s.key) != wanted.0)) == Some(true);
    let from = if picked && with(|a| a.panel.is_some()) == Some(true) { fade::still(h, Motion::Photos) } else { None };
    view(h, |v| (v.back.shot, v.frame) = (shot.map(Rc::new), None));
    match from {
        Some(from) => fade::begin(h, from, fade::SOON),
        None => render(h),
    }
}

pub(super) fn due(h: HWND) {
    let _ = unsafe { KillTimer(Some(h), BACK) };
    if view(h, |v| v.back.shot.is_none() && v.back.asked.take().is_some()) == Some(true) {
        settle(h);
    }
}

pub(super) fn discard(h: HWND) {
    mail::drain::<Got>(h, WM_BACK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_place_while_the_tabs_of_a_fence_change_its_height() {
        let mut b = Backdrop::default();
        assert_eq!((b.seen(1, (300, 200)), b.seen(2, (300, 500)), b.seen(1, (300, 200))), ((300, 200), (300, 500), (300, 500)));
        assert_eq!(b.seen(2, (300, 120)), (300, 200), "a tab that lost its icons counts for what is left");
        assert_eq!(b.seen(1, (340, 200)), (340, 200), "a fence made wider starts over");
    }
}
