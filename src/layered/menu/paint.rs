use super::level::{LEVELS, PAD, edges};
use crate::{
    domain::motion,
    layered::{Frame, Labels, chrome, glyph, popup},
    render::{blend_fit, flat, premul},
    win::{Entry, scale},
};
use std::hash::{Hash, Hasher};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HFONT},
};

struct Look<'a> {
    rows: Vec<(&'a Entry, i32, i32)>,
    side: Box<dyn Fn(i32, i32) -> (i32, i32) + 'a>,
    label: (i32, i32),
    mark: (i32, i32),
    rtl: bool,
}

struct Fonts {
    text: HFONT,
    note: HFONT,
    icons: HFONT,
    big: HFONT,
    small: HFONT,
}

const PASTILLE: (i32, i32) = (11, 43);
const LINES: (i32, i32) = (7, 25);

fn aligned(rtl: bool) -> DRAW_TEXT_FORMAT {
    DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | if rtl { DT_RIGHT } else { DT_LEFT }
}

fn texts(frame: &mut Frame, l: &Look, f: &Fonts, s: &impl Fn(i32) -> i32, key: u64) -> [Labels; 3] {
    crate::perf::mark("menu.text", 0, 0.);
    let at = |y0: i32, y1: i32, (a, b): (i32, i32)| RECT { left: a, top: y0, right: b, bottom: y1 };
    let text = aligned(l.rtl);
    let title = |e: &Entry, y0: i32, y1: i32| if e.tall() { at(y0 + s(LINES.0), y0 + s(LINES.1), l.label) } else { at(y0, y1, l.label) };
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    let arrow = if l.rtl { glyph::CHEVRON_LEFT } else { glyph::CHEVRON_RIGHT };
    for &(e, y0, y1) in l.rows.iter().filter(|(e, _, _)| !e.off) {
        frame.text(f.text, &e.text, title(e, y0, y1), text);
    }
    frame.flush();
    let main = frame.labels(key, s(1));
    frame.clear_mask();
    for &(e, y0, y1) in &l.rows {
        if e.off {
            frame.text(f.text, &e.text, title(e, y0, y1), text);
        }
        if e.tall() {
            frame.text(f.note, &e.note, at(y0 + s(LINES.1 - 1), y1 - s(LINES.0 - 1), l.label), text);
        }
        if e.sub.is_some() {
            frame.text(f.small, &arrow.to_string(), at(y0, y1, l.mark), center);
        }
    }
    frame.flush();
    let dim = frame.labels(key, s(1));
    frame.clear_mask();
    for &(e, y0, y1) in &l.rows {
        if let Some(g) = e.glyph {
            let (font, (x0, x1)) = if e.tall() { (f.big, PASTILLE) } else { (f.icons, (8, 30)) };
            frame.text(font, &g.to_string(), at(y0, y1, (l.side)(s(x0), s(x1))), center);
        }
        if e.check {
            frame.text(f.small, &glyph::CHECK.to_string(), at(y0, y1, l.mark), center);
        }
    }
    frame.flush();
    let accent = frame.labels(key, s(1));
    frame.clear_mask();
    [main, dim, accent]
}

