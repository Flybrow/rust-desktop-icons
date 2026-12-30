mod wood;

use super::{Radii, canvas::coverage};
use crate::domain::media::border::{Area, Border};
use wood::{OAK, WALNUT, noise};

pub const PAPER: u32 = 0xFF_FA_F9_F6;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

struct Spot {
    side: Side,
    along: f32,
    depth: f32,
    inner: f32,
    seam: f32,
}

fn spot((x, y): (f32, f32), (w, h): (f32, f32), hole: (f32, f32, f32, f32)) -> Spot {
    let all =
        [(Side::Left, x, hole.0, y), (Side::Top, y, hole.1, x), (Side::Right, w - x, w - hole.2, y), (Side::Bottom, h - y, h - hole.3, x)];
    let part = |i: usize| all[i].1 / all[i].2.max(1.);
    let mut order = [0, 1, 2, 3];
    order.sort_by(|a, b| part(*a).total_cmp(&part(*b)));
    let (side, depth, thick, along) = all[order[0]];
    Spot { side, along, depth, inner: thick - depth, seam: (part(order[1]) - part(order[0])) * thick }
}

fn lit(side: Side) -> f32 {
    match side {
        Side::Top => 1.,
        Side::Left => 0.7,
        Side::Right => -0.7,
        Side::Bottom => -1.,
    }
}

fn painted(border: Border, p: &Spot) -> [f32; 3] {
    let seed = p.side as u32 * 97 + 13;
    match border {
        Border::Oak => OAK.at(p.along, p.depth, seed),
        Border::Walnut => WALNUT.at(p.along, p.depth, seed),
        Border::White => {
            let brush = (noise(p.along / 40., p.depth / 1.1, seed) - 0.5) * 7.;
            [244. + brush, 242. + brush, 237. + brush]
        }
        _ => {
            let brush = (noise(p.along / 46., p.depth / 1.2, seed) - 0.5) * 6.;
            [41. + brush, 41. + brush, 44. + brush]
        }
    }
}

fn relief(border: Border, p: &Spot, s: f32) -> f32 {
    let (light, soft) = (lit(p.side), if border == Border::White { 0.42 } else { 1. });
    let edge = (1. - p.depth / (1.3 * s)).clamp(0., 1.);
    let lip = (1. - p.inner / (2.6 * s)).clamp(0., 1.);
    let face = 1. - 2. * p.depth / (p.depth + p.inner).max(1.);
    let shape = light * (edge * 0.3 + face * 0.085 - lip * 0.38) - if light < 0. { edge * 0.08 } else { lip * 0.1 };
    let seam = (1. - p.seam / (0.7 * s)).clamp(0., 1.) * 0.24;
    1. + (shape - seam) * soft
}

fn board(border: Border, p: &Spot, (x, y): (f32, f32), s: f32) -> [f32; 3] {
    let tooth = (noise(x / 1.4, y / 1.4, 3) - 0.5) * 3. - (1. - p.depth / s).clamp(0., 1.) * 30.;
    let base = [250. + tooth, 249. + tooth, 246. + tooth];
    if border == Border::Instant {
        return base;
    }
    let cut = 2.2 * s;
    if p.inner >= cut {
        let line = (1. - (p.inner - cut) / (0.9 * s)).clamp(0., 1.) * 14.;
        return base.map(|c| c - line);
    }
    let k = if lit(p.side) > 0. { 0.80 + 0.06 * p.inner / cut } else { 1.02 };
    base.map(|c| c * k)
}

fn cast(d: f32, reach: f32, most: f32) -> f32 {
    let k = (1. - d / reach).clamp(0., 1.);
    k * k * most
}

