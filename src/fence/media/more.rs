use super::{active, reel, say};
use crate::{
    app::with,
    fence::hwnds,
    i18n::T,
    player::extra::{self, Fetch},
    report,
};
use std::cell::Cell;
use windows::Win32::Foundation::HWND;

thread_local! {
    static AT: Cell<Option<u32>> = const { Cell::new(None) };
}

pub(super) fn at() -> Option<u32> {
    AT.get()
}

pub(super) fn offer(h: HWND) {
    if AT.get().is_some() {
        return;
    }
    if extra::exe().is_some() {
        return say::again(h);
    }
    if report::confirm(h, T::PlayerAsk) && AT.get().is_none() {
        AT.set(Some(0));
        extra::fetch();
        redraw();
    }
}

fn redraw() {
    hwnds().into_iter().filter(|h| active(*h)).for_each(reel::redraw);
}

pub(super) fn heard(f: Fetch) {
    AT.set(if let Fetch::At(n) = f { Some(n) } else { None });
    if let Fetch::Done = f {
        with(|a| a.shows.values_mut().filter(|s| s.reel.as_ref().is_some_and(|r| r.helped())).for_each(|s| s.extra()));
        reel::watch_soon();
    }
    redraw();
    if let Fetch::Failed(why) = f {
        report::alert(T::PlayerFailed, &why);
    }
}
