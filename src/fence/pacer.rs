use crate::{
    domain::beat::Beat,
    win::{Refresh, now_ms},
};
use std::{
    cell::Cell,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};
use windows::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
    Media::{timeBeginPeriod, timeEndPeriod},
    System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentThread, GetThreadPriority, INFINITE, SetThreadPriority,
        SetWaitableTimer, THREAD_PRIORITY, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS, WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub(super) const WM_FRAME: u32 = WM_APP + 9;
const LATE_MS: f64 = 50.;

struct State {
    fences: Vec<(isize, bool)>,
    running: bool,
}

static STATE: Mutex<State> = Mutex::new(State { fences: vec![], running: false });
static AT: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static CALM: Cell<Option<i32>> = const { Cell::new(None) };
}

fn hurry(on: bool) {
    let me = unsafe { GetCurrentThread() };
    match (on, CALM.get()) {
        (true, None) => {
            CALM.set(Some(unsafe { GetThreadPriority(me) }));
            let _ = unsafe { SetThreadPriority(me, THREAD_PRIORITY_HIGHEST) };
        }
        (false, Some(p)) => {
            CALM.set(None);
            let _ = unsafe { SetThreadPriority(me, THREAD_PRIORITY(p)) };
        }
        _ => {}
    }
}

fn run(h: HWND) {
    hurry(true);
    let timer = unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }
        .or_else(|_| unsafe { CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0) });
    let screen = Refresh::of(h);
    let mut beat = Beat::new(now_ms(), screen.ms, screen.beam());
    crate::perf::mark("period", 0, screen.ms);
    unsafe { timeBeginPeriod(1) };
    loop {
        let due = -(((beat.due - now_ms()) * 10_000.) as i64).max(5_000);
        match &timer {
            Ok(t) if unsafe { SetWaitableTimer(*t, &due, 0, None, None, false) }.is_ok() => {
                unsafe { WaitForSingleObject(*t, INFINITE) };
            }
            _ => thread::sleep(std::time::Duration::from_micros(-due as u64 / 10)),
        }
        let at = beat.turn(now_ms(), screen.beam());
        let Ok(mut s) = STATE.lock() else { break };
        if s.fences.is_empty() {
            s.running = false;
            AT.store(0, Ordering::Relaxed);
            break;
        }
        AT.store(at.to_bits(), Ordering::Relaxed);
        for (h, pending) in s.fences.iter_mut().filter(|f| !f.1) {
            *pending = unsafe { PostMessageW(Some(HWND(*h as _)), WM_FRAME, WPARAM(0), LPARAM(0)) }.is_ok();
        }
    }
    unsafe { timeEndPeriod(1) };
    if let Ok(t) = timer {
        let _ = unsafe { CloseHandle(t) };
    }
    crate::perf::flush();
}

pub(super) fn now() -> f64 {
    let (t, at) = (now_ms(), f64::from_bits(AT.load(Ordering::Relaxed)));
    if (0. ..LATE_MS).contains(&(t - at)) { at } else { t }
}

pub(super) fn join(h: HWND) {
    let Ok(mut s) = STATE.lock() else { return };
    if !s.fences.iter().any(|f| f.0 == h.0 as isize) {
        s.fences.push((h.0 as isize, false));
    }
    hurry(true);
    if !std::mem::replace(&mut s.running, true) {
        let first = h.0 as isize;
        thread::spawn(move || run(HWND(first as _)));
    }
}

pub(super) fn busy() -> bool {
    STATE.lock().is_ok_and(|s| !s.fences.is_empty())
}

pub(super) fn leave(h: HWND) -> bool {
    let Ok(mut s) = STATE.lock() else { return true };
    s.fences.retain(|f| f.0 != h.0 as isize);
    if s.fences.is_empty() {
        hurry(false);
    }
    s.fences.is_empty()
}

#[cfg(test)]
pub(super) fn joined(h: HWND) -> bool {
    STATE.lock().unwrap().fences.iter().any(|f| f.0 == h.0 as isize)
}

pub(super) fn ticked(h: HWND) {
    if let Ok(mut s) = STATE.lock() {
        s.fences.iter_mut().filter(|f| f.0 == h.0 as isize).for_each(|f| f.1 = false);
    }
}
