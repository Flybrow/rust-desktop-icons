use super::{
    dim, fade, lerp,
    row::{cover, lay, stain},
};
use crate::domain::part::Area;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii(pub [f32; 4]);

impl From<f32> for Radii {
    fn from(r: f32) -> Self {
        Radii([r; 4])
    }
}

impl Radii {
    pub fn px(r: [i32; 4], s: impl Fn(i32) -> i32) -> Self {
        Radii(r.map(|v| s(v) as f32))
    }

    fn at(self, left: bool, top: bool) -> f32 {
        self.0[match (top, left) {
            (true, true) => 0,
            (true, false) => 1,
            (false, false) => 2,
            (false, true) => 3,
        }]
    }

    fn inner(self) -> Self {
        Radii(self.0.map(|r| (r - 1.).max(0.)))
    }
}

pub(super) fn coverage((px, py): (f32, f32), (x0, y0, x1, y1): (f32, f32, f32, f32), r: impl Into<Radii>) -> f32 {
    let (hw, hh) = ((x1 - x0) / 2., (y1 - y0) / 2.);
    let r = r.into().at(px < x0 + hw, py < y0 + hh);
    let (qx, qy) = ((px - x0 - hw).abs() - hw + r, (py - y0 - hh).abs() - hh + r);
    let d = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r;
    (0.5 - d).clamp(0., 1.)
}

pub struct Canvas<'a> {
    pub px: &'a mut [u32],
    pub w: i32,
    pub h: i32,
    clip: Area,
}

impl<'a> Canvas<'a> {
    pub fn new(px: &'a mut [u32], (w, h): (i32, i32), (x0, y0, x1, y1): Area) -> Self {
        Canvas { px, w, h, clip: (x0.clamp(0, w), y0.clamp(0, h), x1.clamp(0, w), y1.clamp(0, h)) }
    }

    pub fn wipe(&mut self) {
        let (x0, y0, x1, y1) = self.clip;
        for row in (y0..y1).filter(|_| x0 < x1).map(|y| y * self.w) {
            self.px[(row + x0) as usize..(row + x1) as usize].fill(0);
        }
    }

    pub fn rrect(&mut self, rect: Area, r: impl Into<Radii>, (top, bottom): (u32, u32), rows: (i32, i32), stroke: bool) {
        let span = (rect.3 - rect.1).max(1);
        let color = |y: i32| lerp(top, bottom, ((y - rect.1) * 255 / span) as u32);
        self.shape((rect, r.into()), (rows, stroke), |px, (_, y), k| cover(px, fade(color(y), k)));
    }

    pub fn rrect_with(&mut self, rect: Area, r: impl Into<Radii>, rows: (i32, i32), fill: impl Fn(&mut [u32], (i32, i32))) {
        let mut line = vec![0; self.w.max(0) as usize];
        self.shape((rect, r.into()), (rows, false), |px, at, k| {
            let line = &mut line[..px.len()];
            fill(line, at);
            dim(line, k);
            lay(px, line);
        });
    }

    fn shape(&mut self, (rect, r): (Area, Radii), (rows, stroke): ((i32, i32), bool), mut draw: impl FnMut(&mut [u32], (i32, i32), u32)) {
        let f = (rect.0 as f32, rect.1 as f32, rect.2 as f32, rect.3 as f32);
        let (top, bottom, side) = (r.0[0].max(r.0[1]), r.0[2].max(r.0[3]), r.0.iter().fold(0f32, |a, b| a.max(*b)).ceil() as i32);
        let inner = (f.0 + 1., f.1 + 1., f.2 - 1., f.3 - 1.);
        let (x0, x1) = (rect.0.max(self.clip.0), rect.2.min(self.clip.2));
        for y in rows.0.max(rect.1).max(self.clip.1)..rows.1.min(rect.3).min(self.clip.3) {
            let cy = y as f32 + 0.5;
            let covered = |x: i32| {
                let p = (x as f32 + 0.5, cy);
                let c = coverage(p, f, r) - if stroke { coverage(p, inner, r.inner()) } else { 0. };
                (c.max(0.) * 255.) as u32
            };
            let edge = 2 + if cy >= f.1 + top + 1. && cy <= f.3 - bottom - 1. { 0 } else { side };
            let a = (rect.0 + edge).clamp(x0, x1.max(x0));
            let b = (rect.2 - edge).clamp(a, x1.max(a));
            let mut part = |x: i32, end: i32| {
                let k = if x < end { covered(x) } else { 0 };
                if k > 0 {
                    let row = y * self.w;
                    draw(&mut self.px[(row + x) as usize..(row + end) as usize], (x, y), k);
                }
            };
            (x0..a).chain(b..x1).for_each(|x| part(x, x + 1));
            part(a, b);
        }
    }

