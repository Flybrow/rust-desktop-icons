use super::super::cell::{self, Cell};
use crate::{
    app::View,
    domain::{motion::Look, privacy::Mask, side::Geo},
    layered::{ACCENT, measure},
    render::{Canvas, flat, premul},
};
use windows::Win32::Graphics::Gdi::HFONT;

pub(super) struct Ctx<'a> {
    pub shape: Cell,
    pub icon: i32,
    pub ink: u32,
    pub rad: f32,
    pub glass: Option<bool>,
    pub rows: (i32, i32),
    pub s: &'a dyn Fn(i32) -> i32,
}

type Cells = [(usize, i32, i32)];

fn shrink((x0, y0, x1, y1): (i32, i32, i32, i32), t: f32) -> (i32, i32, i32, i32) {
    let (dx, dy) = (((x1 - x0) as f32 * (1. - t) / 2.).round() as i32, ((y1 - y0) as f32 * (1. - t) / 2.).round() as i32);
    (x0 + dx, y0 + dy, x1 - dx, y1 - dy)
}

pub(super) fn halo(px: &mut [u32], w: i32, (x, y, n): (i32, i32, i32), (k, a): (f32, f32)) {
    if x < 0 || y < 0 || n <= 0 || x + n > w || (y + n) * w > px.len() as i32 {
        return;
    }
    let fade = (a * 255.) as u32;
    let src: Vec<u32> = (y..y + n)
        .flat_map(|r| px[(r * w + x) as usize..(r * w + x + n) as usize].to_vec())
        .map(|p| crate::render::fade(p, fade))
        .collect();
    let big = (n as f32 * k).round() as i32;
    crate::render::blend_fit(px, w, &src, (n, n), (x + (n - big) / 2, y + (n - big) / 2), big);
}

pub(super) fn highlights(c: &mut Canvas, cells: &Cells, v: &View, (font, labels): (HFONT, bool), look: &dyn Fn(usize) -> Look, k: &Ctx) {
    let s = k.s;
    for &(i, x, y) in cells {
        let (sel, hot) = (v.selected.contains(&v.items[i].path), v.hover == Some(i));
        if !(sel || hot) {
            continue;
        }
        let l = look(i);
        let q = if sel { l.select } else { l.hover };
        let a = |x: u8| (x as f32 * q).round() as u8;
        let r = if v.items[i].icon < 0 {
            cell::gap_tile((x, y), k.shape, k.icon, s)
        } else {
            let label = if labels { measure(font, &v.items[i].name, cell::label_width(k.shape, s), k.shape.flags()) } else { 0 };
            cell::tile((x, y), k.shape, k.icon, label, s)
        };
        let r = if sel { shrink(r, 0.94 + 0.06 * l.select) } else { r };
        let (fill, line) = match (k.glass, sel) {
            (Some(_), true) => (premul(ACCENT, a(46)), 0),
            (Some(true), false) => (premul(0xFF_FFFF, a(110)), 0),
            (Some(false), false) => (premul(0xFF_FFFF, a(20)), 0),
            (None, true) => (premul(ACCENT, a(90)), premul(ACCENT, a(200))),
            (None, false) => (premul(k.ink, a(40)), premul(k.ink, a(60))),
        };
        c.rrect(r, k.rad, flat(fill), k.rows, false);
        if line != 0 {
            c.rrect(r, k.rad, flat(line), k.rows, true);
        }
    }
}

pub(super) fn masks(c: &mut Canvas, cells: &Cells, mask: Mask, named: bool, k: &Ctx) {
    let s = k.s;
    for &(_, x, y) in cells.iter().filter(|_| mask.any()) {
        if mask.icons {
            let (ix, iy) = cell::icon_at((x, y), k.shape, k.icon, s);
            c.rrect((ix, iy, ix + k.icon, iy + k.icon), s(8) as f32, flat(premul(k.ink, 46)), k.rows, false);
        }
        if mask.names && named {
            let r = cell::label_at((x, y), k.shape, k.icon, s);
            let (pad, top) = ((r.right - r.left) / 5, r.top + s(4));
            c.rrect((r.left + pad, top, r.right - pad, top + s(8)), s(4) as f32, flat(premul(k.ink, 70)), k.rows, false);
        }
    }
}

pub(super) fn gaps(c: &mut Canvas, cells: &Cells, v: &View, k: &Ctx) {
    let s = k.s;
    let line = |i: usize| crate::domain::order::gap(&crate::store::name(&v.items[i].path)) == Some(crate::domain::order::Gap::Line);
    for &(_, x, y) in cells.iter().filter(|c| v.items[c.0].icon < 0 && line(c.0)) {
        let (w, h) = (k.shape.w, k.shape.h);
        let r = match k.shape.mode {
            crate::domain::columns::Mode::Icons => (x + w / 2 - s(1), y + s(10), x + w / 2 + s(1), y + h - s(10)),
            _ => (x + s(8), y + h / 2 - s(1), x + w - s(8), y + h / 2 + s(1)),
        };
        c.rrect(r, s(1) as f32, flat(premul(k.ink, 90)), k.rows, false);
    }
}

pub(super) fn band(c: &mut Canvas, g: &Geo, v: &View, k: &Ctx) {
    if let Some(((x0, y0), (x1, y1))) = v.band {
        let r = g.rect((x0.min(x1), y0.min(y1) - v.scroll, x0.max(x1), y0.max(y1) - v.scroll));
        c.rrect(r, (k.s)(2) as f32, flat(premul(ACCENT, 50)), k.rows, false);
        c.rrect(r, (k.s)(2) as f32, flat(premul(ACCENT, 200)), k.rows, true);
    }
}

pub(super) fn scrollbar(c: &mut Canvas, g: &Geo, (scroll, max, gw): (i32, i32, i32), k: &Ctx) {
    let s = k.s;
    let avail = g.view_h();
    let Some((ty, th)) = crate::domain::scroll::thumb(avail, avail + max, scroll, s(24)) else { return };
    let r = g.rect((gw - s(7), ty + s(3), gw - s(3), ty + th - s(3)));
    c.rrect(r, s(2) as f32, flat(premul(k.ink, 110)), k.rows, false);
}
