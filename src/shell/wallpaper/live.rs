use crate::{
    app::{moves, screens},
    domain::{
        live::{Pulse, SLOW_MS, covers, differs},
        motions::Motion,
        part::{Area, overlap},
    },
    fence::{self, Eye},
    layered::Dib,
    mail, perf,
    render::Coarse,
    tray::{hwnd, timers},
    win::{is_desktop, now_ms, process_of, progman, visible, window_rect},
};
use std::{cell::RefCell, iter::successors, rc::Rc};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM},
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::{BOOL, w},
};

pub const WM_LIVE: u32 = WM_APP + 29;
const SHIFT: u32 = 3;
const STEP: usize = 2;
const SOON_MS: u32 = 250;
const BORN_MS: u32 = 1_000;
const BUSY_MS: u32 = 300;
const AWAY_MS: u32 = 2_000;
const STILL_MS: u32 = 60_000;

struct Engine {
    host: isize,
    at: Area,
    over: Vec<Area>,
}

pub struct Shot {
    at: (i32, i32),
    over: Vec<Area>,
    small: Coarse,
    pub born: f64,
}

struct Got(Option<Shot>, f64);

#[derive(Default)]
struct Live {
    shot: Option<Rc<Shot>>,
    pulse: Pulse,
    bound: bool,
    armed: bool,
    asked: bool,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::default();
}

unsafe extern "system" fn each(h: HWND, all: LPARAM) -> BOOL {
    unsafe { &mut *(all.0 as *mut Vec<HWND>) }.push(h);
    true.into()
}

fn spot(h: HWND) -> Area {
    let r = window_rect(h);
    (r.left, r.top, r.right, r.bottom)
}

fn host_of(h: HWND) -> HWND {
    unsafe { GetAncestor(h, GA_PARENT) }
}

fn next_worker(after: Option<HWND>) -> Option<HWND> {
    unsafe { FindWindowExW(None, after, w!("WorkerW"), None) }.ok()
}

fn engine() -> Option<Engine> {
    let desk = progman()?;
    let shell = process_of(desk).0;
    let mut all: Vec<HWND> = vec![];
    for host in successors(next_worker(None), |h| next_worker(Some(*h))).chain([desk]) {
        let _ = unsafe { EnumChildWindows(Some(host), Some(each), LPARAM(&mut all as *mut _ as isize)) };
    }
    let screens = screens::rects();
    let drawn = |h: HWND| {
        let host = host_of(h);
        let r = spot(h);
        (process_of(h).0 != shell && process_of(host).0 == shell && visible(h) && covers(r, &screens)).then_some((host, r))
    };
    let found: Vec<(HWND, Area)> = all.into_iter().filter_map(drawn).collect();
    let host = found.first()?.0;
    let over = found.iter().filter(|(p, _)| *p == host).map(|(_, r)| *r).collect();
    Some(Engine { host: host.0 as isize, at: spot(host), over })
}

impl Shot {
    fn take(e: Engine) -> Option<Self> {
        let size = (e.at.2 - e.at.0, e.at.3 - e.at.1);
        let full = PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT);
        let mut dib = Dib::painted(size, |dc| unsafe { PrintWindow(HWND(e.host as _), dc, full) }.as_bool())?;
        let px = dib.px();
        let small = px.iter().step_by(4099).any(|p| *p != 0).then(|| Coarse::of(px, size, SHIFT, STEP))?;
        Some(Self { at: (e.at.0, e.at.1), over: e.over, small, born: now_ms() })
    }

    fn paint(&self, px: &mut [u32], (x, y, w, h): Area) {
        for part in self.over.iter().filter_map(|r| overlap((x, y, x + w, y + h), *r)) {
            for py in part.1..part.3 {
                let row = ((py - y) * w - x) as isize;
                let line = &mut px[(row + part.0 as isize) as usize..(row + part.2 as isize) as usize];
                self.small.fill(line, (part.0 - self.at.0, py - self.at.1));
            }
        }
    }

    pub fn differs(&self, old: &Shot, (x, y, w, h): Area) -> bool {
        let r = (x - self.at.0, y - self.at.1, x + w - self.at.0, y + h - self.at.1);
        self.at != old.at || self.over != old.over || differs(self.small.cells(r), old.small.cells(r))
    }
}

pub fn shot() -> Option<Rc<Shot>> {
    LIVE.with_borrow(|l| l.shot.clone())
}

