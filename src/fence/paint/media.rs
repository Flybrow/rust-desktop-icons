use super::super::{bar_font, header, layout, media, shot::Shot, title_font, wallpaper::Glass};
use super::{
    Sizes, blank,
    ground::{Ground, corners},
    touch::Kept,
};
use crate::{
    app::with,
    domain::{
        self, color,
        media::border::{Area, Border},
    },
    fence::media::State,
    i18n::T,
    layered::{Frame, WHITE, glyph as g, measure},
    render::{Radii, blend, border, flat, premul},
    win::*,
};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FW_NORMAL, HFONT},
};

const CLEAR: u32 = 0x0100_0000;
const LINE: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0 | DT_END_ELLIPSIS.0);

struct Draw<'a> {
    ground: &'a Ground<'a>,
    body: Area,
    round: Radii,
    s: &'a dyn Fn(i32) -> i32,
}

impl Draw<'_> {
    fn k(&self) -> f32 {
        (self.s)(100) as f32 / 100.
    }

    fn photo(&self, frame: &mut Frame, border: Border, shot: &Shot, blurred: bool) -> (Area, Option<Area>) {
        let (s, rows) = (self.s, (0, frame.h));
        let hole = border.hole(self.body, s);
        let f = shot.place(hole);
        let framed = border.wooden() || border.paper();
        let snug = shot.snug(border, hole).is_some();
        let [l, t, r, b] = border.insets((self.body.2 - self.body.0, self.body.3 - self.body.1), s);
        let (outer, hole) = if snug { ((f.to.0 - l, f.to.1 - t, f.to.2 + r, f.to.3 + b), f.to) } else { (self.body, hole) };
        let round = if snug { Radii::from(s(3) as f32) } else { self.round };
        let px = shot.px(&f, blurred);
        let mut c = frame.canvas();
        let inner = match border {
            Border::None if shot.clear => Radii::from(0.),
            Border::None => self.round,
            Border::Glass => {
                self.ground.frosted(&mut c, outer, round, 255);
                c.rrect(outer, round, flat(premul(WHITE, 60)), rows, true);
                Radii::from(s(5) as f32)
            }
            _ if shot.clear => {
                c.rrect(hole, 0., flat(border::PAPER), rows, false);
                Radii::from(0.)
            }
            _ => Radii::from(0.),
        };
        let w = f.to.2 - f.to.0;
        c.rrect_with(f.to, inner, rows, |line, (x, y)| {
            let from = ((y - f.to.1) * w + x - f.to.0) as usize;
            line.copy_from_slice(&px[from..from + line.len()]);
        });
        if framed {
            let size = (outer.2 - outer.0, outer.3 - outer.1);
            let cut = (hole.0 - outer.0, hole.1 - outer.1, hole.2 - outer.0, hole.3 - outer.1);
            blend(c.px, c.w, &border::ring(border, size, cut, round, self.k()), size.0, (outer.0, outer.1));
        } else if border == Border::Glass {
            c.rrect(hole, inner, flat(premul(WHITE, 46)), rows, true);
        }
        (hole, (border == Border::Instant).then_some((hole.0, hole.3, hole.2, outer.3)))
    }

    fn notice(&self, frame: &mut Frame, hole: Area, round: Radii, fonts: (HFONT, HFONT), (glyph, text): (char, &str)) {
        let (x0, y0, x1, y1) = hole;
        if !text.is_empty() {
            frame.canvas().rrect(hole, round, flat(premul(0, 130)), (y0, y1), false);
            return self.message(frame, hole, fonts, (glyph, text), (WHITE, (0, 0)));
        }
        let r = (self.s)(26).min((x1 - x0).min(y1 - y0) / 3);
        let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
        let area = (cx - r, cy - r, cx + r, cy + r);
        frame.canvas().rrect(area, r as f32, flat(premul(0, 130)), (y0, y1), false);
        frame.put((fonts.1, &glyph.to_string()), area, LINE, (WHITE, (0, 0)));
    }

    fn message(
        &self,
        frame: &mut Frame,
        (x0, y0, x1, y1): Area,
        (font, icons): (HFONT, HFONT),
        (glyph, text): (char, &str),
        colors: (u32, (u32, u8)),
    ) {
        let pad = (self.s)(14);
        let (x0, x1) = (x0 + pad, (x1 - pad).max(x0 + pad + 1));
        let wide: Vec<u16> = text.encode_utf16().collect();
        let high = measure(font, &wide, x1 - x0, DT_CENTER | DT_WORDBREAK);
        let icon = (self.s)(46);
        let room = y1 - y0 >= high + icon + 2 * pad;
        let top = (y0 + (y1 - y0 - high - if room { icon } else { 0 }) / 2).max(y0);
        if room {
            frame.put((icons, &glyph.to_string()), (x0, top, x1, top + icon - (self.s)(10)), LINE, colors);
        }
        let from = top + if room { icon } else { 0 };
        frame.put((font, text), (x0, from, x1, (from + high + 1).min(y1)), DT_CENTER | DT_WORDBREAK, colors);
    }

    fn buttons(&self, frame: &mut Frame, icons: HFONT, all: &[(Area, i32, char)], hot: i32) {
        for (area, which, glyph) in all {
            let round = (area.2 - area.0) as f32 / 2.;
            frame.canvas().rrect(*area, round, flat(premul(0, if hot == *which { 190 } else { 120 })), (area.1, area.3), false);
            frame.put((icons, &glyph.to_string()), *area, LINE, (WHITE, (0, 0)));
        }
    }
}

