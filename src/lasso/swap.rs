use crate::{
    domain::{
        lasso::Point,
        swap::{Play, Swap},
    },
    shell::hide::{bare, listview},
    win::*,
};
use std::{
    cell::Cell,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering::SeqCst},
        mpsc,
    },
    thread,
    time::Duration,
};
use windows::Win32::{
    Foundation::{LPARAM, POINT, WPARAM},
    System::{
        Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::*,
};

const WM_PLAY: u32 = WM_APP + 1;
const KNOWN: Duration = Duration::from_millis(150);
const FINGER: usize = 0xFF51_5700;
const NOWHERE: i64 = i64::MIN;

static BUSY: AtomicBool = AtomicBool::new(false);
static FROM: AtomicI64 = AtomicI64::new(NOWHERE);

thread_local! {
    static SWAP: Cell<Swap> = const { Cell::new(Swap::Idle) };
}

pub fn busy() -> bool {
    BUSY.load(SeqCst)
}

pub fn from() -> Option<Point> {
    Some(FROM.load(SeqCst)).filter(|p| *p != NOWHERE).map(|p| ((p >> 32) as i32, p as i32))
}

pub fn over() {
    FROM.store(NOWHERE, SeqCst);
}

fn turn<R>(f: impl FnOnce(&mut Swap) -> R) -> R {
    let mut s = SWAP.get();
    let r = f(&mut s);
    SWAP.set(s);
    r
}

fn empty((x, y): Point) -> bool {
    if Some(unsafe { WindowFromPoint(POINT { x, y }) }) != listview() || buttons_down() {
        return false;
    }
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let _ = tx.send(bare((x, y)));
        if com {
            unsafe { CoUninitialize() };
        }
    });
    let began = now_ms();
    let bare = rx.recv_timeout(KNOWN) == Ok(true);
    crate::perf::mark("lasso.bare", bare as isize, now_ms() - began);
    bare
}

fn ask(p: Option<Play>) -> bool {
    let (what, at) = match p {
        Some(Play::Click) => (0, 0),
        Some(Play::Draw((x, y))) => (1, (x as i64) << 32 | y as u32 as i64),
        Some(Play::Drop) => (2, 0),
        None => return false,
    };
    unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_PLAY, WPARAM(what), LPARAM(at as isize)) }.is_ok()
}

pub fn heard(m: u32, e: &MSLLHOOKSTRUCT) -> bool {
    if e.dwExtraInfo & 0xFFFF_FF00 == FINGER {
        return false;
    }
    let at = (e.pt.x, e.pt.y);
    match m {
        WM_MOUSEMOVE => {
            if !SWAP.get().idle() {
                let reach = |i| unsafe { GetSystemMetrics(i) };
                ask(turn(|s| s.moved(at, (reach(SM_CXDRAG), reach(SM_CYDRAG)))));
            }
            false
        }
        WM_RBUTTONDOWN => {
            if SWAP.get() == Swap::Drawn {
                ask(turn(Swap::release));
            }
            let spot = (!keys_held() && empty(at)).then_some(at);
            BUSY.store(spot.is_some(), SeqCst);
            turn(|s| s.press(spot))
        }
        WM_RBUTTONUP => ask(turn(Swap::release)),
        WM_LBUTTONDOWN => {
            over();
            false
        }
        _ => false,
    }
}

pub fn play(m: &MSG) {
    if m.message != WM_PLAY {
        return;
    }
    let at = m.lParam.0 as i64;
    let done = match m.wParam.0 {
        0 => menu_click(),
        1 => {
            FROM.store(at, SeqCst);
            main_down(((at >> 32) as i32, at as i32))
        }
        _ => main_up(),
    };
    if !done {
        crate::report::log(&format!("Windows refused a click made for the desktop ({})", m.wParam.0));
    }
    if m.wParam.0 != 1 {
        BUSY.store(false, SeqCst);
    }
    crate::perf::flush();
}

pub fn leave() {
    if turn(Swap::release) == Some(Play::Drop) {
        main_up();
    }
    BUSY.store(false, SeqCst);
}
