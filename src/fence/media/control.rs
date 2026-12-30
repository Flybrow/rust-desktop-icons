use super::{add, deck, float, reel, show, tab};
use crate::{
    app::{edit, with},
    domain::media::{Play, Source, deck::louder as step},
    player::Order,
    win::cursor_pos,
};
use windows::Win32::Foundation::HWND;

pub(super) fn film(h: HWND) -> Option<Source> {
    show(h, |s| s.film.clone()).flatten()
}

pub(super) fn played(h: HWND) -> bool {
    show(h, |s| s.film.is_some()) == Some(true)
}

pub(super) fn decked(h: HWND) -> bool {
    show(h, |s| s.film.is_some() && !s.page()) == Some(true)
}

fn play<R>(h: HWND, f: impl FnOnce(&mut Play) -> R) -> Option<R> {
    let (id, _) = tab(h)?;
    with(|a| reel::media(a, id).map(|m| f(&mut m.play))).flatten()
}

pub(super) fn toggle(h: HWND) {
    if let Some(fault) = show(h, |s| s.reel.as_ref().and_then(|r| r.fault())).flatten() {
        play(h, |p| p.paused = false);
        return super::say::answer(h, fault);
    }
    let resting = show(h, |s| (s.reel.is_none(), s.asked = true).0) == Some(true);
    if resting && float::cramped(h) {
        return crate::undo::step(|| add::grow(h, cursor_pos().into()));
    }
    play(h, |p| p.paused ^= true);
    edit(|_| {});
    reel::watch();
    deck::refresh(h);
    if resting {
        reel::redraw(h);
    }
}

pub(super) fn seek(h: HWND, to: f64) {
    play(h, |p| p.pos = to);
    let open = show(h, |s| s.reel.as_mut().map(|r| r.jump(to))).flatten().is_some();
    if !open {
        reel::peek(h);
    }
    deck::refresh(h);
}

pub(super) fn skip(h: HWND, by: f64) -> bool {
    let at = show(h, |s| s.reel.as_ref().and_then(|r| Some((r.time, r.len?)))).flatten();
    if let Some((t, len)) = at {
        seek(h, (t + by).min(len).max(0.));
    }
    at.is_some()
}

fn sound(h: HWND, f: impl FnOnce(&mut Play)) {
    let now = play(h, |p| {
        f(p);
        (p.volume, p.muted)
    });
    if let Some((volume, muted)) = now {
        show(h, |s| s.reel.iter().for_each(|r| r.send(&Order::Sound(volume, muted))));
        let text = if muted { "0 %".into() } else { format!("{volume} %") };
        deck::hint(h, text);
    }
}

pub(super) fn mute(h: HWND) {
    sound(h, |p| {
        (p.volume, p.muted) = if p.muted || p.volume == 0 { (if p.volume == 0 { 50 } else { p.volume }, false) } else { (p.volume, true) };
    });
    edit(|_| {});
    reel::watch_soon();
}

pub(super) fn louder(h: HWND, by: i32) {
    sound(h, |p| (p.volume, p.muted) = step(p.volume, p.muted, by));
}