fn missing(a: &crate::app::App, at: &str, from: &[domain::media::Source]) -> String {
    let name = if at.is_empty() { from.first().map(|s| s.name()).unwrap_or_default() } else { at.to_string() };
    a.t(T::MediaGone).replace("{}", &crate::store::name(std::path::Path::new(&name)))
}

pub(super) fn compose(
    h: HWND,
    f: &domain::Fence,
    ((w, ht), _): Sizes,
    open: bool,
    frost: Option<&Glass>,
    kept: Kept,
) -> Option<(Frame, u8)> {
    let s = |v| scale(h, v);
    let (kept, due) = kept.unzip();
    let mut frame = blank(kept.or_else(|| Frame::new(w, ht)), (w, ht))?;
    let g = layout::geo(h, (w, ht));
    let m = f.active().media.as_ref()?;
    let ends = media::arrows(h).into_iter().flat_map(|[a, b]| [(a, -1, g::CHEVRON_LEFT), (b, 1, g::CHEVRON_RIGHT)]);
    let buttons: Vec<_> = ends.chain(media::corner(h).map(|c| (c, media::SHUT, g::CLOSE))).collect();
    let (keys, cramped, border) = (media::keys(h), media::cramped(h), media::border(h, m));
    let alpha = with(|a| {
        frame.rtl = a.rtl();
        let (ft, fq, small, big) = (title_font(a, h), bar_font(a, h, FW_NORMAL.0), a.icon_font(s(13)), a.icon_font(s(26)));
        let (note, plain) = (a.typeface("Segoe Print", s(16), FW_NORMAL.0, 0), a.font(s(14), FW_NORMAL.0));
        let peeking = crate::visibility::peeking();
        let (inside, unroll, glow, hot, at) =
            a.view(h).map(|v| (v.inside, v.unroll, v.glow, v.arrow, v.fx.tab_at(f.tab, super::super::pacer::now())))?;
        let mask = a.cfg.privacy.mask(inside, crate::visibility::privacy::desktop_active(), peeking);
        let rolled = !open && unroll == 0.;
        let show = a.shows.get(&f.active().id);
        let state = show.map(|x| x.state).unwrap_or_default();
        let shot = show.filter(|_| state == State::Shown).and_then(|x| x.pic.as_ref());
        let ground = Ground::new(f, &g, inside, frost, s);
        let beside = ground.bar && !g.over;
        if due.is_some() {
            beside.then(|| frame.again(g.bar_rect()))?;
        }
        let (bar_round, body_round) = corners(f, &g, ground.bar);
        let (bar_round, round) = (Radii::px(bar_round, s), Radii::px(body_round, s));
        let bare = !m.back && border != Border::Grip && matches!(state, State::Loading | State::Shown) && !rolled;
        let draw = Draw { ground: &ground, body: g.body(), round, s: &s };
        {
            let mut c = frame.canvas();
            if bare {
                c.rrect(draw.body, round, flat(CLEAR), (0, ht), false);
                if beside {
                    ground.fill(&mut c, g.bar_rect(), bar_round);
                }
            } else {
                ground.fill(&mut c, ground.full, ground.round);
            }
        }
        if !rolled && due.is_none() {
            let (fg, shade) = if f.look.glass {
                color::glass_text(f.look.color)
            } else {
                (color::text_on(f.look.color).0, (color::text_on(f.look.color).1, 190))
            };
            let (hole, strip) = shot
                .map(|p| draw.photo(&mut frame, border, p, mask.icons || mask.names))
                .unwrap_or_else(|| (border.hole(draw.body, s), None));
            if let Some(area) = strip.filter(|_| !mask.titles) {
                frame.put((note, &f.active().title), area, LINE, (0x3A_3532, (0, 0)));
            }
            match state {
                State::Empty => draw.message(&mut frame, draw.body, (plain, big), (g::PICTURE, a.t(T::MediaHint)), (fg, shade)),
                State::Gone => draw.message(&mut frame, draw.body, (plain, big), (g::WARN, &missing(a, &m.play.at, &m.from)), (fg, shade)),
                _ => {
                    if let Some((glyph, text)) = media::notice(a, f.active().id, m, cramped) {
                        let round = if border == Border::None { draw.round } else { Radii::from(0.) };
                        draw.notice(&mut frame, hole, round, (plain, big), (glyph, &text));
                    }
                }
            }
            if hot.0 {
                draw.buttons(&mut frame, small, &buttons, hot.1);
            }
        }
        ground.under_bar(&mut frame.canvas(), &g);
        if ground.bar {
            let hidden = mask.titles.then(|| header::untitled(f));
            let tail = header::Tail { single: false, keys: if inside && !rolled { &keys } else { &[] } };
            header::paint(&mut frame, &g, (ft, fq, small, tail), (hidden.as_ref().unwrap_or(f), None), (!rolled).then_some(at), None, s);
        }
        match (bare, beside) {
            (true, true) => ground.outline(&mut frame.canvas(), g.bar_rect(), bar_round),
            (true, false) => {}
            _ => ground.outline(&mut frame.canvas(), ground.full, ground.round),
        }
        #[cfg(debug_assertions)]
        if !open {
            frame.dump(&f.id.to_string());
        }
        Some(domain::anim::opacity(glow))
    });
    alpha.flatten().map(|a| (frame, a))
}