pub fn paint(px: &mut [u32], area: Area) {
    if let Some(s) = shot() {
        s.paint(px, area);
    }
}

fn arm(ms: Option<u32>) {
    LIVE.with_borrow_mut(|l| l.armed = ms.is_some());
    timers::set(timers::LIVE, ms);
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW.0 && is_desktop(host_of(h)) {
        LIVE.with_borrow(|l| !l.asked).then(|| arm(Some(BORN_MS)));
    }
}

pub fn watch() {
    if hwnd().is_none() {
        return;
    }
    if !LIVE.with_borrow_mut(|l| std::mem::replace(&mut l.bound, true)) {
        let (one, flags) = (EVENT_OBJECT_PARENTCHANGE, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        unsafe { SetWinEventHook(one, one, None, Some(event), 0, 0, flags) };
    }
    if LIVE.with_borrow(|l| !l.armed && !l.asked && l.shot.is_none()) {
        wake();
    }
}

pub fn wake() {
    if LIVE.with_borrow(|l| l.bound && !l.asked) && engine().is_some() {
        LIVE.with_borrow_mut(|l| l.pulse = Pulse::default());
        arm(Some(SOON_MS));
    }
}

pub fn drop_shot() -> bool {
    LIVE.with_borrow_mut(|l| l.shot.take()).is_some()
}

pub fn tick() {
    arm(None);
    if LIVE.with_borrow(|l| l.asked) {
        return;
    }
    let Some(e) = engine() else {
        if drop_shot() {
            fence::wallpaper_redraw();
        }
        return;
    };
    match fence::eye() {
        Eye::None => _ = drop_shot(),
        Eye::Away => arm(Some(AWAY_MS)),
        Eye::Busy => arm(Some(BUSY_MS)),
        Eye::Open { .. } => {
            let Some(tray) = hwnd() else { return };
            LIVE.with_borrow_mut(|l| l.asked = true);
            mail::work(tray, WM_LIVE, move || {
                let began = now_ms();
                let shot = Shot::take(e);
                Some(Got(shot, now_ms() - began))
            });
        }
    }
}

pub fn received(lp: LPARAM) {
    let Some(got) = mail::take::<Got>(lp) else { return };
    perf::mark("live.shot", 0, got.1);
    let got = got.0.map(Rc::new);
    LIVE.with_borrow_mut(|l| (l.asked, l.shot) = (false, got.clone().or(l.shot.take())));
    let changed = got.is_some_and(|s| fence::relight(&s));
    let ms = LIVE.with_borrow_mut(|l| l.pulse.next(changed));
    arm(match fence::eye() {
        Eye::None => None,
        _ if !moves(Motion::Live) => Some(STILL_MS),
        Eye::Open { fast: false } => Some(SLOW_MS),
        _ => Some(ms),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(color: impl Fn(i32) -> u32) -> Shot {
        let px: Vec<u32> = (0..320 * 160).map(|i| color(i % 320)).collect();
        Shot { at: (-160, 0), over: vec![(0, 0, 160, 160)], small: Coarse::of(&px, (320, 160), SHIFT, STEP), born: 0. }
    }

    #[test]
    fn an_animated_wallpaper_is_only_painted_on_its_screen() {
        let s = shot(|x| if x < 160 { 0x10_1010 } else { 0xE0_E0E0 });
        let mut px = vec![7; 100 * 20];
        s.paint(&mut px, (-50, 150, 100, 20));
        let at = |x: usize, y: usize| px[y * 100 + x];
        assert_eq!((at(10, 5), at(49, 5), at(80, 5), at(99, 9), at(80, 10)), (7, 7, 0xFFE0_E0E0, 0xFFE0_E0E0, 7));
        s.paint(&mut px, (900, 900, 100, 20));
    }

    #[test]
    fn a_fence_only_changes_with_what_moves_behind_it() {
        let (a, b) = (shot(|_| 0x40_4040), shot(|x| if x > 280 { 0xFF_FFFF } else { 0x40_4040 }));
        assert!(b.differs(&a, (110, 0, 50, 100)) && !b.differs(&a, (0, 0, 80, 100)) && !a.differs(&a, (0, 0, 160, 160)));
        assert!(Shot { at: (0, 0), ..shot(|_| 0x40_4040) }.differs(&a, (0, 0, 80, 100)));
    }
}