pub(super) fn render(win: HWND) -> bool {
    let s = move |v| scale(win, v);
    let fading = LEVELS.with_borrow_mut(|st| {
        let lv = st.levels.iter_mut().find(|l| l.win == win)?;
        let q = motion::ease_out(motion::progress(lv.born?, motion::MENU_MS, crate::win::now_ms()));
        if q >= 1. {
            lv.born = None;
        }
        Some(((lv.home.0, lv.home.1 - ((1. - q) * s(motion::MENU_SLIDE) as f32).round() as i32), (q * 255.).round() as u8))
    });
    let at = fading.or_else(|| LEVELS.with_borrow(|st| st.levels.iter().find(|l| l.win == win).map(|l| (l.home, 255))));
    popup::paint_as(win, "menu", at, |frame, a| {
        let fonts = Fonts {
            text: a.font(s(13), FW_NORMAL.0),
            note: a.font(s(12), FW_NORMAL.0),
            icons: a.icon_font(s(13)),
            big: a.icon_font(s(15)),
            small: a.icon_font(s(9)),
        };
        LEVELS.with_borrow_mut(|st| {
            let rtl = st.rtl;
            let lv = st.levels.iter_mut().find(|l| l.win == win)?;
            let (w, ht, ui) = (frame.w, frame.h, chrome::palette());
            let all = (0, ht);
            let side = move |l: i32, r: i32| if rtl { (w - r, w - l) } else { (l, r) };
            let (left, right) = edges(&lv.items);
            let shown: Vec<(usize, i32, i32)> = lv
                .ys
                .iter()
                .enumerate()
                .map(|(i, &(a, b))| (i, a - lv.scroll, b - lv.scroll))
                .filter(|&(_, a, b)| b > 0 && a < ht)
                .collect();
            let key = {
                let mut h = std::hash::DefaultHasher::new();
                (w, ht, lv.scroll, rtl, ui.text, s(96)).hash(&mut h);
                h.finish()
            };
            let cached = lv.labels.take().filter(|l| l[0].key == key);
            let labels = match cached {
                Some(l) => l,
                None => {
                    let rows = shown.iter().map(|&(i, y0, y1)| (&lv.items[i], y0, y1)).filter(|(e, _, _)| !e.sep).collect();
                    let look =
                        Look { rows, side: Box::new(side), label: side(s(left), w - s(right)), mark: side(w - s(26), w - s(8)), rtl };
                    texts(frame, &look, &fonts, &s, key)
                }
            };
            let mut c = frame.canvas();
            c.rrect((0, 0, w, ht), s(8) as f32, flat(premul(ui.card, 255)), all, false);
            c.rrect((0, 0, w, ht), s(8) as f32, flat(premul(ui.ink, 30)), all, true);
            for &(i, y0, y1) in &shown {
                let (tall, mid) = (lv.items[i].tall(), (y0 + y1) / 2);
                if lv.items[i].sep {
                    c.rrect((s(10), mid, w - s(10), mid + 1), 0., flat(premul(ui.ink, 26)), all, false);
                } else if lv.hot == Some(i) || (lv.hot.is_none() && lv.anchor == Some(i)) {
                    c.rrect((s(PAD), y0, w - s(PAD), y1), s(if tall { 8 } else { 5 }) as f32, flat(premul(ui.ink, 16)), all, false);
                }
                if tall {
                    let (x0, x1) = side(s(PASTILLE.0), s(PASTILLE.1));
                    c.rrect((x0, mid - s(16), x1, mid + s(16)), s(9) as f32, flat(premul(ui.tint, 41)), all, false);
                }
            }
            if let Some((top, len)) = crate::domain::scroll::thumb(ht, lv.full, lv.scroll, s(24)) {
                let x = if rtl { s(2) } else { w - s(5) };
                c.rrect((x, top, x + s(3), top + len), s(2) as f32, flat(premul(ui.ink, 70)), all, false);
            }
            frame.layers_with(&labels[0], ui.text, (ui.shade, 190), all);
            frame.layers_with(&labels[1], ui.dim, (ui.shade, 190), all);
            frame.layers_with(&labels[2], ui.link, (ui.shade, 190), all);
            let (slot, size) = (side(s(8), s(30)), s(16));
            for &(i, y0, y1) in &shown {
                let e = &lv.items[i];
                if let Some(p) = e.bitmap.filter(|_| e.glyph.is_none() && !e.sep).and_then(crate::win::bitmap::read) {
                    let at = ((slot.0 + slot.1 - size) / 2, (y0 + y1 - size) / 2);
                    blend_fit(frame.canvas.px(), w, &p.px, (p.w, p.h), at, size);
                }
            }
            lv.labels = Some(labels);
            Some(())
        })
    });
    #[cfg(debug_assertions)]
    super::level::map();
    fading.is_some_and(|f| f.1 < 255)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_latin_name_in_an_arabic_menu_is_not_written_from_the_right() {
        let font = crate::app::res_font("Segoe UI", 20, 400, 0);
        let drawn = |rtl: bool, text: &str, flags: DRAW_TEXT_FORMAT| {
            let mut f = Frame::new(300, 40).unwrap();
            f.rtl = rtl;
            f.text(font, text, RECT { left: 4, top: 4, right: 296, bottom: 36 }, flags);
            f.flush();
            f.mask.px().to_vec()
        };
        let plain = aligned(false) | DT_RIGHT;
        assert!(drawn(true, "Notepad++", aligned(true)) == drawn(false, "Notepad++", plain), "the plus signs stay at the end");
        let _ = unsafe { windows::Win32::Graphics::Gdi::DeleteObject(font.into()) };
    }
}
