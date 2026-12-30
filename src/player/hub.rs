use super::{
    ARG,
    orders::{News, Order, line, read},
};
use crate::{mail, tray, win::silent};
use std::{
    cell::{Cell, RefCell},
    io::{BufRead, BufReader, Write},
    os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle},
    process::{Child, Stdio},
    sync::mpsc::{Sender, channel},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE},
    System::Threading::GetCurrentProcess,
    UI::WindowsAndMessaging::WM_APP,
};

pub const WM_PLAYER: u32 = WM_APP + 27;
const FAREWELL: Duration = Duration::from_millis(1500);

pub enum Heard {
    News(u64, News),
    Surface(u64, OwnedHandle),
    Gone(u64),
    Extra(super::extra::Fetch),
}

struct Hub {
    child: Child,
    to: Sender<String>,
}

thread_local! {
    static HUB: RefCell<Option<Hub>> = const { RefCell::new(None) };
    static TURN: Cell<u64> = const { Cell::new(0) };
}

fn ours(from: &OwnedHandle, theirs: isize) -> Option<OwnedHandle> {
    let mut out = HANDLE::default();
    unsafe {
        let (from, me) = (HANDLE(from.as_raw_handle()), GetCurrentProcess());
        DuplicateHandle(from, HANDLE(theirs as _), me, &mut out, 0, false, DUPLICATE_SAME_ACCESS).ok()?;
        Some(OwnedHandle::from_raw_handle(out.0))
    }
}

fn start(turn: u64) -> Option<Hub> {
    let tray = tray::hwnd()?.0 as isize;
    let post = move |h: Heard| mail::post(windows::Win32::Foundation::HWND(tray as _), WM_PLAYER, h);
    let run = || {
        let exe = std::env::current_exe()?;
        silent(exe).arg(ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
    };
    let mut child = run().map_err(|e| crate::report::log(&format!("player: {e}"))).ok()?;
    let (mut input, output, process) = (child.stdin.take()?, child.stdout.take()?, child.as_handle().try_clone_to_owned().ok()?);
    let (to, orders) = channel::<String>();
    thread::spawn(move || orders.iter().take_while(|l| input.write_all(l.as_bytes()).and_then(|_| input.flush()).is_ok()).count());
    thread::spawn(move || {
        for l in BufReader::new(output).lines().map_while(Result::ok) {
            match read(&l) {
                Some((id, News::Surface(h))) => _ = ours(&process, h).map(|h| post(Heard::Surface(id, h))),
                Some((id, n)) => _ = post(Heard::News(id, n)),
                None => {}
            }
        }
        post(Heard::Gone(turn));
    });
    Some(Hub { child, to })
}

pub fn send(id: u64, order: &Order) {
    let l = line(id, order);
    let _ = HUB.try_with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_some_and(|h| h.to.send(l.clone()).is_ok()) || !matches!(order, Order::Open(_)) {
            return;
        }
        TURN.set(TURN.get() + 1);
        *h = start(TURN.get());
        if let Some(h) = h.as_ref() {
            let _ = h.to.send(l);
        }
    });
}

pub fn gone(turn: u64) -> Option<bool> {
    let mut h = if turn == TURN.get() { HUB.take() } else { None }?;
    Some(h.child.wait().is_ok_and(|s| s.success()))
}

pub fn stop() {
    let Some(Hub { mut child, to }) = HUB.take() else { return };
    drop(to);
    let began = Instant::now();
    while began.elapsed() < FAREWELL {
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
}
