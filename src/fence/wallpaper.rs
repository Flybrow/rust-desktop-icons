use super::{fence_of, hwnds, layout, view};
use crate::{
    app::screens,
    domain::{Fence, color, media::border::Border, wallpaper::past_edges},
    layered::Dib,
    render::frost::{self, Frost, MARGIN},
    shell::wallpaper::live,
};
use std::rc::Rc;
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{PaintDesktop, SetWindowOrgEx},
};

type Rect = (i32, i32, i32, i32);
const PANE: (u32, u8) = (0x20_2020, 40);
pub(super) type Glass = (Rc<Frost>, (i32, i32));

fn capture((x, y, w, h): Rect) -> Option<Dib> {
    crate::shell::wallpaper::follow();
    live::watch();
    let (w, h) = (w.max(1), h.max(1));
    let mut dib = Dib::painted((w, h), |dc| unsafe {
        let _ = SetWindowOrgEx(dc, x, y, Some(&mut POINT::default()));
        let _ = PaintDesktop(dc);
        true
    })?;
    crate::shell::wallpaper::beyond_primary(dib.px(), (x, y, w, h));
    live::paint(dib.px(), (x, y, w, h));
    past_edges(dib.px(), (x, y, x + w, y + h), &screens::rects());
    Some(dib)
}

fn sample(rect: Rect) -> Option<u32> {
    let mut dib = capture(rect)?;
    let px: Vec<u32> = dib.px().iter().step_by(7).copied().collect();
    color::average(&px)
}

fn spot(h: HWND, f: &Fence) -> Rect {
    layout::rest(h, f)
}

fn color(h: HWND, f: &Fence) -> Option<u32> {
    if !f.look.wallpaper {
        return None;
    }
    let key = spot(h, f);
    if let Some((_, c)) = view(h, |v| v.wall).flatten().filter(|(k, _)| *k == key) {
        return Some(c);
    }
    let c = color::from_wallpaper(sample(key)?);
    view(h, |v| (v.wall, v.lit) = (Some((key, c)), live::shot()));
    Some(c)
}

pub(super) fn styled(h: HWND, f: &Fence) -> Option<Fence> {
    let c = color(h, f)?;
    let mut f = f.clone();
    f.look.color = c;
    Some(f)
}

fn pane(f: &Fence) -> Option<(u32, u8)> {
    let framed = f.active().media.as_ref().is_some_and(|m| m.border == Border::Glass);
    let own = || (f.look.color, frost::strength(f.look.alpha, color::ink(f.look.color) == 0));
    f.look.glass.then(own).or(framed.then_some(PANE))
}

pub(super) fn frost(h: HWND, f: &Fence, at: (i32, i32), opened: (i32, i32)) -> Option<Glass> {
    let look = pane(f)?;
    let rect = layout::area(h, f, opened);
    let hit = view(h, |v| {
        let sizing = v.drag.is_some();
        v.frost.as_ref().filter(|(l, r, _)| *l == look && (*r == rect || sizing)).map(|(_, r, m)| (m.clone(), *r))
    });
    let (m, (x, y, ..)) = match hit.flatten() {
        Some(c) => c,
        None => {
            let (x, y, w, ht) = rect;
            let mut wall = capture((x - MARGIN, y - MARGIN, w + 2 * MARGIN, ht + 2 * MARGIN))?;
            let m = Rc::new(frost::build(wall.px(), (w, ht), look.0, look.1));
            view(h, |v| (v.frost, v.lit) = (Some((look, rect, m.clone())), live::shot()));
            (m, rect)
        }
    };
    Some((m, (at.0 - x, at.1 - y)))
}

pub(super) fn behind(f: &Fence) -> bool {
    f.look.wallpaper || pane(f).is_some()
}

pub(super) fn moved(h: HWND) {
    let Some(f) = fence_of(h).filter(behind) else { return };
    let (rect, at) = (layout::area(h, &f, layout::open_size(h, &f)), spot(h, &f));
    let stale = view(h, |v| {
        let glass = pane(&f).is_some() && v.frost.as_ref().is_none_or(|c| c.1 != rect);
        glass || (f.look.wallpaper && v.wall.is_none_or(|w| w.0 != at))
    });
    if stale == Some(true) {
        super::render(h);
    }
}

pub fn changed() {
    crate::shell::wallpaper::forget();
    redraw();
}

pub fn redraw() {
    for h in hwnds() {
        view(h, |v| (v.wall, v.frost) = (None, None));
        if fence_of(h).is_some_and(|f| behind(&f)) {
            super::render(h);
        }
    }
}