fn shadow((x, y): (f32, f32), hole: (f32, f32, f32, f32), border: Border, s: f32) -> f32 {
    let (deep, reach) = if border.paper() { (0.16, 3.) } else { (0.46, 8.) };
    let (l, t, r, b) = (x - hole.0, y - hole.1, hole.2 - x, hole.3 - y);
    let far = [cast(l, reach * s, deep * 0.85), cast(t, reach * s, deep), cast(r, 2.5 * s, deep * 0.4), cast(b, 2.5 * s, deep * 0.4)];
    1. - far.iter().fold(1., |k, d| k * (1. - d))
}

fn packed(c: [f32; 3], k: f32) -> u32 {
    let ch = |v: f32| (v * k).round().clamp(0., 255.) as u32;
    0xFF00_0000 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2])
}

pub fn ring(border: Border, (w, h): (i32, i32), hole: Area, round: Radii, s: f32) -> Vec<u32> {
    let mut px = vec![0; (w.max(0) * h.max(0)) as usize];
    let (fw, fh, inner) = (w as f32, h as f32, (hole.0 as f32, hole.1 as f32, hole.2 as f32, hole.3 as f32));
    let reach = (9. * s) as i32;
    for y in 0..h {
        for x in 0..w {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            let i = (y * w + x) as usize;
            if (hole.0..hole.2).contains(&x) && (hole.1..hole.3).contains(&y) {
                let near = [x - hole.0, y - hole.1, hole.2 - x, hole.3 - y].into_iter().min().unwrap_or(0);
                if near <= reach {
                    px[i] = ((shadow(at, inner, border, s) * 255.) as u32) << 24;
                }
                continue;
            }
            let p = spot(at, (fw, fh), inner);
            let color =
                if border.paper() { packed(board(border, &p, at, s), 1.) } else { packed(painted(border, &p), relief(border, &p, s)) };
            let c = coverage(at, (0., 0., fw, fh), round);
            px[i] = if c >= 1. { color } else { super::fade(color, (c * 255.) as u32) };
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(b: Border) -> (Vec<u32>, Area) {
        let hole = b.hole((0, 0, 200, 150), |v| v);
        (ring(b, (200, 150), hole, 8f32.into(), 1.), hole)
    }

    fn luma(p: u32) -> i32 {
        ((p >> 16 & 0xFF) * 30 + (p >> 8 & 0xFF) * 59 + (p & 0xFF) * 11) as i32 / 100
    }

    #[test]
    fn a_frame_covers_the_edge_and_leaves_the_picture_visible() {
        for b in Border::ALL.into_iter().filter(|b| b.wooden() || b.paper()) {
            let (px, hole) = made(b);
            let at = |x: i32, y: i32| px[(y * 200 + x) as usize];
            assert_eq!((at(100, 75), at(0, 0)), (0, 0), "{b:?}: the middle and the rounded corner are clear");
            for (x, y) in [(100, 1), (1, 75), (198, 75), (100, 148), (hole.0 - 1, 75), (100, hole.3)] {
                assert_eq!(at(x, y) >> 24, 255, "{b:?} at {x},{y}");
            }
            assert!(at(100, hole.1) >> 24 > 0 && at(100, hole.1) & 0xFF_FFFF == 0, "{b:?}: the frame casts a shadow on the picture");
        }
    }

    #[test]
    fn light_comes_from_the_top_left() {
        for b in [Border::Oak, Border::Walnut, Border::Black, Border::White] {
            let (px, _) = made(b);
            let row = |y: i32| (40..160).map(|x| luma(px[(y * 200 + x) as usize])).sum::<i32>();
            assert!(row(0) > row(149), "{b:?}");
        }
    }

    #[test]
    fn each_material_has_its_own_tone() {
        let tone = |b: Border| {
            let (px, hole) = made(b);
            (20..180).map(|x| luma(px[(hole.1 / 2 * 200 + x) as usize])).sum::<i32>() / 160
        };
        let all = [Border::White, Border::Oak, Border::Walnut, Border::Black].map(tone);
        assert!(all.windows(2).all(|w| w[0] > w[1] + 20), "{all:?}");
    }
}
