use super::border::Area;
use crate::domain::screens::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub crop: [f32; 4],
    pub to: Area,
}

pub fn fit(whole: bool, (iw, ih): (i32, i32), (x0, y0, x1, y1): Area) -> Fit {
    let (iw, ih) = (iw.max(1) as f64, ih.max(1) as f64);
    let (w, h) = ((x1 - x0).max(1), (y1 - y0).max(1));
    let (kx, ky) = (w as f64 / iw, h as f64 / ih);
    if whole {
        let k = kx.min(ky);
        let size = |v: f64, most: i32| ((v * k).round() as i32).clamp(1, most);
        let (fw, fh) = (size(iw, w), size(ih, h));
        let (x, y) = (x0 + (w - fw) / 2, y0 + (h - fh) / 2);
        return Fit { crop: [0., 0., 1., 1.], to: (x, y, x + fw, y + fh) };
    }
    let k = kx.max(ky);
    let side = |seen: f64| ((1. - seen.min(1.)) / 2.) as f32;
    let (cx, cy) = (side(w as f64 / (iw * k)), side(h as f64 / (ih * k)));
    Fit { crop: [cx, cy, 1. - cx, 1. - cy], to: (x0, y0, x1, y1) }
}

pub fn whole(size: (i32, i32), area: Area) -> (i32, i32) {
    let (x0, y0, x1, y1) = fit(true, size, area).to;
    (x1 - x0, y1 - y0)
}

pub fn inside(size: (i32, i32), [x, y, w, h]: Rect, least: (i32, i32)) -> Rect {
    let (iw, ih) = whole(size, (0, 0, w, h));
    let (iw, ih) = (iw.max(least.0.min(w)), ih.max(least.1.min(h)));
    [x + (w - iw) / 2, y + (h - ih) / 2, iw, ih]
}

pub fn seen([l0, t0, r0, b0]: [f32; 4], [l, t, r, b]: [f32; 4]) -> [f32; 4] {
    let (w, h) = ((r0 - l0).max(f32::EPSILON), (b0 - t0).max(f32::EPSILON));
    [(l - l0) / w, (t - t0) / h, (r - l0) / w, (b - t0) / h]
}

pub fn part([l, t, r, b]: [f32; 4], (x0, y0, x1, y1): Area, seen: Area) -> [f32; 4] {
    let at = |lo: f32, hi: f32, (from, to): (i32, i32), v: i32| lo + (hi - lo) * (v - from) as f32 / (to - from).max(1) as f32;
    let (x, y) = (|v| at(l, r, (x0, x1), v), |v| at(t, b, (y0, y1), v));
    [x(seen.0), y(seen.1), x(seen.2), y(seen.3)]
}

pub fn cut((x0, y0, x1, y1): Area, (l, t, r, b): Area, [tl, tr, br, bl]: [i32; 4]) -> (Area, [i32; 4]) {
    let (cx0, cy0, cx1, cy1) = (x0.max(l), y0.max(t), x1.min(r), y1.min(b));
    let clip = (cx0, cy0, cx1.max(cx0), cy1.max(cy0));
    let (left, top, right, bottom) = (cx0 == x0, cy0 == y0, cx1 == x1, cy1 == y1);
    let keep = |on: bool, r: i32| if on { r } else { 0 };
    (clip, [keep(left && top, tl), keep(right && top, tr), keep(right && bottom, br), keep(left && bottom, bl)])
}

pub fn at_least((w, h): (i32, i32), (lw, lh): (i32, i32)) -> (i32, i32) {
    let (w, h) = (w.max(1), h.max(1));
    let k = (lw as f64 / w as f64).max(lh as f64 / h as f64).max(1.);
    ((w as f64 * k).ceil() as i32, (h as f64 * k).ceil() as i32)
}

pub const PHOTO: (i32, i32) = (360, 270);
pub const FILM: (i32, i32) = (480, 270);
const SIDES: (f64, f64) = (96., 560.);

