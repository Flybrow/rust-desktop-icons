mod parts;

use super::{layout, rows};
use crate::{
    i18n::T,
    layered::{chrome, glyph, line_width, popup},
    render::{flat, premul},
    win::*,
};
use parts::{SOFT, TINT, chip, pill, swatch, toggle};
use windows::Win32::{Foundation::*, Graphics::Gdi::*};

fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().collect()
}

pub(super) fn render(h: HWND) {
    let s = |v| scale(h, v);
    let close = popup::close_rect(h);
    popup::paint(h, "settings", |frame, a| {
        let (w, ht) = (frame.w, frame.h);
        let (heading, title, group, label, desc, note_font, strong, chips, icons, tiny) = (
            a.font(s(24), FW_SEMIBOLD.0),
            a.font(s(15), FW_SEMIBOLD.0),
            a.font(s(13), FW_SEMIBOLD.0),
            a.font(s(14), FW_NORMAL.0),
            a.font(s(12), FW_NORMAL.0),
            a.font(s(13), FW_NORMAL.0),
            a.font(s(12), FW_SEMIBOLD.0),
            a.font(s(13), FW_SEMIBOLD.0),
            a.icon_font(s(15)),
            a.icon_font(s(10)),
        );
        let side_font = a.font(s(13), FW_NORMAL.0);
        let rows = rows::fitted(a, a.panel.as_ref()?.page);
        a.panel.as_mut()?.shown = Some(rows.clone());
        #[cfg(debug_assertions)]
        parts::map(&rows);
        let p = a.panel.as_ref()?;
        let ui = chrome::palette();
        let (top, side) = (s(rows::TOP), s(rows::SIDE));
        let (x0, x1) = (side + s(rows::CARD_X), w - s(rows::CARD_END));
        let (x_end, x_label) = (x1 - s(16), side + s(rows::LINK_X));
        let single = |r: &rows::Row| r.desc.is_empty() && r.reset.is_none();
        let first_line = |r: &rows::Row, y: i32, hh: i32| if single(r) { (y, y + hh) } else { (y + s(10), y + s(rows::SECOND_LINE)) };
        let left = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
        let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
        let layout: Vec<(i32, i32)> = rows::layout(&rows).iter().map(|&(y, hh)| (top + s(y) - p.scroll, s(hh))).collect();
        let (list, now) = (rows::sidebar(a), rows::current(a));
        let pages = layout::entries(list.len(), ht, s(96));
        #[cfg(debug_assertions)]
        parts::pages(
            &list
                .iter()
                .zip(&pages)
                .filter_map(|(e, y)| if let rows::Nav::Page(i) = *e { Some((a.t(rows::PAGES[i].0).to_string(), *y)) } else { None })
                .collect::<Vec<_>>(),
        );
        let (body, all) = ((top, ht), (0, ht));
        let chip_of = |r: &rows::Row| match &r.ctl {
            rows::Ctl::Value(v) => Some((v.clone(), chip(x_end, line_width(chips, &wide(v)), &s))),
            _ => None,
        };
        let framed = |r: &rows::Row| !matches!(r.ctl, rows::Ctl::Title | rows::Ctl::Header | rows::Ctl::Note);
        let link_rect =
            |r: &rows::Row, y: i32| rows::link(r).map(|(lx0, ly0, lx1, ly1)| (side + s(lx0), y + s(ly0), side + s(lx1), y + s(ly1)));
        let heading_text = match rows::target(a) {
            Some(f) if f.tabs.len() > 1 => format!("{} – ({})", a.t(T::CustomizeTabs), rows::name(f)),
            Some(f) => format!("{} · {}", a.t(T::Customize).trim_end_matches('…'), rows::name(f)),
            None => a.t(T::Settings).trim_end_matches('…').to_string(),
        };
        frame.text(title, &heading_text, RECT { left: s(22), top: 0, right: w - s(60), bottom: top }, left);
        for (e, &(y0, y1)) in list.iter().zip(&pages) {
            if let rows::Nav::Page(i) = *e
                && i != now
            {
                frame.text(side_font, a.t(rows::PAGES[i].0), RECT { left: s(52), top: y0, right: side - s(14), bottom: y1 }, left);
            }
        }
        frame.clip((side, top, w, ht));
        for (r, &(y, hh)) in rows.iter().zip(&layout) {
            let (ly0, ly1) = first_line(r, y, hh);
            let line = RECT { left: x_label, top: ly0, right: x_end, bottom: ly1 };
            match &r.ctl {
                rows::Ctl::Title => frame.text(heading, &r.label, RECT { left: x0 + s(4), top: y, right: x1, bottom: y + s(42) }, left),
                rows::Ctl::Header | rows::Ctl::Button => {}
                rows::Ctl::Note => {
                    let at = RECT { left: x0 + s(46), top: y + s(11), right: x1 - s(16), bottom: y + hh - s(rows::NOTE_GAP) };
                    frame.text(note_font, &r.label, at, DT_LEFT | DT_WORDBREAK);
                }
                rows::Ctl::Value(_) => {
                    let Some((v, (c0, _))) = chip_of(r) else { continue };
                    let mid = y + hh / 2;
                    frame.text(label, &r.label, RECT { right: c0 - s(12), ..line }, left);
                    frame.text(chips, &v, RECT { left: c0 + s(14), top: mid - s(15), right: x_end - s(26), bottom: mid + s(15) }, left);
                }
                _ => frame.text(label, &r.label, RECT { right: x_end - s(r.ctl_w), ..line }, left),
            }
        }
        frame.flush();
        frame.unclip();
        chrome::background(frame, (chrome::TOP, p.close_hot), s);
        let mut c = frame.canvas();
        for (i, _) in rows::breaks(&list).iter().enumerate().filter(|(i, b)| **b && matches!(list[*i], rows::Nav::Page(_))) {
            let y = pages[i].0;
            c.rrect((s(22), y, side - s(22), y + 1), 0., flat(premul(ui.ink, 18)), body, false);
        }
        for (i, &(y0, y1)) in pages.iter().enumerate() {
            let r = (s(10), y0 + s(2), side - s(10), y1 - s(2));
            if list[i] == rows::Nav::Page(now) {
                c.rrect(r, s(10) as f32, flat(premul(ui.tint, TINT)), body, false);
            } else if p.page_hover == Some(i) {
                c.rrect(r, s(10) as f32, flat(premul(ui.ink, 14)), body, false);
            }
        }
        for (first, last) in rows::cards(&rows) {
            let (y0, y1) = (layout[first].0, layout[last].0 + layout[last].1);
            c.rrect((x0, y0, x1, y1), s(14) as f32, flat(premul(ui.card, 252)), body, false);
            c.rrect((x0, y0, x1, y1), s(14) as f32, flat(premul(ui.ink, 13)), body, true);
            for &(y, _) in &layout[first + 1..=last] {
                c.rrect((x_label, y, x1 - s(16), y + 1), 0., flat(premul(ui.ink, 18)), body, false);
            }
        }
        let mut anchors = vec![RECT::default(); rows.len()];
        for (i, (r, &(y, hh))) in rows.iter().zip(&layout).enumerate() {
            let cy = y + hh / 2;
            anchors[i] = match chip_of(r) {
                Some((_, (c0, c1))) => RECT { left: c0, top: cy - s(15), right: c1, bottom: cy + s(15) },
                None if matches!(r.ctl, rows::Ctl::Swatch(_)) => {
                    RECT { left: x_end - s(34), top: cy - s(17), right: x_end, bottom: cy + s(17) }
                }
                None => RECT { left: x_label, top: cy - s(15), right: x_label + s(200), bottom: cy + s(15) },
            };
            if r.ctl == rows::Ctl::Note {
                c.rrect((x0, y, x1, y + hh - s(rows::NOTE_GAP)), s(12) as f32, flat(premul(ui.tint, SOFT)), body, false);
                continue;
            }
            if !framed(r) {
                continue;
            }
            if p.hover == Some(i) {
                c.rrect((x0 + s(5), y + s(4), x1 - s(5), y + hh - s(4)), s(10) as f32, flat(premul(ui.ink, 10)), body, false);
            }
            c.rrect((x0 + s(16), cy - s(16), x0 + s(48), cy + s(16)), s(9) as f32, flat(premul(ui.tint, TINT)), body, false);
            if let Some(l) = link_rect(r, y) {
                pill(&mut c, l, ui.tint, if p.hover == Some(i) && p.link_hot { 64 } else { SOFT }, &s, body);
            }
            match &r.ctl {
                rows::Ctl::Toggle(on) => toggle(&mut c, (x_end, y + hh / 2), *on, &s, (ui, body)),
                rows::Ctl::Swatch(col) => swatch(&mut c, (x_end, y + hh / 2), *col, &s, (ui, body)),
                _ => {}
            }
            if let Some((_, (c0, c1))) = chip_of(r) {
                pill(&mut c, (c0, cy - s(15), c1, cy + s(15)), ui.ink, 18, &s, body);
            }
        }
        if let Some((ty, th)) = crate::domain::scroll::thumb(ht - top, s(rows::total(&rows) + 16), p.scroll, s(24)) {
            c.rrect((w - s(10), top + ty, w - s(6), top + ty + th), s(2) as f32, flat(premul(ui.ink, 64)), body, false);
        }
        frame.text_layers(ui.text, ui.shade, s(1), all);
        frame.clear_mask();
        frame.text(icons, &glyph::CLOSE.to_string(), close, center);
        for (e, &(y0, y1)) in list.iter().zip(&pages) {
            match *e {
                rows::Nav::Group(g) => {
                    let at = RECT { left: s(22), top: y0 + s(10), right: side - s(10), bottom: y1 };
                    frame.text(strong, a.t(rows::GROUPS[g].0), at, left);
                }
                rows::Nav::Page(i) if i != now => {
                    frame.text(icons, &rows::PAGES[i].1.to_string(), RECT { left: s(20), top: y0, right: s(44), bottom: y1 }, center);
                }
                _ => {}
            }
        }
        frame.clip((side, top, w, ht));
        for (r, &(y, hh)) in rows.iter().zip(&layout) {
            match r.ctl {
                rows::Ctl::Header => frame.text(group, &r.label, RECT { left: x0 + s(6), top: y + s(16), right: x1, bottom: y + hh }, left),
                _ if !r.desc.is_empty() => {
                    let right = x_label + s(layout::text_w(r, p.width));
                    let at = RECT { left: x_label, top: y + s(rows::SECOND_LINE), right, bottom: y + hh - s(4) };
                    frame.text(desc, &r.desc, at, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
                }
                _ => {}
            }
            if chip_of(r).is_some() {
                let at = RECT { left: x_end - s(24), top: y + hh / 2 - s(15), right: x_end - s(10), bottom: y + hh / 2 + s(15) };
                frame.text(tiny, &glyph::CHEVRON_DOWN.to_string(), at, center);
            }
        }
        frame.unclip();
        frame.flush();
        frame.text_layers(ui.dim, ui.shade, s(1), all);
        frame.clear_mask();
        if let Some(&(y0, y1)) = list.iter().position(|e| *e == rows::Nav::Page(now)).and_then(|i| pages.get(i)) {
            frame.text(icons, &rows::PAGES[now].1.to_string(), RECT { left: s(20), top: y0, right: s(44), bottom: y1 }, center);
            frame.text(chips, a.t(rows::PAGES[now].0), RECT { left: s(52), top: y0, right: side - s(14), bottom: y1 }, left);
        }
        frame.clip((side, top, w, ht));
        for (r, &(y, hh)) in rows.iter().zip(&layout) {
            let (ly0, ly1) = first_line(r, y, hh);
            match r.ctl {
                rows::Ctl::Title | rows::Ctl::Header => continue,
                rows::Ctl::Note => frame.text(
                    icons,
                    &r.glyph.to_string(),
                    RECT { left: x0 + s(12), top: y + s(10), right: x0 + s(36), bottom: y + s(30) },
                    center,
                ),
                _ => {
                    let at = RECT { left: x0 + s(16), top: y + hh / 2 - s(16), right: x0 + s(48), bottom: y + hh / 2 + s(16) };
                    frame.text(icons, &r.glyph.to_string(), at, center)
                }
            }
            if r.ctl == rows::Ctl::Button {
                frame.text(label, &r.label, RECT { left: x_label, top: ly0, right: x_end, bottom: ly1 }, left);
            }
            if let Some((lx0, ly0, lx1, ly1)) = link_rect(r, y) {
                frame.text(strong, &r.link, RECT { left: lx0 + s(10), top: ly0, right: lx1, bottom: ly1 }, left);
            }
        }
        frame.unclip();
        frame.flush();
        frame.text_layers(ui.link, ui.shade, s(1), body);
        if p.scroll < s(rows::TOP + 16) + s(rows::total(&rows)) - ht {
            chrome::fade(frame, (side, x1 + s(2)), ht - s(1), s);
        }
        chrome::outline(frame, s);
        a.panel.as_mut()?.anchors = anchors;
        Some(())
    });
}
