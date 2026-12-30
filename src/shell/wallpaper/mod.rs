mod follow;
pub mod live;
mod read;

use crate::{
    app::screens,
    domain::{
        part::overlap,
        wallpaper::{Fit, beyond, drawn},
    },
    fence,
    keep::cover,
    tray::{hwnd, timers},
};
pub use follow::follow;
use follow::{WM_PAPER, noticed};
pub use live::Shot;
use read::Walls;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc::{Receiver, channel},
    time::Duration,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::*,
};

const WM_WALLS: u32 = WM_APP + 25;
const WAIT: Duration = Duration::from_millis(400);
const RETRY_MS: u32 = 10_000;
const TRIES: u32 = 3;

enum State {
    Loading(Receiver<Option<Walls>>),
    Ready(Option<Rc<Walls>>),
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static FAILED: Cell<u32> = const { Cell::new(0) };
}

fn ready(w: Option<Walls>) -> Option<Rc<Walls>> {
    let w = w.map(Rc::new);
    FAILED.set(if w.is_some() { 0 } else { FAILED.get() + 1 });
    STATE.set(Some(State::Ready(w.clone())));
    timers::set(timers::WALLS, w.is_none().then_some(RETRY_MS));
    w
}

fn walls() -> Option<Rc<Walls>> {
    let known = STATE.with_borrow(|s| {
        s.as_ref().map(|s| match s {
            State::Ready(w) => w.clone(),
            State::Loading(_) => None,
        })
    });
    if let Some(w) = known {
        return w;
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(read::load());
        let _ = hwnd().map(|t| unsafe { PostMessageW(Some(t), WM_WALLS, WPARAM(0), LPARAM(0)) });
    });
    match rx.recv_timeout(WAIT) {
        Ok(w) => ready(w),
        Err(_) => {
            STATE.set(Some(State::Loading(rx)));
            None
        }
    }
}

fn arrived() {
    let got = STATE.with_borrow(|s| match s {
        Some(State::Loading(rx)) => rx.try_recv().ok(),
        _ => None,
    });
    if let Some(w) = got {
        ready(w);
        fence::wallpaper_redraw();
    }
}

fn expired() {
    let failed = STATE.with_borrow(|s| matches!(s, Some(State::Ready(None))));
    let again = failed && FAILED.get() < TRIES;
    forget();
    if again {
        fence::wallpaper_redraw();
    }
}

pub fn forget() {
    STATE.set(None);
    timers::set(timers::WALLS, None);
}

fn settled() {
    timers::set(timers::PAPER, None);
    cover::refresh();
    fence::wallpaper_changed();
}

pub fn message(m: u32, wp: WPARAM, lp: LPARAM) -> bool {
    match m {
        WM_WALLS => arrived(),
        WM_PAPER => noticed(wp),
        live::WM_LIVE => live::received(lp),
        WM_TIMER if wp.0 == timers::LIVE => live::tick(),
        WM_TIMER if wp.0 == timers::WALLS => expired(),
        WM_TIMER if wp.0 == timers::PAPER => settled(),
        _ => return false,
    }
    true
}

fn metric(m: SYSTEM_METRICS_INDEX) -> i32 {
    unsafe { GetSystemMetrics(m) }
}

pub fn beyond_primary(px: &mut [u32], (x, y, w, h): (i32, i32, i32, i32)) {
    let area = (x, y, x + w, y + h);
    if metric(SM_CMONITORS) < 2 || !beyond(area, &screens::rects()) {
        return;
    }
    let Some(walls) = walls() else { return };
    let (left, top) = (metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN));
    let all = (left, top, left + metric(SM_CXVIRTUALSCREEN), top + metric(SM_CYVIRTUALSCREEN));
    for s in &walls.screens {
        let Some(part) = overlap(area, s.rect) else { continue };
        let pic = s.picture.as_ref().map(|p| (p, drawn(walls.fit, p.size, if walls.fit == Fit::Span { all } else { s.rect })));
        for py in part.1..part.3 {
            for px_x in part.0..part.2 {
                let color = pic.as_ref().and_then(|(p, d)| p.px.get(d.at((px_x, py), p.small)?).copied()).unwrap_or(walls.back);
                px[((py - y) * w + px_x - x) as usize] = color | 0xFF00_0000;
            }
        }
    }
}