pub fn first_size((iw, ih): (i32, i32), like: (i32, i32)) -> (i32, i32) {
    let (iw, ih) = (iw.max(1) as f64, ih.max(1) as f64);
    let k = ((like.0 * like.1) as f64 / (iw * ih)).sqrt().min(SIDES.1 / iw.max(ih));
    let k = k.max(SIDES.0 / iw.min(ih)).min(SIDES.1 / iw.max(ih));
    ((iw * k).round() as i32, (ih * k).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fills_its_frame_and_loses_only_its_sides() {
        let f = fit(false, (4000, 2000), (10, 20, 210, 220));
        assert_eq!((f.to, f.crop), ((10, 20, 210, 220), [0.25, 0., 0.75, 1.]));
        let f = fit(false, (2000, 4000), (0, 0, 200, 200));
        assert_eq!(f.crop, [0., 0.25, 1., 0.75]);
        assert_eq!(fit(false, (300, 200), (0, 0, 150, 100)).crop, [0., 0., 1., 1.]);
    }

    #[test]
    fn a_whole_picture_is_centered_in_its_frame() {
        let f = fit(true, (4000, 2000), (10, 20, 210, 220));
        assert_eq!((f.to, f.crop), ((10, 70, 210, 170), [0., 0., 1., 1.]));
        assert_eq!(fit(true, (10, 10), (0, 0, 300, 100)).to, (100, 0, 200, 100), "a small logo grows to its zone");
        assert_eq!(fit(true, (10_000, 1), (0, 0, 300, 100)).to, (0, 49, 300, 50));
        assert_eq!(fit(true, (0, 0), (0, 0, 0, 0)).to, (0, 0, 1, 1));
    }

    #[test]
    fn a_photo_put_in_a_drawn_box_keeps_its_shape_and_stays_in_it() {
        let least = (120, 80);
        assert_eq!(inside((4000, 3000), [100, 100, 400, 200], least), [166, 100, 267, 200]);
        assert_eq!(inside((400, 200), [0, 0, 300, 300], least), [0, 75, 300, 150]);
        assert_eq!(inside((100, 3000), [0, 0, 300, 300], least), [90, 0, 120, 300], "wide enough for a zone");
        assert_eq!(inside((3000, 100), [0, 0, 100, 60], least), [0, 0, 100, 60], "never past the box");
    }

    #[test]
    fn a_zone_being_resized_reuses_the_part_it_already_has() {
        let all = [0., 0., 1., 1.];
        assert_eq!((seen(all, all), seen([0.25, 0., 0.75, 1.], [0.25, 0., 0.75, 1.])), (all, all));
        assert_eq!(seen(all, [0.25, 0., 0.75, 0.5]), [0.25, 0., 0.75, 0.5]);
        assert_eq!(seen([0.25, 0., 0.75, 1.], all), [-0.5, 0., 1.5, 1.], "what was cut before is missing on both sides");
    }

    #[test]
    fn a_window_of_a_film_shows_the_part_left_by_the_title_bar() {
        let (all, to) = ([0., 0., 1., 1.], (10, 0, 210, 100));
        assert_eq!((part(all, to, to), part(all, to, (10, 25, 210, 100))), (all, [0., 0.25, 1., 1.]));
        assert_eq!(part([0.25, 0., 0.75, 1.], to, (110, 0, 210, 50)), [0.5, 0., 0.75, 0.5]);
        assert!(part(all, (5, 5, 5, 5), (5, 5, 5, 5)).iter().all(|v| v.is_finite()));
    }

    #[test]
    fn a_player_grows_to_its_smallest_size_and_keeps_its_shape() {
        assert_eq!(at_least((480, 270), (200, 200)), (480, 270));
        assert_eq!((at_least((480, 270), (400, 300)), at_least((100, 200), (400, 300))), ((534, 300), (400, 800)));
        assert_eq!((at_least((480, 270), (0, 0)), at_least((0, 0), (200, 200))), ((480, 270), (200, 200)));
    }

    #[test]
    fn a_film_cut_by_the_title_bar_loses_its_round_corners_there() {
        let (to, round) = ((0, 0, 300, 200), [8, 8, 6, 4]);
        assert_eq!(cut(to, to, round), (to, round));
        assert_eq!(cut(to, (0, 34, 300, 200), round), ((0, 34, 300, 200), [0, 0, 6, 4]));
        assert_eq!(cut(to, (0, 0, 266, 200), round), ((0, 0, 266, 200), [8, 0, 0, 4]));
        assert_eq!(cut(to, (0, 400, 300, 500), round).0, (0, 400, 300, 400), "nothing is left of a rolled one");
    }

    #[test]
    fn a_new_zone_takes_the_shape_of_its_picture() {
        assert_eq!((first_size((4000, 3000), PHOTO), first_size((3000, 4000), PHOTO)), ((360, 270), (270, 360)));
        assert_eq!((first_size((1920, 1080), FILM), first_size((1080, 1920), FILM)), ((480, 270), (270, 480)));
        let (w, h) = first_size((6000, 2000), PHOTO);
        assert!((w, h) == (540, 180), "{w}x{h}");
        for size in [(1, 1), (64, 64), (9000, 300), (200, 8000), (0, 0)] {
            let (w, h) = first_size(size, PHOTO);
            assert!((1..=560).contains(&w) && (1..=560).contains(&h) && w.max(h) >= 96, "{size:?} -> {w}x{h}");
        }
    }
}
