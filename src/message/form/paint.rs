use super::super::{Msg, layout};
use crate::{
    app::App,
    layered::{Frame, chrome, glyph},
    render::{flat, premul},
};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::*};

pub(in crate::message) fn measure(a: &mut App, m: &Msg, s: &dyn Fn(i32) -> i32, line: i32, most: usize) -> Option<layout::Block> {
    let f = m.form.as_ref()?;
    let body = a.font(s(13), FW_NORMAL.0);
    let widths: Option<Vec<i32>> = f
        .list
        .as_ref()
        .map(|l| l.items.iter().map(|t| crate::layered::line_width(body, &t.encode_utf16().collect::<Vec<_>>()) + s(40)).collect());
    let (x0, x1) = (s(layout::TEXT_X), s(layout::WIDTH) - s(layout::PAD));
    let small = a.font(s(12), FW_SEMIBOLD.0);
    let label =
        f.label.as_ref().map(|t| crate::layered::measure(small, &t.encode_utf16().collect::<Vec<_>>(), x1 - x0, DT_LEFT | DT_WORDBREAK));
    Some(layout::block(s, line, widths.as_deref(), label, (x0, x1), (most, f.first)))
}

type Rect = layout::Rect;

fn rect((l, t, r, b): Rect) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

pub(in crate::message) fn texts(frame: &mut Frame, a: &mut App, m: &Msg, s: &dyn Fn(i32) -> i32) {
    let (Some(f), body) = (m.form.as_ref(), a.font(s(13), FW_NORMAL.0)) else { return };
    let flags = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
    for (t, &(l, top, r, b)) in f.list.iter().flat_map(|l| &l.items).zip(&f.block.chips).filter(|c| c.1.0 < c.1.2) {
        frame.text(body, t, rect((l + s(12), top, r - s(28), b)), flags);
    }
}

pub(in crate::message) fn shapes(c: &mut crate::render::Canvas, m: &Msg, s: &dyn Fn(i32) -> i32, all: (i32, i32)) {
    let (Some(f), ui) = (m.form.as_ref(), chrome::palette()) else { return };
    if let Some(r) = f.block.bar {
        c.rrect(r, ((r.2 - r.0) / 2) as f32, flat(premul(ui.ink, 60)), all, false);
    }
    for (i, r) in f.block.chips.iter().enumerate().filter(|(_, r)| r.0 < r.2) {
        c.rrect(*r, ((r.3 - r.1) / 2) as f32, flat(premul(ui.tint, if f.hot == Some(i) { 80 } else { 41 })), all, false);
    }
    let r = f.block.field;
    c.rrect(r, s(8) as f32, flat(premul(ui.card, 255)), all, false);
    c.rrect(r, s(8) as f32, flat(premul(ui.accent, 255)), all, true);
}

pub(in crate::message) fn dims(frame: &mut Frame, a: &mut App, m: &Msg, s: &dyn Fn(i32) -> i32, w: i32) {
    let Some(f) = m.form.as_ref() else { return };
    let (small, icons) = (a.font(s(12), FW_SEMIBOLD.0), a.icon_font(s(10)));
    let (x0, x1) = (s(layout::TEXT_X), w - s(layout::PAD));
    let line = |y: i32| rect((x0, y, x1, y + f.block.line));
    let flags = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
    if let (Some(l), Some(y)) = (f.list.as_ref(), f.block.heading) {
        frame.text(small, &l.heading, line(y), flags);
        if l.items.is_empty() {
            let y = f.block.row;
            frame.text(a.font(s(13), FW_NORMAL.0), &l.none, rect((x0, y, x1, y + s(layout::CHIP_H))), flags);
        }
    }
    if let (Some(t), Some(y)) = (f.label.as_ref(), f.block.label) {
        frame.text(small, t, rect((x0, y, x1, y + f.block.label_h)), DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
    }
    for &(_, t, r, b) in f.block.chips.iter().filter(|c| c.0 < c.2) {
        frame.text(icons, &glyph::CLOSE.to_string(), rect((r - s(28), t, r - s(8), b)), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
}
