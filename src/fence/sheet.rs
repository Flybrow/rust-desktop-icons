use super::{layout, media, view};
use crate::{
    domain::{
        Fence,
        part::{Area, join, overlap, strip},
    },
    layered::Frame,
    render::reveal,
    win::window_rect,
};
use windows::Win32::Foundation::HWND;

type Size = (i32, i32);

pub struct Sheet {
    on: Frame,
    part: Area,
    alpha: Option<u8>,
}

impl Sheet {
    fn new((w, h): Size) -> Option<Self> {
        Some(Sheet { on: Frame::bare(w, h)?, part: (0, 0, 0, 0), alpha: None })
    }

    fn turn(&mut self, frame: &mut Frame, part: Area, news: Area) -> Option<Area> {
        let changed = strip(self.part, part).map(|s| join(s, overlap(news, part).unwrap_or_default()));
        reveal(self.on.canvas.px(), frame.canvas.px(), self.on.w, changed.unwrap_or((0, 0, self.on.w, self.on.h)), part);
        self.part = part;
        changed
    }
}

pub(super) fn show(h: HWND, f: &Fence, (frame, news): (&mut Frame, Area), (open, size): (Size, Size), alpha: u8) {
    let src = layout::crop(h, open, size);
    let kept = view(h, |v| v.sheet.take()).flatten().filter(|s| (s.on.w, s.on.h) == open);
    let hides = (size != open || kept.is_some()) && !media::active(h);
    let Some(mut s) = hides.then(|| kept.or_else(|| Sheet::new(open))).flatten() else {
        layout::self_sized(h, || frame.present_part(h, layout::spot_now(h, f, size), src, size, alpha));
        return clear(h);
    };
    let (at, r) = (layout::spot_now(h, f, open), window_rect(h));
    let fits = (r.right - r.left, r.bottom - r.top) == open;
    let part = (src.0, src.1, src.0 + size.0, src.1 + size.1);
    let only = s.turn(frame, part, news).filter(|_| fits && s.alpha == Some(alpha));
    let moved = (!fits || (r.left, r.top) != at).then_some(at);
    if moved.is_some() {
        crate::perf::mark("sheet.size", h.0 as isize, 0.);
    }
    #[cfg(debug_assertions)]
    told(h, Some(part));
    layout::self_sized(h, || s.on.present_in(h, moved, only, alpha));
    if size == open {
        return clear(h);
    }
    s.alpha = Some(alpha);
    view(h, |v| v.sheet = Some(s));
}

pub(super) fn clear(h: HWND) {
    view(h, |v| v.sheet = None);
    #[cfg(debug_assertions)]
    told(h, None);
}

#[cfg(debug_assertions)]
fn told(h: HWND, part: Option<Area>) {
    use windows::{
        Win32::{
            Foundation::HANDLE,
            UI::WindowsAndMessaging::{RemovePropW, SetPropW},
        },
        core::w,
    };
    let (x0, y0, x1, y1) = part.unwrap_or_default();
    for (name, x, y) in [(w!("RDI_FROM"), x0, y0), (w!("RDI_TO"), x1, y1)] {
        let both = (y as i64) << 32 | x as i64;
        let _ = unsafe { if part.is_some() { SetPropW(h, name, Some(HANDLE(both as _))) } else { RemovePropW(h, name).map(|_| ()) } };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Size = (60, 50);

    fn picture(seed: u32) -> Frame {
        let mut f = Frame::bare(OPEN.0, OPEN.1).unwrap();
        f.canvas.px().iter_mut().zip(1..).for_each(|(p, i)| *p = 0xFF00_0000 | (i * seed));
        f
    }

    fn shown(f: &mut Frame, p: Area) -> Vec<u32> {
        let inside = |i: i32| (p.0..p.2).contains(&(i % OPEN.0)) && (p.1..p.3).contains(&(i / OPEN.0));
        f.canvas.px().iter().zip(0..).map(|(px, i)| if inside(i) { *px } else { 0 }).collect()
    }

    #[test]
    fn the_window_shows_what_is_open_and_nothing_else() {
        let (mut frame, mut s) = (picture(7), Sheet::new(OPEN).unwrap());
        let none = (0, 0, 0, 0);
        let mut turn = |frame: &mut Frame, part: Area, news: Area| {
            let changed = s.turn(frame, part, news);
            assert!(s.on.canvas.px() == shown(frame, part), "{part:?}");
            changed
        };
        assert_eq!(turn(&mut frame, (0, 0, 60, 8), none), None, "the first picture is sent whole");
        assert_eq!(turn(&mut frame, (0, 0, 60, 20), none), Some((0, 8, 60, 20)), "then the new rows only");
        assert_eq!(turn(&mut frame, (0, 0, 60, 20), none), Some(none));
        assert_eq!(turn(&mut frame, (0, 0, 60, 12), none), Some((0, 12, 60, 20)), "the rows that go are wiped");
        frame = picture(9);
        assert_eq!(turn(&mut frame, (0, 0, 60, 30), (0, 0, 60, 50)), Some((0, 0, 60, 30)), "another tab");
        frame.canvas.px()[..60 * 8].fill(0xFF11_2233);
        assert_eq!(turn(&mut frame, (0, 0, 60, 34), (0, 0, 60, 8)), Some((0, 0, 60, 34)), "the bar changed too");
        assert_eq!(turn(&mut frame, (0, 10, 60, 50), none), None, "the bar is on the other side now");
        assert_eq!(turn(&mut frame, (0, 4, 60, 50), none), Some((0, 4, 60, 10)));
    }
}
