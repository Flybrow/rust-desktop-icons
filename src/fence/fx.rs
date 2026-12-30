use super::{
    anim, pacer,
    paint::{Due, touch},
    render, slide, view,
};
use crate::{
    app::moves,
    domain::{motion::Kind, motions::Motion},
};
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;

pub(super) fn start(h: HWND, paths: impl IntoIterator<Item = PathBuf>, kind: Kind) {
    if !moves(kind.into()) {
        return;
    }
    let now = pacer::now();
    let any = view(h, |v| paths.into_iter().map(|p| v.fx.start(p, kind, now)).count() > 0);
    if any == Some(true) {
        crate::perf::mark(Motion::from(kind).mark(), h.0 as isize, 0.);
        pacer::join(h);
    }
}

pub(super) fn hold(h: HWND, p: Option<PathBuf>) {
    let on = p.is_some() && moves(Motion::Press);
    if view(h, |v| v.fx.held() != on && (v.fx.hold(p.filter(|_| on)), on).1) == Some(true) {
        render(h);
    }
}

pub(super) fn clear(h: HWND) {
    view(h, |v| v.fx.clear());
    settle(h);
}

pub(super) fn tab(h: HWND, from: f32) {
    if moves(Motion::Tabs) && view(h, |v| v.fx.tab(from, pacer::now())).is_some() {
        crate::perf::mark(Motion::Tabs.mark(), h.0 as isize, 0.);
        pacer::join(h);
    } else {
        settle(h);
    }
}

fn active(h: HWND) -> bool {
    view(h, |v| v.fx.running()) == Some(true)
}

pub(super) fn settle(h: HWND) {
    if !anim::animating(h) && !slide::active(h) && !active(h) && !super::fade::running(h) && !super::media::fading(h) && pacer::leave(h) {
        crate::shell::forget_moving();
    }
}

pub(super) fn tick(h: HWND) {
    let moving = view(h, |v| {
        v.fx.running().then(|| {
            let (bar, items) = v.fx.moving();
            (Due { bar, items: items.cloned().collect() }, v.fx.tick(pacer::now()))
        })
    });
    let Some((due, running)) = moving.flatten() else { return };
    if !running {
        settle(h);
    }
    if !slide::active(h) {
        touch(h, due);
    }
}
