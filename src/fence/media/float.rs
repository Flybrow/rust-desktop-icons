use super::{active, add, border, deck, page, show, tab, watch_soon};
use crate::{
    app::edit,
    domain::{
        Fence,
        media::{
            Fill,
            border::Area,
            fit::{at_least, first_size},
            spots,
        },
        screens::Rect,
    },
    fence::{anim, fence_of, hwnds, layout, peek, raise, read, view},
    win::*,
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
    UI::{
        Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_F11},
        WindowsAndMessaging::{SW_HIDE, ShowWindow},
    },
};

const SMALL: (i32, i32) = (400, 225);
const MARGIN: i32 = 16;

pub(in crate::fence) fn afloat(h: HWND) -> bool {
    read(h, |f| f.away.is_some()) == Some(true)
}

pub(in crate::fence) fn filled(h: HWND) -> bool {
    read(h, Fence::full) == Some(true)
}

pub(in crate::fence) fn shy(h: HWND) -> bool {
    afloat(h) && active(h) && !filled(h)
}

fn change(h: HWND, f: impl FnOnce(&mut Fence)) {
    deck::close();
    edit(|a| a.fence_of(h).map(f));
    view(h, |v| (v.reveal, v.out, v.arm, v.frame, v.arrow) = (false, false, false, None, (false, 0)));
    raise(h, false);
    layout::orient(h);
    layout::apply(h);
    anim::start(h);
    crate::visibility::desks::sync();
    if crate::visibility::hidden() && !afloat(h) {
        let _ = unsafe { ShowWindow(h, SW_HIDE) };
    }
    watch_soon();
}

pub(super) fn least(h: HWND) -> Option<(i32, i32)> {
    let (w, ht) = show(h, |s| s.link().and_then(|l| l.page()).map(|p| p.least())).flatten()?;
    Some((scale(h, w), scale(h, ht)))
}

pub(in crate::fence) fn cramped(h: HWND) -> bool {
    let Some(((w, ht), (_, m))) = least(h).zip(tab(h)) else { return false };
    let (x0, y0, x1, y1) = border(h, &m).hole(layout::geo_now(h).body(), |v| scale(h, v));
    view(h, |v| v.unroll >= 1. && v.grow.is_none()) == Some(true) && (x1 - x0 < w || y1 - y0 < ht)
}

pub(in crate::fence) fn floor(h: HWND) -> Option<(i32, i32)> {
    let ((_, m), (dw, dh)) = (tab(h)?, chrome(h)?);
    let (w, ht) = border(h, &m).around(least(h)?, |v| scale(h, v));
    Some((w + dw, ht + dh))
}

fn chrome(h: HWND) -> Option<(i32, i32)> {
    let open = layout::open_size(h, &fence_of(h)?);
    let body = layout::geo(h, open).body();
    Some((open.0 - (body.2 - body.0), open.1 - (body.3 - body.1)))
}

fn spot(h: HWND, f: &Fence) -> Rect {
    if let Some([x, y, w, ht]) = f.apart {
        let a = work_area(&RECT { left: x, top: y, right: x + w, bottom: y + ht });
        let (w, ht) = (w.min(a.right - a.left), ht.min(a.bottom - a.top));
        return [x.clamp(a.left, a.right - w), y.clamp(a.top, a.bottom - ht), w, ht];
    }
    let (a, m) = (work_area(&window_rect(h)), scale(h, MARGIN));
    let size = show(h, |s| s.pic.as_ref().map(|p| p.size)).flatten().unwrap_or(SMALL);
    let like = first_size(size, SMALL);
    let (w, ht) = add::shaped(h, f, size, at_least((scale(h, like.0), scale(h, like.1)), least(h).unwrap_or_default()));
    [a.right - w - m, a.bottom - ht - m, w, ht]
}

pub(in crate::fence) fn shape(h: HWND, (w, ht): (i32, i32), wide: bool) -> Option<(i32, i32)> {
    let ((_, m), (dw, dh)) = (tab(h)?, chrome(h)?);
    let size = show(h, |s| s.film.as_ref().and(s.pic.as_ref()).filter(|_| m.fill != Fill::Cover).map(|p| p.size)).flatten()?;
    let fitted = border(h, &m).driven((w - dw, ht - dh), wide, size, |v| scale(h, v));
    let (w, ht) = at_least(fitted, least(h).unwrap_or_default());
    Some((w + dw, ht + dh))
}

pub(super) fn toggle(h: HWND) {
    let Some(f) = fence_of(h) else { return };
    let to = spot(h, &f);
    change(h, |f| if f.away.is_some() { _ = f.land() } else { f.float(to) });
}

pub(super) fn visit(h: HWND) {
    change(h, Fence::visit);
}

pub(super) fn shut(h: HWND) {
    match read(h, Fence::guest) {
        Some(true) => crate::undo::step(|| crate::fence::actions::delete(h)),
        _ => toggle(h),
    }
}

pub(in crate::fence) fn corner(h: HWND) -> Option<Area> {
    let area = super::opening(h).filter(|_| afloat(h) && !filled(h) && !super::control::played(h))?;
    spots::corner(area, |v| scale(h, v))
}

pub(super) fn full(h: HWND) {
    let screen = sides(screen_area(&window_rect(h)));
    let on = !filled(h);
    change(h, |f| if on { f.fill(screen) } else { f.unfill() });
    if on {
        activate(h);
        peek::enter(h);
    }
}

pub(super) fn pressed(h: HWND, k: VIRTUAL_KEY) {
    if k == VK_F11 {
        full(h);
    } else {
        escape(h);
    }
}

pub(in crate::fence) fn decked(h: HWND) -> bool {
    filled(h) && !page(h)
}

pub(in crate::fence) fn veiled(h: HWND) -> bool {
    filled(h) && page(h)
}

pub(super) fn escape(h: HWND) -> bool {
    let on = filled(h);
    if on {
        full(h);
    }
    on
}

pub(in crate::fence) fn fronted(to: HWND) {
    let screen = |h: HWND| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    if to.is_invalid() || ours(to) || super::engine(to) {
        return;
    }
    hwnds().into_iter().filter(|h| filled(*h) && screen(*h) == screen(to)).for_each(full);
}

pub fn refill() {
    for h in hwnds().into_iter().filter(|h| filled(*h)) {
        let (now, screen) = (window_rect(h), sides(screen_area(&window_rect(h))));
        if sides(now) != screen {
            change(h, |f| f.fill(screen));
        }
    }
}