    fn rows_of(&mut self, len: usize, (dx, dy): (i32, i32), rows: (i32, i32), mut draw: impl FnMut(&mut [u32], usize)) {
        let (x0, x1) = (dx.max(self.clip.0), self.clip.2.min(self.w + dx));
        let high = len as i32 / self.w.max(1);
        for y in rows.0.max(dy).max(self.clip.1)..rows.1.min(high + dy).min(self.clip.3) {
            let row = y * self.w;
            if x0 < x1 {
                draw(&mut self.px[(row + x0) as usize..(row + x1) as usize], ((y - dy) * self.w + x0 - dx) as usize);
            }
        }
    }

    pub fn layer(&mut self, src: &[u32], at: (i32, i32), rows: (i32, i32)) {
        self.rows_of(src.len(), at, rows, |px, from| lay(px, &src[from..from + px.len()]));
    }

    pub fn stain(&mut self, mask: &[u8], at: (i32, i32), color: u32, rows: (i32, i32)) {
        self.rows_of(mask.len(), at, rows, |px, from| stain(px, &mask[from..from + px.len()], color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{flat, over, premul};

    fn whole(px: &mut [u32], w: i32) -> Canvas<'_> {
        let h = px.len() as i32 / w;
        Canvas::new(px, (w, h), (0, 0, w, h))
    }

    #[test]
    fn rounded_rect_and_layers() {
        let mut px = vec![0u32; 20 * 20];
        let mut c = whole(&mut px, 20);
        c.rrect((0, 0, 20, 20), 6., flat(0xFF_FF_FF_FF), (0, 20), false);
        assert_eq!(c.px[10 * 20 + 10], 0xFF_FF_FF_FF);
        assert_eq!(c.px[0], 0);
        let mut px2 = vec![0u32; 400];
        let mut d = whole(&mut px2, 20);
        d.stain(&[0xFF; 400], (1, 1), 0xFF_10_20_30, (0, 20));
        assert_eq!((d.px[0], d.px[21]), (0, 0xFF_10_20_30));
    }

    #[test]
    fn shapes_are_drawn_as_their_pixels_one_by_one() {
        let (from, to) = (0xC0_60_40_20, 0x80_00_30_70);
        let reference = |rect: Area, r: Radii, stroke: bool| {
            let mut px = vec![0x90_10_20_30u32; 40 * 40];
            let f = (rect.0 as f32, rect.1 as f32, rect.2 as f32, rect.3 as f32);
            let inner = (f.0 + 1., f.1 + 1., f.2 - 1., f.3 - 1.);
            for y in rect.1.max(0)..rect.3.min(40) {
                let color = lerp(from, to, ((y - rect.1) * 255 / (rect.3 - rect.1).max(1)) as u32);
                for x in rect.0.max(0)..rect.2.min(40) {
                    let p = (x as f32 + 0.5, y as f32 + 0.5);
                    let c = coverage(p, f, r) - if stroke { coverage(p, inner, r.inner()) } else { 0. };
                    let p = &mut px[(y * 40 + x) as usize];
                    *p = over(*p, fade(color, (c.max(0.) * 255.) as u32));
                }
            }
            px
        };
        let cases = [
            ((0, 0, 40, 40), Radii::from(6.)),
            ((3, 5, 30, 38), 8f32.into()),
            ((-4, -2, 44, 20), 0f32.into()),
            ((10, 10, 13, 13), 2f32.into()),
            ((10, 10, 11, 30), 0f32.into()),
            ((5, 5, 29, 29), 12f32.into()),
            ((0, 0, 40, 40), Radii([0., 12., 4., 16.])),
            ((3, 5, 30, 38), Radii([16., 0., 0., 8.])),
            ((-10, 5, 30, 60), Radii([3., 9., 16., 0.])),
        ];
        for (rect, r) in cases {
            for stroke in [false, true] {
                let mut px = vec![0x90_10_20_30u32; 40 * 40];
                whole(&mut px, 40).rrect(rect, r, (from, to), (0, 40), stroke);
                assert!(px == reference(rect, r, stroke), "{rect:?} r={r:?} stroke={stroke}");
            }
            let mut px = vec![0x90_10_20_30u32; 40 * 40];
            let color = |y: i32| lerp(from, to, ((y - rect.1) * 255 / (rect.3 - rect.1).max(1)) as u32);
            whole(&mut px, 40).rrect_with(rect, r, (0, 40), |line, (_, y)| line.fill(color(y)));
            assert!(px == reference(rect, r, false), "{rect:?} r={r:?} row by row");
        }
    }

    #[test]
    fn a_part_drawn_again_shows_the_same_pixels_and_touches_no_other() {
        let drawn = |px: &mut [u32], area: Area| {
            let mut c = Canvas::new(px, (40, 40), area);
            c.wipe();
            c.rrect((2, 3, 38, 36), Radii([0., 12., 4., 16.]), (0xC0_60_40_20, 0x80_00_30_70), (0, 40), false);
            c.stain(&[0x70; 1600], (3, -2), 0xFF_FF_FF_FF, (0, 40));
            c.layer(&[0x40_10_20_30; 1600], (-5, 7), (0, 30));
            c.rrect_with((-4, 8, 30, 60), 6., (0, 40), |line, (x, y)| {
                line.iter_mut().zip(x..).for_each(|(p, x)| *p = premul((x * 5 + y) as u32, 90));
            });
            c.rrect((2, 3, 38, 36), 8., flat(0x90_20_20_20), (0, 40), true);
        };
        let mut all = vec![0u32; 1600];
        drawn(&mut all, (0, 0, 40, 40));
        for area in [(0, 0, 40, 9), (5, 5, 20, 30), (30, 0, 50, 50), (-3, -3, 4, 4), (12, 20, 12, 30), (9, 9, 2, 2), (0, 35, 40, 40)] {
            let mut again = all.clone();
            drawn(&mut again, area);
            assert!(again == all, "{area:?} is drawn as before");
            let mut part = vec![7u32; 1600];
            drawn(&mut part, area);
            let inside = |i: i32| (area.0..area.2).contains(&(i % 40)) && (area.1..area.3).contains(&(i / 40));
            assert!((0..1600).all(|i| part[i as usize] == if inside(i) { all[i as usize] } else { 7 }), "{area:?} only");
        }
    }

    #[test]
    fn rounded_corners_cover_the_right_amount() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        for (o, r) in [(0., (0., 0., 20., 20.)), (10., (10., 10., 30., 30.))] {
            assert!(near(coverage((o + 1.5, o + 1.5), r, 6.), 0.136) && near(coverage((o + 1.5, o + 2.5), r, 6.), 0.799), "{o}");
            assert!(near(coverage((o + 0.5, o + 0.5), r, 6.), 0.) && near(coverage((o + 10.5, o + 0.5), r, 6.), 1.));
            assert!(near(coverage((o + 18.5, o + 17.5), r, 6.), 0.799) && near(coverage((o + 25.5, o + 10.5), r, 6.), 0.));
        }
    }

    #[test]
    fn each_corner_takes_its_own_radius() {
        let mut px = vec![0u32; 40 * 40];
        whole(&mut px, 40).rrect((0, 0, 40, 40), Radii([0., 12., 4., 16.]), flat(0xFF_FF_FF_FF), (0, 40), false);
        let at = |x: usize, y: usize| px[y * 40 + x];
        assert_eq!((at(0, 0), at(39, 0), at(39, 39), at(0, 39)), (0xFF_FF_FF_FF, 0, 0, 0), "only the square corner is filled");
        assert_eq!((at(38, 1), at(38, 37), at(3, 36)), (0, 0xFF_FF_FF_FF, 0), "each curve has its own size");
    }

    #[test]
    fn layers_shift_and_tint_their_mask() {
        let mut mask = vec![0u8; 400];
        mask[7 * 20 + 5] = 0x80;
        let mut px = vec![0u32; 400];
        whole(&mut px, 20).stain(&mask, (-2, -3), 0xFF_10_20_30, (0, 20));
        assert_eq!((px[4 * 20 + 3], px.iter().filter(|p| **p != 0).count()), (0x80_08_10_18, 1));
        let mut moved = vec![0u32; 400];
        whole(&mut moved, 20).layer(&px, (4, 6), (0, 20));
        assert_eq!((moved[10 * 20 + 7], moved.iter().filter(|p| **p != 0).count()), (0x80_08_10_18, 1));
        let full = vec![0xFFu8; 400];
        let mut px = vec![0u32; 400];
        whole(&mut px, 20).stain(&full, (-1, -1), 0xFF_10_20_30, (0, 20));
        assert_eq!((px[18 * 20 + 18], px[19 * 20 + 18], px[18 * 20 + 19]), (0xFF_10_20_30, 0, 0));
        let mut px = vec![0u32; 400];
        whole(&mut px, 20).stain(&full[..3 * 20], (0, 5), 0xFF_10_20_30, (0, 20));
        let drawn: Vec<usize> = (0..20).filter(|y| px[y * 20 + 7] != 0).collect();
        assert_eq!(drawn, [5, 6, 7], "a layer may hold a few rows only");
    }
}
