use super::{super::press, State, active, control, current, deck, float, menu, show, slides::step};
use crate::{
    domain::{
        media::{
            Source,
            border::Area,
            spots::{self, within},
        },
        pick::notches,
    },
    fence::{render, snap, to_screen, view},
    shell,
    win::{dragged, scale},
};
use std::path::Path;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const JUMP: f64 = 5.;
pub(in crate::fence) const SHUT: i32 = 2;

pub(in crate::fence) fn arrows(h: HWND) -> Option<[Area; 2]> {
    let many = show(h, |s| s.count > 1 && s.state == State::Shown && s.film.is_none()) == Some(true);
    many.then(|| spots::arrows(super::opening(h)?, |v| scale(h, v))).flatten()
}

fn arrow(h: HWND, p: (i32, i32)) -> i32 {
    match (float::corner(h), arrows(h)) {
        (Some(c), _) if within(c, p) => SHUT,
        (_, Some([a, _])) if within(a, p) => -1,
        (_, Some([_, b])) if within(b, p) => 1,
        _ => 0,
    }
}

fn button(h: HWND, which: i32) {
    if which == SHUT { float::shut(h) } else { step(h, which) }
}

fn drag(h: HWND, at: (i32, i32)) {
    if snap::fixed(h) {
        return;
    }
    let lp = LPARAM((at.1 as u16 as isize) << 16 | at.0 as u16 as isize);
    snap::press(h, at, || unsafe { DefWindowProcW(h, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), lp) });
}

pub(in crate::fence) fn down(h: HWND, p: (i32, i32)) -> bool {
    if !active(h) {
        return false;
    }
    press::begin(h);
    if deck::press(h, p) {
        return true;
    }
    if arrow(h, p) != 0 {
        button(h, arrow(h, p));
        return true;
    }
    let at = to_screen(h, p);
    if dragged(h, at) {
        drag(h, at);
    } else if show(h, |s| s.state == State::Empty) == Some(true) {
        crate::undo::step(|| super::add::files(h));
    } else if control::played(h) {
        control::toggle(h);
    } else if !press::double(h, false) {
        open(h);
    }
    true
}

pub(in crate::fence) fn double(h: HWND, p: (i32, i32)) -> bool {
    if !active(h) {
        return false;
    }
    if deck::press(h, p) {
        return true;
    }
    match arrow(h, p) {
        0 if control::played(h) => {
            control::toggle(h);
            float::full(h);
        }
        0 if press::double(h, false) => open(h),
        0 => {}
        which => button(h, which),
    }
    true
}

pub(super) fn open(h: HWND) {
    match current(h) {
        Some(Source::File(p)) => shell::open(&p),
        Some(Source::Link(l)) => shell::open(Path::new(&l.url)),
        None => {}
    }
}

pub(in crate::fence) fn track(h: HWND, p: Option<(i32, i32)>) -> bool {
    if !active(h) {
        return false;
    }
    if control::decked(h) {
        match p {
            Some(p) => deck::stir(h, p),
            None => deck::leave(h),
        }
        return true;
    }
    let hot = p.map_or(0, |p| arrow(h, p));
    let lit = p.is_some() && (arrows(h).is_some() || float::corner(h).is_some());
    if view(h, |v| std::mem::replace(&mut v.arrow, (lit, hot)) != (lit, hot)) == Some(true) {
        view(h, |v| v.frame = None);
        render(h);
    }
    true
}

pub(in crate::fence) fn wheel(h: HWND, turn: i32) -> bool {
    if !active(h) {
        return false;
    }
    let by = view(h, |v| notches(&mut v.zoom, turn, 120)).unwrap_or(0);
    let alone = show(h, |s| s.count < 2) == Some(true);
    if by != 0 && control::decked(h) && (alone || deck::hit(h, crate::fence::cursor(h)).is_some()) {
        control::louder(h, by);
    } else if by != 0 {
        step(h, -by);
    }
    true
}

fn film_key(h: HWND, k: VIRTUAL_KEY, ctrl: bool) -> bool {
    match k {
        _ if ctrl => return false,
        VK_SPACE | VK_K | VK_MEDIA_PLAY_PAUSE => control::toggle(h),
        VK_LEFT => return control::skip(h, -JUMP),
        VK_RIGHT => return control::skip(h, JUMP),
        VK_UP => control::louder(h, 1),
        VK_DOWN => control::louder(h, -1),
        VK_M => control::mute(h),
        VK_F => float::full(h),
        _ => return false,
    }
    true
}

pub(in crate::fence) fn key(h: HWND, k: VIRTUAL_KEY, (ctrl, shift): (bool, bool)) -> bool {
    if !active(h) {
        return false;
    }
    if control::played(h) && film_key(h, k, ctrl) {
        return true;
    }
    match k {
        VK_ESCAPE if float::escape(h) => {}
        VK_F11 => float::full(h),
        VK_LEFT | VK_UP | VK_PRIOR => step(h, -1),
        VK_RIGHT | VK_DOWN | VK_NEXT | VK_SPACE => step(h, 1),
        VK_RETURN => open(h),
        VK_DELETE => menu::remove(h),
        VK_F2 => super::super::edit::title(h),
        VK_C if ctrl => {
            if let Some(Source::File(p)) = current(h) {
                super::super::keys::copy(&[p], false);
            }
        }
        VK_V if ctrl => return false,
        VK_TAB if ctrl => return false,
        VK_F5 | VK_BACK | VK_ESCAPE => return false,
        VK_APPS | VK_F10 if k == VK_APPS || shift => return false,
        _ => {}
    }
    true
}
