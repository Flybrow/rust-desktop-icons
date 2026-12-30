mod compose;
pub(super) mod ground;
mod marks;
mod media;
mod notes;
mod touch;
use notes::notes;
pub use touch::Due;
use touch::Kept;
pub(super) use touch::touch;

use super::{PREPARE, anim, fence_of, layout, pacer, view};
use crate::{domain, layered::Frame, win::*};
use windows::Win32::{
    Foundation::*,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

fn handy(h: HWND) -> bool {
    let (moving, inside) = view(h, |v| (v.fx.running(), v.inside)).unwrap_or_default();
    anim::cached(h) || moving || inside && !super::media::active(h)
}

pub(super) fn store(h: HWND, frame: Option<Frame>) {
    let frame = frame.filter(|_| handy(h)).map(|mut fr| {
        fr.compact();
        fr
    });
    view(h, |v| v.frame = frame);
}

pub fn render(h: HWND) {
    crate::perf::span("render", h.0 as isize, || render_now(h))
}

fn render_now(h: HWND) {
    let wr = window_rect(h);
    render_at(h, (wr.left, wr.top), (wr.right - wr.left, wr.bottom - wr.top));
}

pub(super) fn render_at(h: HWND, pos: (i32, i32), size: (i32, i32)) -> bool {
    if anim::animating(h) {
        crate::perf::mark("render.drop", h.0 as isize, 0.);
        view(h, |v| v.stale = true);
        return true;
    }
    let Some(f) = fence_of(h) else { return false };
    let opened = layout::open_size(h, &f);
    let (dx, dy) = layout::shift(h);
    let Some((frame, alpha)) = draw_fence(h, &f, (size, opened), (false, (pos.0 - dx, pos.1 - dy)), None) else { return false };
    super::media::settle(h);
    super::backdrop::settle(h);
    let Some(frame) = super::fade::keep(h, frame, pos, alpha) else {
        super::media::sync(h);
        return true;
    };
    frame.present(h, pos, alpha);
    super::media::sync(h);
    let open = view(h, |v| v.unroll == 1.) == Some(true);
    if open && opened == size {
        store(h, Some(frame));
    } else {
        store(h, None);
        if anim::cached(h) {
            prepare_soon(h);
        }
    }
    true
}

fn prepare_soon(h: HWND) {
    unsafe { SetTimer(Some(h), PREPARE, 150, None) };
}

pub(super) fn prepare(h: HWND) {
    let _ = unsafe { KillTimer(Some(h), PREPARE) };
    if anim::animating(h) || view(h, |v| v.frame.is_some()) != Some(false) {
        return;
    }
    if pacer::busy() {
        return prepare_soon(h);
    }
    if let Some(f) = fence_of(h).filter(|_| anim::cached(h)) {
        let open = layout::open_size(h, &f);
        store(h, crate::perf::span("prepare", h.0 as isize, || draw(h, (open, open), false, None)).map(|(fr, _)| fr));
    }
}

pub(super) fn now(h: HWND) -> Option<Frame> {
    let (f, r, (dx, dy)) = (fence_of(h)?, window_rect(h), layout::shift(h));
    let sizes = ((r.right - r.left, r.bottom - r.top), layout::open_size(h, &f));
    draw_fence(h, &f, sizes, (false, (r.left - dx, r.top - dy)), None).map(|(frame, _)| frame)
}

pub(super) fn draw(h: HWND, (open, size): Sizes, folded: bool, kept: Kept) -> Option<(Frame, u8)> {
    let f = fence_of(h)?;
    let whole = if folded { size } else { open };
    draw_fence(h, &f, (whole, open), (!folded, layout::origin(h, &f, whole)), kept)
}

type Sizes = ((i32, i32), (i32, i32));

fn blank<T>(made: Option<T>, (w, h): (i32, i32)) -> Option<T> {
    if made.is_none() {
        static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
            crate::report::log(&format!("cannot allocate a {w}x{h} fence frame (out of GDI memory?)"));
        }
    }
    made
}

fn draw_fence(h: HWND, f: &domain::Fence, sizes: Sizes, (open, at): (bool, (i32, i32)), kept: Kept) -> Option<(Frame, u8)> {
    let styled = f.on_screen().or_else(|| super::wallpaper::styled(h, f));
    let f = styled.as_ref().unwrap_or(f);
    let frost = super::wallpaper::frost(h, f, at, sizes.1);
    match f.active().media {
        Some(_) => media::compose(h, f, sizes, open, frost.as_ref(), kept),
        None => compose::compose(h, f, sizes, open, (frost.as_ref(), super::backdrop::shown(h, f, at, sizes.1)), kept),
    }
}
