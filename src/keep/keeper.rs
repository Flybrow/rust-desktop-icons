use super::{inject::Push, live};
use crate::{
    app::{change, with},
    domain::pins::{key, keys},
    report,
    shell::{
        self,
        hide::{Desk, listview},
    },
    tray,
    win::{buttons_down, process_of},
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

pub const TICK: usize = tray::timers::KEEP_TICK;
pub const SOON: usize = tray::timers::KEEP_SOON;
const TICK_MS: u32 = 3000;
const SOON_MS: u32 = 30;
const RETRY_MS: u32 = 250;
const ABSENT_MS: u32 = 100;
const ABSENT_TRIES: u8 = 50;

const TRIES: u8 = 8;

type Reveal = (Vec<PathBuf>, (i32, i32), u8);

thread_local! {
    static HOOK: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
    static QUEUED: Cell<bool> = const { Cell::new(false) };
    static STACK: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static COVER: Cell<Option<RECT>> = const { Cell::new(None) };
    static PUSHED: RefCell<Vec<PathBuf>> = const { RefCell::new(vec![]) };
    static REVEAL: RefCell<Option<Reveal>> = const { RefCell::new(None) };
    static DONE: Cell<Option<u64>> = const { Cell::new(None) };
    static STACKED: Cell<Option<u64>> = const { Cell::new(None) };
    static ABSENT: Cell<u8> = const { Cell::new(0) };
}

fn stacked_now() -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    pins()?.hash(&mut h);
    crate::fence::footprints().iter().for_each(|r| (r.left, r.top, r.right, r.bottom).hash(&mut h));
    Some(h.finish())
}

fn pins() -> Option<u64> {
    use std::hash::{Hash, Hasher};
    with(|a| {
        let mut h = std::hash::DefaultHasher::new();
        a.cfg.keep_on_desktop.hash(&mut h);
        a.cfg.fences.iter().flat_map(|f| &f.tabs).flat_map(|t| &t.pins).for_each(|p| p.path.hash(&mut h));
        h.finish()
    })
}

pub fn tick() {
    if DONE.get().is_some() && DONE.get() == pins() && super::inject::same_view() {
        return;
    }
    let watched = HOOK.get().0 != 0 && listview().is_some_and(|l| l.0 as isize == HOOK.get().1);
    if watched && STACKED.get().is_some() && STACKED.get() == stacked_now() && !super::inject::retry_due() {
        return;
    }
    apply();
}

fn union(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    if h.0 as isize == HOOK.get().1 && !QUEUED.replace(true) {
        soon();
    }
}

pub fn wake() {
    let _ = tray::hwnd().map(|t| unsafe { PostMessageW(Some(t), WM_TIMER, WPARAM(SOON), LPARAM(0)) });
}

fn unhook() {
    let (hook, _) = HOOK.replace((0, 0));
    if hook != 0 {
        let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(hook as _)) };
    }
}

fn hook() {
    let Some(lv) = listview() else { return unhook() };
    let (cur, view) = HOOK.get();
    if cur != 0 && view == lv.0 as isize {
        return;
    }
    unhook();
    let (pid, tid) = process_of(lv);
    if tid == 0 {
        return;
    }
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let h = unsafe { SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(event), pid, tid, flags) };
    HOOK.set((h.0 as isize, lv.0 as isize));
}

use tray::timers::set as timer;

pub fn soon() {
    after(SOON_MS);
}

pub fn after(ms: u32) {
    timer(SOON, Some(ms));
}

pub fn show_at(paths: Vec<PathBuf>, at: (i32, i32)) {
    if live() {
        REVEAL.set(Some((paths, at, TRIES)));
        apply();
    }
}

fn revealed() {
    let Some((paths, at, tries)) = REVEAL.take() else { return };
    let listed = Desk::open().is_some_and(|d| d.show_at(&paths, at));
    if !listed && tries > 0 {
        REVEAL.set(Some((paths, at, tries - 1)));
        timer(SOON, Some(RETRY_MS));
    }
}

fn let_go() {
    timer(TICK, (!super::inject::stop()).then_some(TICK_MS));
}

pub fn apply() {
    crate::perf::mark("keep.apply", 0, 0.);
    DONE.set(None);
    STACKED.set(None);
    timer(SOON, None);
    QUEUED.set(false);
    if buttons_down() {
        return timer(SOON, Some(RETRY_MS));
    }
    if with(|a| a.cfg.keep_on_desktop) == Some(true) {
        super::reconcile();
    }
    let Some(paths) = with(|a| a.cfg.keep_on_desktop.then(|| a.cfg.pinned())).flatten().filter(|_| live()) else {
        revealed();
        return let_go();
    };
    timer(TICK, Some(TICK_MS));
    let pushed = super::inject::push(&paths);
    ABSENT.set(if matches!(pushed, Push::Absent) { ABSENT.get().saturating_add(1) } else { 0 });
    let paths = match pushed {
        Push::Done(n) if n >= paths.len() => {
            DONE.set(pins());
            uncover_freed(paths);
            unstack();
            return revealed();
        }
        Push::Done(n) => paths[n..].to_vec(),
        Push::Pending => return,
        Push::Absent => return timer(SOON, (ABSENT.get() < ABSENT_TRIES).then_some(ABSENT_MS)),
        Push::Failed => paths,
    };
    hook();
    let ready = Desk::open().filter(|_| HOOK.get().0 != 0);
    let Some(d) = ready else { return timer(SOON, Some(RETRY_MS)) };
    if let Some(f) = d.flags().filter(|_| with(|a| a.cfg.desk_flags.is_none()) == Some(true)) {
        change(|c| c.desk_flags = Some(f));
    }
    match d.sync(&paths, STACK.get(), &crate::fence::footprints()) {
        Some((stack, r)) => {
            let moved = STACK.replace(Some(stack)).is_some_and(|p| p != stack);
            let old = COVER.replace(Some(r)).filter(|_| moved);
            super::cover::show(old.map_or(r, |o| union(o, r)));
            if old.is_some() {
                timer(SOON, Some(RETRY_MS));
            } else {
                STACKED.set(stacked_now());
            }
        }
        None => {
            COVER.set(None);
            super::cover::hide();
        }
    }
    revealed();
}

fn uncover_freed(paths: Vec<PathBuf>) {
    let hidden = keys(&paths);
    let aimed = REVEAL.with_borrow(|r| keys(r.iter().flat_map(|r| &r.0)));
    let mut freed = PUSHED.replace(paths);
    freed.retain(|p| ![&hidden, &aimed].iter().any(|k| k.contains(&key(p))) && shell::on_desktop(p).is_some() && p.exists());
    if !freed.is_empty() {
        crate::rules::uncover_soon(freed);
    }
}

fn unstack() {
    unhook();
    super::cover::hide();
    STACK.set(None);
    COVER.set(None);
    let Some(flags) = with(|a| a.cfg.desk_flags).flatten().filter(|_| live()) else { return };
    let Some(d) = Desk::open() else { return report::log("cannot reach the desktop view to show hidden icons") };
    d.sync(&[], None, &[]);
    d.set_flags(flags);
    change(|c| c.desk_flags = None);
}

pub fn shutdown() {
    if STACK.get().is_some() {
        unstack();
    }
}

pub fn restore() {
    timer(SOON, None);
    let_go();
    unstack();
}
