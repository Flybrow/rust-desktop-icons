use super::{
    paint,
    plan::{self, Drawn},
};
use crate::{
    app::{self, moves, with},
    domain::{
        lasso::{Part, Pill, button},
        motion::{MENU_MS, MENU_SLIDE},
        motions::Motion,
        start::{Place, Start},
    },
    layered::{Skin, menu::track_under},
    shell::hide::listview,
    tray, undo,
    win::*,
};
use std::cell::RefCell;
use windows::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::*,
};

const CLASS: PCWSTR = w!("RustDesktopIcons.Offer");
const FADE: usize = 1;
const REST: usize = 2;
const WATCH: usize = 3;
const FRAME_MS: u32 = 10;
const REST_MS: u32 = 4_000;
const LEFT_MS: u32 = 1_500;
const WATCH_MS: u32 = 200;
const GAPS: (i32, i32) = (16, 10);
const EDGE: i32 = 8;

struct Offer {
    drawn: Drawn,
    skin: Skin,
    pill: Pill,
    at: (i32, i32),
    front: HWND,
    hot: Option<Part>,
    down: Option<Part>,
    listing: bool,
    trace: Option<Skin>,
}

impl Offer {
    fn lit(&self) -> Option<Part> {
        self.hot.or(self.listing.then_some(Part::Others))
    }
}

thread_local! {
    static OFFER: RefCell<Option<Offer>> = const { RefCell::new(None) };
}

pub fn register_class() {
    register(CLASS, Some(proc));
}

fn on<R>(f: impl FnOnce(&mut Offer) -> R) -> Option<R> {
    OFFER.with(|o| o.try_borrow_mut().ok()?.as_mut().map(f))
}

fn timer(h: HWND, id: usize, ms: Option<u32>) {
    match ms {
        Some(ms) => _ = unsafe { SetTimer(Some(h), id, ms, None) },
        None => _ = unsafe { KillTimer(Some(h), id) },
    }
}

fn layer((x, y): (i32, i32), ex: WINDOW_EX_STYLE) -> Option<HWND> {
    let ex = ex | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    unsafe { CreateWindowExW(ex, CLASS, None, WS_POPUP, x, y, 1, 1, None, None, Some(inst()), None) }.ok()
}

fn appear(h: HWND, after: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    let _ = unsafe { SetWindowPos(h, Some(after), 0, 0, 0, 0, flags) };
}

pub fn close() {
    if OFFER.take().is_some() {
        tray::timers::trim_soon();
    }
}

fn fronted() {
    let now = front();
    if on(|o| !o.listing && o.front != now) == Some(true) && !now.is_invalid() && !is_desktop(now) {
        close();
    }
}

fn windows_menu((x, y): (i32, i32)) {
    if let Some((list, (_, view))) = listview().zip(desk_view()) {
        let at = LPARAM((y as u16 as isize) << 16 | x as u16 as isize);
        let _ = unsafe { PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(list.0 as usize), at) };
    }
}

pub fn show(drawn: Drawn) {
    close();
    let to = drawn[1];
    let (s, area) = (|v| scale_at(to, v), work_area_at(to));
    let Some(pill) = plan::zone(drawn).and_then(|_| with(|a| paint::pill(a, s))) else { return windows_menu(to) };
    let [x, y, w, h] = sides(area);
    let room = [x + s(EDGE), y + s(EDGE), w - 2 * s(EDGE), h - 2 * s(EDGE)];
    let at = button(drawn, pill.size(), room, (s(GAPS.0), s(GAPS.1)));
    let Some(h) = layer(at, WINDOW_EX_STYLE(0)) else { return };
    let skin = Skin::new(h, moves(Motion::Menus), s(if at.1 > to.1 { -MENU_SLIDE } else { MENU_SLIDE }));
    OFFER.set(Some(Offer { drawn, skin, pill, at, front: front(), hot: None, down: None, listing: false, trace: None }));
    draw();
    appear(h, HWND_TOPMOST);
    timer(h, FADE, Some(FRAME_MS));
    timer(h, REST, Some(REST_MS));
    timer(h, WATCH, Some(WATCH_MS));
}

fn draw() {
    let Some((pill, lit, at, to)) = on(|o| (o.pill, o.lit(), o.at, o.drawn[1])) else { return };
    if let Some(frame) = with(|a| paint::draw(a, &pill, lit, |v| scale_at(to, v))).flatten() {
        on(|o| o.skin.wear(frame, at));
    }
}

