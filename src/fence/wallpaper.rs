use super::{fence_of, hwnds, layout, pacer, view};
use crate::{
    domain::{Fence, color},
    layered::Dib,
    render::frost::{self, Frost, MARGIN},
    shell::desktop::capture_rect,
};
use std::rc::Rc;
use windows::Win32::Foundation::HWND;

type Rect = (i32, i32, i32, i32);
pub(super) type Glass = (Rc<Frost>, (i32, i32));

fn capture(rect: Rect) -> Option<Dib> {
    capture_rect(rect)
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
    view(h, |v| v.wall = Some((key, c)));
    Some(c)
}

pub(super) fn styled(h: HWND, f: &Fence) -> Option<Fence> {
    let c = color(h, f)?;
    let mut f = f.clone();
    f.look.color = c;
    Some(f)
}

pub(super) fn frost(h: HWND, f: &Fence, at: (i32, i32), opened: (i32, i32)) -> Option<Glass> {
    if !f.look.glass {
        return None;
    }
    let rect = (at.0, at.1, opened.0, opened.1);
    let hit = view(h, |v| v.frost.as_ref().filter(|(_, r, _)| *r == rect).map(|(_, r, m)| (m.clone(), *r)));
    let m = match hit.flatten() {
        Some((m, _)) => m,
        None => {
            let (x, y, w, ht) = rect;
            let mut wall = capture((x - MARGIN, y - MARGIN, w + 2 * MARGIN, ht + 2 * MARGIN))?;
            let tint = color::average(&wall.px().iter().step_by(17).copied().collect::<Vec<_>>())
                .map(color::from_wallpaper)
                .unwrap_or(f.look.color);
            let strength = frost::strength(f.look.alpha, color::ink(tint) == 0);
            let m = Rc::new(frost::build(wall.px(), (w, ht), tint, strength));
            view(h, |v| v.frost = Some(((tint, f.look.alpha), rect, m.clone())));
            m
        }
    };
    Some((m, (0, 0)))
}

fn behind(f: &Fence) -> bool {
    f.look.wallpaper || f.look.glass
}

pub(super) fn live_on(h: HWND) -> bool {
    fence_of(h).is_some_and(|f| behind(&f))
}

fn sig(h: HWND, f: &Fence) -> Option<u64> {
    let rect = if f.look.glass {
        let open = layout::open_size(h, f);
        let at = layout::spot_now(h, f, open);
        (at.0 - MARGIN, at.1 - MARGIN, open.0 + 2 * MARGIN, open.1 + 2 * MARGIN)
    } else {
        spot(h, f)
    };
    let mut dib = capture(rect)?;
    Some(hash(dib.px()) ^ crate::shell::desktop::stamp().rotate_left(17) ^ (rect.0 as u64) << 32 ^ rect.1 as u32 as u64)
}

fn hash(px: &[u32]) -> u64 {
    px.iter().step_by(8).fold(0xcbf2_9ce4_8422_2325, |h, p| h.wrapping_mul(0x100_0000_01b3) ^ u64::from(*p))
}

pub(super) fn moved(h: HWND) {
    let Some(f) = fence_of(h).filter(behind) else { return };
    let opened = layout::open_size(h, &f);
    let p = layout::spot_now(h, &f, opened);
    let (rect, at) = ((p.0, p.1, opened.0, opened.1), spot(h, &f));
    let stale = view(h, |v| {
        let glass = f.look.glass && v.frost.as_ref().is_none_or(|c| c.1 != rect);
        glass || (f.look.wallpaper && v.wall.is_none_or(|w| w.0 != at))
    });
    if stale == Some(true) {
        view(h, |v| v.wall_sig = None);
        super::render(h);
    }
}

pub(super) fn tick(h: HWND) {
    let Some(f) = fence_of(h).filter(behind) else { return };
    pacer::join(h);
    let Some(next) = sig(h, &f) else { return };
    let same = view(h, |v| v.wall_sig == Some(next)).unwrap_or(false);
    if same {
        return;
    }
    view(h, |v| {
        v.wall_sig = Some(next);
        v.frost = None;
        v.wall = None;
        v.frame = None;
    });
    if super::anim::animating(h) {
        view(h, |v| v.stale = true);
    } else {
        super::render(h);
    }
}

pub fn changed() {
    crate::shell::wallpaper::forget();
    redraw();
}

pub fn redraw() {
    for h in hwnds() {
        view(h, |v| (v.wall, v.frost, v.wall_sig) = (None, None, None));
        if fence_of(h).is_some_and(|f| behind(&f)) {
            super::render(h);
        }
    }
}

pub fn sync_live() {
    let mut on = false;
    for h in hwnds() {
        if live_on(h) {
            on = true;
            pacer::join(h);
        }
    }
    crate::shell::desktop::watch(on);
}
