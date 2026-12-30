use crate::{
    app::App,
    domain::{
        lasso::{Part, Pill},
        screens::Rect,
    },
    i18n::T,
    layered::{Frame, chrome, glyph as g, line_width},
    render::{Radii, flat, premul},
    win::scale_at,
};
use windows::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_SEMIBOLD, HFONT};

const HEIGHT: i32 = 36;
const ARROW: i32 = 34;
const SIGN: (i32, i32) = (12, 32);
const TEXT: i32 = 36;
const END: i32 = 12;
const TILE: i32 = 4;
const LINE: i32 = 2;

fn font(a: &mut App, s: impl Fn(i32) -> i32) -> HFONT {
    a.font(s(13), FW_SEMIBOLD.0)
}

pub fn pill(a: &mut App, s: impl Fn(i32) -> i32) -> Pill {
    let text: Vec<u16> = a.t(T::LassoZone).encode_utf16().collect();
    let wide = line_width(font(a, &s), &text);
    Pill { w: s(TEXT) + wide + s(END) + s(ARROW), h: s(HEIGHT), arrow: s(ARROW), rtl: a.rtl() }
}

pub fn draw(a: &mut App, p: &Pill, lit: Option<Part>, s: impl Fn(i32) -> i32) -> Option<Frame> {
    let mut frame = Frame::new(p.w, p.h)?;
    frame.rtl = p.rtl;
    let (ui, all, rows, round) = (chrome::palette(), (0, 0, p.w, p.h), (0, p.h), p.h as f32 / 2.);
    let split = p.side((p.w - p.arrow, p.w - p.arrow + 1));
    let mut c = frame.canvas();
    c.rrect(all, round, flat(premul(ui.card, 255)), rows, false);
    if let Some(part) = lit {
        let ((x0, x1), i, flat_end) = (p.span(part), s(TILE), s(5) as f32);
        let r = round - i as f32;
        let left = (part == Part::Main) != p.rtl;
        let radii = if left { [r, flat_end, flat_end, r] } else { [flat_end, r, r, flat_end] };
        c.rrect((x0 + i, i, x1 - i, p.h - i), Radii(radii), flat(premul(ui.ink, 24)), rows, false);
    }
    c.rrect((split.0, s(9), split.1, p.h - s(9)), 0., flat(premul(ui.ink, 40)), rows, false);
    c.rrect(all, round, flat(premul(ui.ink, 34)), rows, true);
    let (middle, shade) = (DT_VCENTER | DT_SINGLELINE, (ui.shade, 190));
    let mut put = |font: HFONT, text: &str, (x0, x1): (i32, i32), align, color| {
        frame.put((font, text), (x0, 0, x1, p.h), middle | align, (color, shade));
    };
    put(a.icon_font(s(13)), &g::ADD.to_string(), p.side((s(SIGN.0), s(SIGN.1))), DT_CENTER, ui.link);
    let words = p.side((s(TEXT), p.w - p.arrow));
    put(font(a, &s), a.t(T::LassoZone), words, if p.rtl { DT_RIGHT } else { DT_LEFT }, ui.text);
    put(a.icon_font(s(9)), &g::CHEVRON_DOWN.to_string(), p.span(Part::Others), DT_CENTER, ui.dim);
    #[cfg(debug_assertions)]
    frame.dump("offer");
    Some(frame)
}

pub fn trace(a: &mut App, [x, y, w, h]: Rect) -> Option<Frame> {
    let s = |v| scale_at((x + w / 2, y + h / 2), v);
    let mut frame = Frame::new(w, h)?;
    frame.compact();
    let (tint, radii) = (chrome::palette().tint, Radii::px(a.cfg.look.radii(), s));
    let mut c = frame.canvas();
    c.rrect((0, 0, w, h), radii, flat(premul(tint, 30)), (0, h), false);
    for i in 0..s(LINE) {
        let inner = Radii(radii.0.map(|r| (r - i as f32).max(0.)));
        c.rrect((i, i, w - i, h - i), inner, flat(premul(tint, 220)), (0, h), true);
    }
    #[cfg(debug_assertions)]
    frame.dump("trace");
    Some(frame)
}
