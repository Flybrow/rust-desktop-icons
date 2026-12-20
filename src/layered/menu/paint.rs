use super::level::{LEVELS, PAD, TEXT_X};
use crate::{
    layered::{chrome, glyph, popup},
    render::{flat, premul},
    win::scale,
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, FW_NORMAL},
};

pub(super) fn render(win: HWND) {
    let s = |v| scale(win, v);
    popup::paint(win, "menu", |frame, a| {
        let (font, icons, small) = (a.font(s(13), FW_NORMAL.0), a.icon_font(s(13)), a.icon_font(s(9)));
        LEVELS.with_borrow(|st| {
            let lv = st.levels.iter().find(|l| l.win == win)?;
            let (w, ht, ui) = (frame.w, frame.h, chrome::palette());
            let all = (0, ht);
            let glyphs = lv.items.iter().any(|e| e.glyph.is_some());
            let text_x = s(if glyphs { TEXT_X } else { 14 });
            let mut c = frame.canvas();
            c.rrect((0, 0, w, ht), s(8) as f32, flat(premul(ui.card, 255)), all, false);
            c.rrect((0, 0, w, ht), s(8) as f32, flat(premul(ui.ink, 30)), all, true);
            for (i, (e, &(y0, y1))) in lv.items.iter().zip(&lv.ys).enumerate() {
                if e.sep {
                    let y = (y0 + y1) / 2;
                    c.rrect((s(10), y, w - s(10), y + 1), 0., flat(premul(ui.ink, 26)), all, false);
                    continue;
                }
                if lv.hot == Some(i) || (lv.hot.is_none() && lv.anchor == Some(i)) {
                    c.rrect((s(PAD), y0, w - s(PAD), y1), s(5) as f32, flat(premul(ui.ink, 16)), all, false);
                }
            }
            let line = |y0: i32, y1: i32, l: i32, r: i32| RECT { left: l, top: y0, right: r, bottom: y1 };
            let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
            let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
            for (e, &(y0, y1)) in lv.items.iter().zip(&lv.ys).filter(|(e, _)| !e.sep && !e.off) {
                frame.text(font, &e.text, line(y0, y1, text_x, w - s(30)), left);
            }
            frame.flush();
            frame.text_layers(ui.text, ui.shade, s(1), all);
            frame.clear_mask();
            for (e, &(y0, y1)) in lv.items.iter().zip(&lv.ys).filter(|(e, _)| !e.sep) {
                if e.off {
                    frame.text(font, &e.text, line(y0, y1, text_x, w - s(30)), left);
                }
                if e.sub.is_some() {
                    frame.text(small, &glyph::CHEVRON_RIGHT.to_string(), line(y0, y1, w - s(26), w - s(8)), center);
                }
            }
            frame.flush();
            frame.text_layers(ui.dim, ui.shade, s(1), all);
            frame.clear_mask();
            for (e, &(y0, y1)) in lv.items.iter().zip(&lv.ys).filter(|(e, _)| !e.sep) {
                if let Some(g) = e.glyph {
                    frame.text(icons, &g.to_string(), line(y0, y1, s(8), s(30)), center);
                }
                if e.check {
                    frame.text(small, &glyph::CHECK.to_string(), line(y0, y1, w - s(26), w - s(8)), center);
                }
            }
            frame.flush();
            frame.text_layers(ui.link, ui.shade, s(1), all);
            Some(())
        })
    });
}
