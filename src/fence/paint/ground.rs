use super::super::{backdrop::Back, wallpaper::Glass};
use crate::{
    domain::{Fence, Look, color, part::Area, side::Geo},
    render::{Canvas, Radii, dim, flat, frost, premul},
};

pub(super) struct Ground<'a> {
    look: &'a Look,
    frost: Option<&'a Glass>,
    rows: (i32, i32),
    pub full: Area,
    pub round: Radii,
    pub ink: u32,
    pub bar: bool,
}

pub(in crate::fence) fn barred(f: &Fence, g: &Geo, inside: bool) -> bool {
    if g.over { g.bar > 0 } else { !(f.look.bar_hover && !f.rolled && !inside) }
}

pub(in crate::fence) fn corners(f: &Fence, g: &Geo, bar: bool) -> ([i32; 4], [i32; 4]) {
    let all = f.look.radii();
    if bar && !g.over { g.side.split_radii(all) } else { (all, all) }
}

impl<'a> Ground<'a> {
    pub fn new(f: &'a Fence, g: &Geo, inside: bool, frost: Option<&'a Glass>, s: impl Fn(i32) -> i32) -> Self {
        let bar = barred(f, g, inside);
        let full = if bar { (0, 0, g.size.0, g.size.1) } else { g.body() };
        Self { look: &f.look, frost, rows: (0, g.size.1), full, round: Radii::px(f.look.radii(), s), ink: color::ink(f.look.color), bar }
    }

    fn tone(&self, k: i32, a: u8) -> u32 {
        premul(color::shade(self.look.color, k), a)
    }

    pub fn frosted(&self, c: &mut Canvas, area: Area, round: Radii, body: u8) {
        match self.frost {
            Some((fr, (ox, oy))) => {
                let k = frost::veil(body);
                c.rrect_with(area, round, self.rows, |line, (x, y)| {
                    fr.fill(line, (x + ox, y + oy));
                    dim(line, k);
                })
            }
            None => c.rrect(area, round, (self.tone(16, body), self.tone(0, (body as u32 * 3 / 5) as u8)), self.rows, false),
        }
        if self.ink != 0 {
            c.rrect(area, round, flat(premul(0xFF_FFFF, 14)), self.rows, false);
        }
    }

    pub fn fill(&self, c: &mut Canvas, area: Area, round: Radii) {
        if self.look.glass {
            return self.frosted(c, area, round, self.look.alpha);
        }
        let body = self.look.alpha;
        c.rrect(area, round, (self.tone(10, body), self.tone(-14, body.saturating_add(20))), self.rows, false);
    }

    pub fn picture(&self, c: &mut Canvas, back: &Back, blurred: bool) {
        let ((w, h), (dx, dy), k) = (back.room, back.at, self.look.picture_alpha as u32);
        let px = back.shot.px(&back.shot.place((0, 0, w, h)), blurred);
        c.rrect_with(self.full, self.round, self.rows, |line, (x, y)| {
            let (x, y) = (x + dx, y + dy);
            let row = if (0..h).contains(&y) { &px[(y * w) as usize..((y + 1) * w) as usize] } else { &[] };
            line.iter_mut().zip(x..).for_each(|(p, x)| *p = usize::try_from(x).ok().and_then(|x| row.get(x)).copied().unwrap_or(0));
            dim(line, k);
        });
    }

    pub fn under_bar(&self, c: &mut Canvas, g: &Geo) {
        if let Some((fr, (ox, oy))) = self.frost.filter(|_| self.look.glass && self.bar && g.over) {
            c.rrect_with(g.bar_rect(), self.round, self.rows, |line, (x, y)| fr.fill(line, (x + ox, y + oy)));
        }
    }

    pub fn outline(&self, c: &mut Canvas, area: Area, round: Radii) {
        if !self.look.glass {
            return c.rrect(area, round, flat(premul(self.ink, 48)), self.rows, true);
        }
        let light = self.ink == 0;
        if light {
            c.rrect(area, round, flat(premul(0, 14)), self.rows, true);
        }
        let top = (area.0 + round.0[0] as i32, area.1 + 1, area.2 - round.0[1] as i32, area.1 + 2);
        c.rrect(top, 0., flat(premul(0xFF_FFFF, if light { 150 } else { 18 })), self.rows, false);
    }
}
