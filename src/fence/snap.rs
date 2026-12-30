use super::{group, guides, items, layout, media, metrics, read, view};
use crate::{
    app::with,
    domain::{Fence, snap},
    win::*,
};
use windows::Win32::{
    Foundation::*,
    UI::{
        Input::KeyboardAndMouse::VK_MENU,
        WindowsAndMessaging::{
            SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT, WMSZ_LEFT, WMSZ_RIGHT,
            WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT,
        },
    },
};

const DIST: i32 = 16;
const GAP: i32 = 12;

fn get(lp: LPARAM) -> snap::Rect {
    let r = unsafe { &*(lp.0 as *const RECT) };
    [r.left, r.top, r.right, r.bottom]
}

fn set(lp: LPARAM, [left, top, right, bottom]: snap::Rect) {
    unsafe { *(lp.0 as *mut RECT) = RECT { left, top, right, bottom } };
}

fn area(r: snap::Rect) -> snap::Rect {
    let a = work_area(&RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] });
    [a.left, a.top, a.right, a.bottom]
}

fn others(h: HWND) -> Vec<snap::Rect> {
    let (mates, up) = (group::mates(h), media::afloat(h));
    items::windows()
        .into_iter()
        .filter(|w| !up && *w != h && !media::afloat(*w) && !mates.contains(w) && crate::win::visible(*w))
        .map(window_rect)
        .map(|r| [r.left, r.top, r.right, r.bottom])
        .collect()
}

pub(super) fn fixed(h: HWND) -> bool {
    media::filled(h) || with(|a| a.fence_of(h).map(|f| f.id).map(|id| a.cfg.immovable(id))).flatten() == Some(true)
}

fn free() -> bool {
    key_down(VK_MENU)
}

fn anchor(h: HWND, at: (i32, i32)) -> ([i32; 4], (i32, i32)) {
    let r = window_rect(h);
    ([r.left, r.top, r.right, r.bottom], at)
}

pub(super) fn press(h: HWND, at: (i32, i32), f: impl FnOnce() -> LRESULT) -> LRESULT {
    let start = anchor(h, at);
    view(h, |v| v.drag = Some(start));
    let out = f();
    end(h);
    out
}

pub(super) fn begin(h: HWND) {
    let start = anchor(h, cursor_pos());
    view(h, |v| v.drag = v.drag.or(Some(start)));
    group::grab(h);
}

pub(super) fn end(h: HWND) {
    let drag = view(h, |v| v.drag.take().filter(|_| !std::mem::take(&mut v.stretch))).flatten();
    guides::hide();
    let base = drag.and_then(|(start, _)| resting(h, start));
    let r = window_rect(h);
    if let Some((x, y)) = base.map(|b| (b[0], b[1]))
        && (r.left, r.top) == drag.map_or((x, y), |(s, _)| (s[0], s[1]))
        && (r.left, r.top) != (x, y)
    {
        let _ = unsafe { SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    let r = window_rect(h);
    group::release(base.map_or((0, 0), |b| (r.left - b[0], r.top - b[1])));
    view(h, |v| v.shift = (0, 0));
}

fn resting(h: HWND, start: snap::Rect) -> Option<snap::Rect> {
    let f = super::fence_of(h)?;
    let r = window_rect(h);
    let (was, now) = ((start[2] - start[0], start[3] - start[1]), (r.right - r.left, r.bottom - r.top));
    let ((x0, y0), (x, y)) = (layout::origin(h, &f, was), layout::origin(h, &f, now));
    let (x, y) = (start[0] + x - x0, start[1] + y - y0);
    Some([x, y, x + now.0, y + now.1])
}

pub(super) fn moving(h: HWND, lp: LPARAM) {
    let drag = with(|a| a.view(h).and_then(|v| v.drag)).flatten();
    let base = drag.and_then(|(start, _)| resting(h, start)).unwrap_or(get(lp));
    let r = drag.map_or(base, |(_, c0)| snap::follow(base, c0, message_pos()));
    let (out, lines) = if free() { (r, vec![]) } else { snap::moving(r, area(r), &others(h), scale(h, DIST), scale(h, GAP)) };
    set(lp, out);
    let by = (out[0] - base[0], out[1] - base[1]);
    view(h, |v| v.shift = by);
    group::follow(by);
    if free() { guides::hide() } else { guides::show(h, &lines) }
}

fn grid(h: HWND, r: snap::Rect, sides: [bool; 4], a: snap::Rect) -> (Option<i32>, Option<i32>) {
    let shape = |f: &Fence| (f.vertical, f.auto_height(), f.mode() != crate::domain::columns::Mode::Icons);
    let Some((vertical, auto, list)) = read(h, |f| f.active().media.is_none().then(|| shape(f))).flatten() else {
        return (None, None);
    };
    let (cell, open) = (metrics(h).0, view(h, |v| v.unroll >= 1.) == Some(true));
    let room = |i: usize| if sides[i] { r[i + 2] - a[i] } else { a[i + 2] - r[i] };
    let along =
        |i: usize| (!list && !(vertical && auto)).then(|| snap::grid_len(r[i + 2] - r[i], 0, cell, scale(h, Fence::MIN.0), room(i)));
    let head = if vertical { 0 } else { super::modes::head(h) };
    let across = |i: usize| {
        (open && !if vertical { list } else { auto }).then(|| {
            snap::grid_len(r[i + 2] - r[i], layout::chrome(h, vertical) + layout::outside(h) + head, cell, layout::bar(h), room(i))
        })
    };
    if vertical { (across(0), along(1)) } else { (along(0), across(1)) }
}

fn shaped(h: HWND, r: snap::Rect, sides: [bool; 4]) -> Option<snap::Rect> {
    let (w, ht) = media::shape(h, (r[2] - r[0], r[3] - r[1]), sides[0] || sides[2])?;
    Some(snap::resize(r, [sides[0], sides[1], !sides[0], !sides[1]], (Some(w), Some(ht))))
}

pub(super) fn sizing(h: HWND, wp: WPARAM, lp: LPARAM) {
    view(h, |v| v.stretch = true);
    if free() {
        return guides::hide();
    }
    let e = wp.0 as u32;
    let sides = [
        matches!(e, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT),
        matches!(e, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT),
        matches!(e, WMSZ_RIGHT | WMSZ_TOPRIGHT | WMSZ_BOTTOMRIGHT),
        matches!(e, WMSZ_BOTTOM | WMSZ_BOTTOMLEFT | WMSZ_BOTTOMRIGHT),
    ];
    let a = area(get(lp));
    let r = snap::sizing(get(lp), a, scale(h, DIST), sides);
    let r = snap::resize(r, sides, grid(h, r, sides, a));
    let r = shaped(h, r, sides).unwrap_or(r);
    set(lp, r);
    guides::show(h, &snap::guides(r, &others(h), scale(h, GAP)));
}
