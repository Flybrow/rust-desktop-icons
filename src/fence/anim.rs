use super::{fence_of, layout, pacer, paint, read, sheet, view};
use crate::app::View;
use crate::{
    app::with,
    domain::{Fence, anim, motions::Motion, part::Area},
    layered::Frame,
};
use windows::Win32::Foundation::HWND;

fn targets((rolled, chameleon): (bool, bool), v: &View) -> (f32, f32) {
    let unroll = if !rolled || (v.inside && !v.hold) { 1. } else { 0. };
    (unroll, if !chameleon || v.inside { 1. } else { 0. })
}

pub(super) fn start(h: HWND) {
    crate::perf::mark("start", h.0 as isize, 0.);
    let side = layout::side(h);
    layout::orient(h);
    let Some((still, opens)) = with(|a| {
        let kind = a.fence_of(h).map(|f| (f.rolled, f.look.chameleon))?;
        let rolls = a.cfg.motion_ms(Motion::Roll) > 0;
        let v = a.view(h)?;
        let to = targets(kind, v);
        Some((v.tick.is_none() && v.grow.is_none() && to == (v.unroll, v.glow), rolls && v.unroll == 0. && to.0 == 1.))
    })
    .flatten() else {
        return;
    };
    if still && layout::side(h) == side {
        return;
    }
    let idle = view(h, |v| v.tick.replace(v.tick.unwrap_or_else(pacer::now)).is_none());
    if idle == Some(true) {
        pacer::join(h);
        if opens {
            spread(h);
        }
    }
}

fn spread(h: HWND) {
    let Some(f) = fence_of(h) else { return };
    let (open, size) = layout::sizes(h, &f);
    let kept = view(h, |v| Some((v.frame.take_if(|fr| (fr.w, fr.h) == open)?, anim::opacity(v.glow)))).flatten();
    if let Some((mut frame, alpha)) = kept {
        let all = frame.redrawn();
        crate::perf::span("spread", h.0 as isize, || show(h, &f, (&mut frame, all), (open, size), alpha));
        view(h, |v| v.frame = Some(frame));
    }
}

pub(super) fn extent(h: HWND, f: &Fence) -> Option<i32> {
    let (unroll, tick, grow) = view(h, |v| (v.unroll, v.tick, v.grow))?;
    if unroll != 1. || !crate::app::moves(Motion::Size) || super::browse::current(h).is_some() {
        return None;
    }
    let full = layout::full(h, f);
    match grow {
        Some((from, q)) => Some(anim::between(from, full, q)),
        None => tick.is_none().then_some(full),
    }
}

pub(super) fn grow(h: HWND, from: i32) {
    let Some(f) = fence_of(h) else { return };
    if layout::full(h, &f) == from && view(h, |v| v.grow.is_none()) == Some(true) {
        return layout::apply(h);
    }
    view(h, |v| (v.grow, v.stale) = (Some((from, 0.)), true));
    let sizes = layout::sizes(h, &f);
    if let Some((mut frame, alpha)) = paint::draw(h, sizes, false, None) {
        let news = frame.redrawn();
        show(h, &f, (&mut frame, news), sizes, alpha);
        view(h, |v| v.frame = Some(frame));
    }
    start(h);
}

fn show(h: HWND, f: &Fence, drawn: (&mut Frame, Area), sizes: ((i32, i32), (i32, i32)), alpha: u8) {
    sheet::show(h, f, drawn, sizes, alpha);
    super::media::sync(h);
}

pub(super) fn cached(h: HWND) -> bool {
    read(h, |f| f.rolled || f.look.chameleon) == Some(true)
}

pub(super) fn animating(h: HWND) -> bool {
    view(h, |v| v.tick.is_some()) == Some(true)
}

