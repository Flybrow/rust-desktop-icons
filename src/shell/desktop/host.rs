use crate::{
    layered::Dib,
    win::{paint_source, window_rect},
};
use std::sync::{
    Condvar, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::thread;
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{CreateCompatibleDC, DeleteDC, GdiFlush, SelectObject},
    Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
    UI::WindowsAndMessaging::PW_RENDERFULLCONTENT,
};

use super::Rect;

const LIVE: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT);

struct Buf {
    dib: Dib,
    w: i32,
    h: i32,
}

unsafe impl Send for Buf {}

struct Host {
    bufs: [Option<Buf>; 2],
    front: usize,
    hwnd: isize,
    x: i32,
    y: i32,
    hash: u64,
}

static HOST: Mutex<Host> = Mutex::new(Host { bufs: [None, None], front: 0, hwnd: 0, x: 0, y: 0, hash: 0 });
static STAMP: AtomicU64 = AtomicU64::new(0);
static WATCH: AtomicBool = AtomicBool::new(false);
static RUN: AtomicBool = AtomicBool::new(false);
static WAKE: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

pub fn watch(on: bool) {
    WATCH.store(on, Ordering::Release);
    if on {
        start();
        WAKE.1.notify_one();
    }
}

pub fn stamp() -> u64 {
    STAMP.load(Ordering::Acquire)
}

pub(super) fn crop(rect: Rect) -> Option<Vec<u32>> {
    if WATCH.load(Ordering::Acquire) {
        start();
        if let Some(px) = cut_front(rect).filter(|p| live_ok(p, (rect.2, rect.3))) {
            return Some(px);
        }
    }
    grab_once(rect)
}

fn start() {
    if RUN.swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(run);
}

fn run() {
    let mut idle = 0u8;
    loop {
        if !WATCH.load(Ordering::Acquire) {
            let guard = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
            let _ = WAKE.1.wait_timeout(guard, std::time::Duration::from_millis(250));
            idle = 0;
            continue;
        }
        match publish() {
            Some(true) => idle = 0,
            Some(false) => {
                idle = idle.saturating_add(1);
                if idle > 2 {
                    thread::sleep(std::time::Duration::from_millis(40));
                }
            }
            None => thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

fn publish() -> Option<bool> {
    let back = {
        let host = HOST.lock().ok()?;
        1 - host.front
    };
    let (hwnd, x, y, hash) = paint_back(back)?;
    let mut host = HOST.lock().ok()?;
    let changed = hash != host.hash || host.hwnd == 0;
    if changed {
        host.front = back;
        host.hash = hash;
        host.hwnd = hwnd;
        host.x = x;
        host.y = y;
        STAMP.fetch_add(1, Ordering::AcqRel);
    }
    Some(changed)
}

fn paint_back(back: usize) -> Option<(isize, i32, i32, u64)> {
    let hwnd = paint_source()?;
    let r = window_rect(hwnd);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w < 1 || h < 1 {
        return None;
    }
    let mut buf = {
        let mut host = HOST.lock().ok()?;
        host.bufs[back].take().filter(|b| b.w == w && b.h == h)
    }
    .or_else(|| Some(Buf { dib: Dib::new(w, h)?, w, h }))?;
    let ok = print(hwnd, &mut buf.dib) && live_ok(buf.dib.bits(), (w, h));
    let hashed = ok.then(|| hash(buf.dib.bits()));
    if let Ok(mut host) = HOST.lock() {
        host.bufs[back] = Some(buf);
    }
    hashed.map(|hash| (hwnd.0 as isize, r.left, r.top, hash))
}

fn grab_once(rect: Rect) -> Option<Vec<u32>> {
    let hwnd = paint_source()?;
    let r = window_rect(hwnd);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let mut dib = Dib::new(w, h)?;
    if !print(hwnd, &mut dib) || !live_ok(dib.bits(), (w, h)) {
        return None;
    }
    cut(&Shot { x: r.left, y: r.top, w, h, px: dib.bits() }, rect).filter(|p| live_ok(p, (rect.2, rect.3)))
}

fn cut_front(rect: Rect) -> Option<Vec<u32>> {
    let host = HOST.lock().ok()?;
    let buf = host.bufs[host.front].as_ref()?;
    if host.hwnd == 0 {
        return None;
    }
    cut(&Shot { x: host.x, y: host.y, w: buf.w, h: buf.h, px: buf.dib.bits() }, rect)
}

fn print(hwnd: HWND, dib: &mut Dib) -> bool {
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return false;
        }
        let old = SelectObject(dc, dib.bmp.into());
        let ok = PrintWindow(hwnd, dc, LIVE).as_bool();
        let _ = GdiFlush();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        ok
    }
}

pub(super) fn live_ok(px: &[u32], (w, h): (i32, i32)) -> bool {
    let step = ((w * h) / 64).max(1) as usize;
    px.iter().step_by(step).any(|&p| p & 0x00FF_FFFF != 0)
}

fn hash(px: &[u32]) -> u64 {
    px.iter().step_by(32).fold(0xcbf2_9ce4_8422_2325, |h, p| h.wrapping_mul(0x100_0000_01b3) ^ u64::from(*p))
}

struct Shot<'a> {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    px: &'a [u32],
}

fn cut(s: &Shot<'_>, (x, y, w, h): Rect) -> Option<Vec<u32>> {
    let (w, h) = (w.max(1), h.max(1));
    let mut out = vec![0u32; (w * h) as usize];
    for row in 0..h {
        let sy = y + row - s.y;
        if sy < 0 || sy >= s.h {
            continue;
        }
        let sx = x - s.x;
        if sx >= s.w || sx + w <= 0 {
            continue;
        }
        let (dst0, src0, n) =
            if sx < 0 { ((-sx) as usize, 0usize, (w + sx) as usize) } else { (0usize, sx as usize, (s.w - sx).min(w) as usize) };
        let src = (sy * s.w) as usize + src0;
        let dst = (row * w) as usize + dst0;
        out[dst..dst + n].copy_from_slice(&s.px[src..src + n]);
    }
    Some(out)
}

#[cfg(test)]
pub(super) fn cut_test(x: i32, y: i32, w: i32, h: i32, px: &[u32], rect: Rect) -> Option<Vec<u32>> {
    cut(&Shot { x, y, w, h, px }, rect)
}