fn outline(h: HWND) {
    let Some((drawn, lit, traced)) = on(|o| (o.drawn, o.lit(), o.trace.is_some())) else { return };
    let rect = match lit {
        Some(Part::Main) => plan::around(drawn).map(|p| p.0),
        Some(Part::Others) => plan::zone(drawn),
        None => None,
    };
    let fades = moves(Motion::Menus);
    if let Some(([x, y, ..], frame)) = rect.and_then(|r| with(|a| paint::trace(a, r))?.map(|f| (r, f))) {
        let fresh = (!traced).then(|| layer((x, y), WS_EX_TRANSPARENT)).flatten().map(|w| Skin::new(w, fades, 0));
        on(|o| {
            o.trace = fresh.or(o.trace.take());
            o.trace.as_mut().map(|t| {
                t.turn(false);
                t.wear(frame, (x, y));
                t.window
            })
        })
        .flatten()
        .into_iter()
        .for_each(|t| appear(t, h));
    } else {
        on(|o| match &mut o.trace {
            Some(t) if fades => _ = t.turn(true),
            t => *t = None,
        });
    }
    timer(h, FADE, Some(FRAME_MS));
}

fn faded(h: HWND) {
    let step = |s: &mut Skin| s.fading() && s.step(MENU_MS as u32);
    let Some((gone, still)) = on(|o| {
        if o.trace.as_mut().is_some_and(step) {
            o.trace = None;
        }
        (step(&mut o.skin), !o.skin.fading() && !o.trace.as_ref().is_some_and(Skin::fading))
    }) else {
        return;
    };
    if gone {
        close();
    } else if still {
        timer(h, FADE, None);
    }
}

fn rest(h: HWND) {
    timer(h, REST, None);
    if on(|o| o.lit().is_none() && o.skin.turn(true)) == Some(true) {
        if moves(Motion::Menus) { timer(h, FADE, Some(FRAME_MS)) } else { close() }
    }
}

fn change(h: HWND, f: impl FnOnce(&mut Offer)) {
    let Some((lit, turned)) = on(|o| {
        let was = o.lit();
        f(o);
        (o.lit() != was, o.lit().is_some() && o.skin.turn(false))
    }) else {
        return;
    };
    timer(h, REST, (on(|o| o.lit().is_none()) == Some(true)).then_some(LEFT_MS));
    if lit {
        draw();
        outline(h);
    } else if turned {
        timer(h, FADE, Some(FRAME_MS));
    }
}

fn point(h: HWND, hot: Option<Part>) {
    if on(|o| o.hot != hot) == Some(true) {
        change(h, |o| (o.hot, o.down) = (hot, o.down.filter(|_| hot.is_some())));
    }
}

fn released(h: HWND, p: (i32, i32)) {
    let Some((part, drawn)) = on(|o| (o.down.take().filter(|d| o.pill.hit(p) == Some(*d)), o.drawn)) else { return };
    match part {
        Some(Part::Main) => {
            close();
            plan::make(drawn);
        }
        Some(Part::Others) => others(h, drawn),
        None => {}
    }
}

fn others(h: HWND, drawn: Drawn) {
    let (Some(tray), Some((m, rtl))) = (tray::hwnd(), with(|a| (app::kinds(a, 1, Some(Start::Icons)), a.rtl()))) else { return };
    let before = front();
    change(h, |o| o.listing = true);
    let picked = track_under(tray, m, window_rect(h), rtl).checked_sub(1).and_then(Start::at);
    if let Some((s, zone)) = picked.zip(plan::zone(drawn)) {
        close();
        return undo::step(|| app::make(tray, s, Place::In(zone)));
    }
    if front() == tray && visible(before) {
        activate(before);
    }
    let r = window_rect(h);
    let (x, y) = cursor_pos();
    change(h, |o| (o.listing, o.hot) = (false, o.pill.hit((x - r.left, y - r.top))));
    fronted();
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let hit = || on(|o| o.pill.hit(xy(lp))).flatten();
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            track_leave(h);
            point(h, hit());
        }
        WM_MOUSELEAVE => point(h, None),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => _ = on(|o| o.down = o.pill.hit(xy(lp))),
        WM_LBUTTONUP => released(h, xy(lp)),
        WM_TIMER if wp.0 == FADE => faded(h),
        WM_TIMER if wp.0 == REST => rest(h),
        WM_TIMER if wp.0 == WATCH => fronted(),
        WM_DISPLAYCHANGE => close(),
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}