pub(super) fn tick(h: HWND) {
    pacer::ticked(h);
    let t = pacer::now();
    let Some((f, done, alpha)) = with(|a| {
        let ms = [Motion::Roll, Motion::Fade, Motion::Size].map(|m| a.cfg.motion_ms(m));
        let f = a.fence_of(h)?.clone();
        let v = a.view(h)?;
        let dt = anim::step((t - v.tick?) as f32);
        if dt < 1. {
            return None;
        }
        let (unroll, glow) = targets((f.rolled, f.look.chameleon), v);
        if unroll != v.unroll {
            v.grow = None;
        }
        let opening = unroll > v.unroll;
        if opening != v.opening && v.unroll > 0. && v.unroll < 1. {
            v.unroll = anim::retarget(v.unroll, v.opening, opening);
        }
        v.opening = opening;
        v.unroll = anim::advance(v.unroll, unroll, dt, ms[0]);
        v.glow = anim::advance(v.glow, glow, dt, ms[1]);
        if let Some(g) = v.grow.as_mut() {
            g.1 = anim::advance(g.1, 1., dt, ms[2]);
        }
        v.grow = v.grow.filter(|g| g.1 < 1.);
        let done = v.unroll == unroll && v.glow == glow && v.grow.is_none();
        v.tick = (!done).then_some(t);
        Some((f, done, anim::opacity(v.glow)))
    })
    .flatten() else {
        return;
    };
    let (open, size) = layout::sizes(h, &f);
    if done {
        if size != open {
            sheet::clear(h);
        }
        super::fx::settle(h);
        super::items::warm(h);
        if f.rolled && view(h, |v| v.unroll == 0.) == Some(true) {
            super::browse::home(h);
        }
    }
    let folded = !done && size != open && view(h, |v| v.unroll == 0. && v.tick.is_some()) == Some(true);
    let whole = if folded { size } else { open };
    let draw = |kept| paint::draw(h, (open, size), folded, kept).map(|(fr, _)| fr);
    let (kept, due) = view(h, |v| (v.frame.take(), std::mem::take(&mut v.due))).unwrap_or_default();
    let mut news = (0, 0, 0, 0);
    let mut fresh = |fr: Option<Frame>| {
        fr.map(|mut fr| {
            news = fr.redrawn();
            fr
        })
    };
    let cached = match kept.filter(|fr| (fr.w, fr.h) == whole) {
        Some(fr) if !due.none() => fresh(crate::perf::span("tick.touch", h.0 as isize, || draw(Some((fr, &due))))),
        kept => kept,
    };
    crate::perf::mark(if cached.is_some() { "tick.cached" } else { "tick.miss" }, h.0 as isize, 0.);
    if done && size != open {
        let stale = view(h, |v| std::mem::take(&mut v.stale)) == Some(true);
        crate::perf::span("tick.apply", h.0 as isize, || layout::apply(h));
        return paint::store(h, cached.filter(|_| !stale));
    }
    if done && view(h, |v| std::mem::take(&mut v.stale)) == Some(true) {
        sheet::clear(h);
        paint::render_at(h, layout::spot_now(h, &f, size), size);
        return;
    }
    let Some(mut frame) = cached.or_else(|| fresh(crate::perf::span("tick.draw", h.0 as isize, || draw(None)))) else {
        return sheet::clear(h);
    };
    crate::perf::span("tick.present", h.0 as isize, || show(h, &f, (&mut frame, news), (whole, size), alpha));
    match done {
        true => paint::store(h, Some(frame)),
        false => view(h, |v| v.frame = Some(frame)).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app,
        domain::{Config, Look},
        win::now_ms,
    };

    fn one(fake: isize, rolled: bool, still: Vec<Motion>) -> HWND {
        let look = Look { chameleon: rolled, auto_height: false, ..Look::default() };
        let f = Fence { rolled, ..Fence::new(1, "F", (60, 80, 340, 240), look) };
        app::fake(Config { still, fences: vec![f], ..Config::default() });
        let h = HWND(fake as _);
        app::fake_view(h);
        h
    }

    #[test]
    fn a_rolled_fence_that_only_fades_is_drawn_rolled() {
        let h = one(0x7ffe_ffe0, true, vec![Motion::Roll]);
        view(h, |v| (v.unroll, v.glow, v.opening, v.tick) = (1., 1., true, Some(now_ms() - 20.)));
        tick(h);
        let f = fence_of(h).unwrap();
        let (open, size) = layout::sizes(h, &f);
        let drawn = view(h, |v| (v.unroll, v.tick.is_some(), v.frame.as_ref().map(|fr| (fr.w, fr.h)))).unwrap();
        assert!(size != open);
        assert_eq!(drawn, (0., true, Some(size)), "not a cut of the open fence");
    }

    #[test]
    fn a_tab_changed_while_the_fence_opens_is_shown_at_once() {
        let h = one(0x7ffe_ffc0, true, vec![Motion::Tabs]);
        with(|a| _ = a.cfg.fences[0].add_tab(crate::domain::Tab { id: 2, ..Default::default() }));
        let old = Frame::new(4, 4);
        view(h, |v| (v.cache, v.frame, v.unroll, v.tick) = (vec![(1, vec![])], old, 0.3, Some(now_ms())));
        super::super::tabs::select(h, 0);
        assert_eq!(read(h, |f| f.tab), Some(0));
        assert!(view(h, |v| v.frame.is_none()).unwrap(), "the picture of the other tab is not used for the rest of the animation");
        pacer::leave(h);
    }

    #[test]
    fn a_tab_change_without_its_animation_stops_the_clock() {
        let h = one(0x7ffe_ffd0, false, vec![Motion::Tabs, Motion::Size]);
        pacer::join(h);
        let before = pacer::joined(h);
        view(h, |v| v.fx.clear());
        super::super::fx::tab(h, 0.);
        assert_eq!((before, pacer::joined(h)), (true, false));
    }
}
