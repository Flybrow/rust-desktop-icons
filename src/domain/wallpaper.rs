use super::part::overlap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Center,
    Tile,
    Stretch,
    Whole,
    Fill,
    Span,
}

pub type Rect = (i32, i32, i32, i32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    tile: bool,
}

pub fn drawn(fit: Fit, image: (i32, i32), (l, t, r, b): Rect) -> Drawn {
    let (iw, ih) = (image.0.max(1) as f64, image.1.max(1) as f64);
    let (sw, sh) = ((r - l) as f64, (b - t) as f64);
    let (kx, ky) = (sw / iw, sh / ih);
    let (w, h) = match fit {
        Fit::Center | Fit::Tile => (iw, ih),
        Fit::Stretch => (sw, sh),
        Fit::Whole => (iw * kx.min(ky), ih * kx.min(ky)),
        Fit::Fill | Fit::Span => (iw * kx.max(ky), ih * kx.max(ky)),
    };
    let tile = fit == Fit::Tile;
    let (dx, dy) = if tile { (0., 0.) } else { ((sw - w) / 2., (sh - h) / 2.) };
    Drawn { x: l as f64 + dx, y: t as f64 + dy, w, h, tile }
}

impl Drawn {
    pub fn at(&self, (x, y): (i32, i32), (cols, rows): (i32, i32)) -> Option<usize> {
        let (mut u, mut v) = ((x as f64 + 0.5 - self.x) / self.w, (y as f64 + 0.5 - self.y) / self.h);
        if self.tile {
            (u, v) = (u.rem_euclid(1.), v.rem_euclid(1.));
        }
        let inside = (0. ..1.).contains(&u) && (0. ..1.).contains(&v);
        inside.then(|| (v * rows as f64) as usize * cols as usize + (u * cols as f64) as usize)
    }
}

pub fn thumb((w, h): (u32, u32), max: u32) -> (u32, u32) {
    let k = (max as f64 / w.max(h).max(1) as f64).min(1.);
    (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1))
}

pub fn beyond(area: Rect, screens: &[Rect]) -> bool {
    screens.iter().any(|s| (s.0, s.1) != (0, 0) && overlap(area, *s).is_some())
}

pub fn source(cached: &[u8]) -> Option<String> {
    let text: Vec<u16> = super::text::utf16(cached.get(24..)?).take_while(|c| *c != 0).collect();
    String::from_utf16(&text).ok().filter(|s| !s.is_empty())
}

pub fn past_edges(px: &mut [u32], area: Rect, screens: &[Rect]) {
    let seen: Vec<Rect> = screens.iter().filter_map(|s| overlap(area, *s)).collect();
    let size = |r: &Rect| (r.2 - r.0) * (r.3 - r.1);
    let bare = seen.iter().map(size).sum::<i32>() < size(&area);
    let Some(home) = seen.iter().copied().max_by_key(size).filter(|_| bare) else { return };
    let at = |x: i32, y: i32| ((y - area.1) * (area.2 - area.0) + x - area.0) as usize;
    for y in area.1..area.3 {
        for x in area.0..area.2 {
            if !seen.iter().any(|r| (r.0..r.2).contains(&x) && (r.1..r.3).contains(&y)) {
                px[at(x, y)] = px[at(x.clamp(home.0, home.2 - 1), y.clamp(home.1, home.3 - 1))];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Rect = (-1920, 0, 0, 1080);

    #[test]
    fn a_picture_is_placed_like_the_windows_desktop_places_it() {
        let at = |fit, image, p| drawn(fit, image, LEFT).at(p, (4, 4));
        assert_eq!((at(Fit::Fill, (3840, 2160), (-1920, 0)), at(Fit::Fill, (3840, 2160), (-1, 1079))), (Some(0), Some(15)));
        assert_eq!(drawn(Fit::Fill, (1000, 1000), LEFT).at((-1920, 0), (8, 8)), Some(8), "a square picture loses its top and bottom");
        assert_eq!(at(Fit::Whole, (1000, 1000), (-1920, 540)), None, "or shows the background color beside it");
        assert_eq!(at(Fit::Whole, (1000, 1000), (-960, 0)), Some(2));
        assert_eq!((at(Fit::Stretch, (10, 1000), (-1920, 0)), at(Fit::Stretch, (10, 1000), (-1, 1079))), (Some(0), Some(15)));
        assert_eq!((at(Fit::Center, (100, 100), (-1920, 0)), at(Fit::Center, (100, 100), (-1010, 490))), (None, Some(0)));
        assert_eq!((at(Fit::Tile, (100, 100), (-1920, 0)), at(Fit::Tile, (100, 100), (-1820, 199))), (Some(0), Some(12)));
        assert_eq!(drawn(Fit::Span, (3840, 1080), (-1920, 0, 1920, 1080)).at((0, 0), (4, 4)), Some(2), "one picture over both screens");
    }

    #[test]
    fn every_point_of_a_screen_reads_inside_the_picture() {
        for fit in [Fit::Center, Fit::Tile, Fit::Stretch, Fit::Whole, Fit::Fill, Fit::Span] {
            for image in [(1, 1), (3, 5000), (5000, 3), (640, 480)] {
                let d = drawn(fit, image, LEFT);
                let points = (-1920..0).step_by(37).flat_map(|x| (0..1080).step_by(31).map(move |y| (x, y)));
                assert!(points.filter_map(|p| d.at(p, (7, 3))).all(|i| i < 21), "{fit:?} {image:?}");
            }
        }
    }

    #[test]
    fn only_a_fence_that_reaches_another_screen_needs_its_picture() {
        let (main, right) = ((0, 0, 1920, 1080), (1920, 0, 3840, 1080));
        assert!(!beyond((-44, -44, 400, 300), &[main, right]), "nothing is drawn past an edge without a screen");
        assert!(beyond((1800, 0, 1950, 300), &[main, right]) && beyond((-44, 0, 400, 300), &[LEFT, main]));
    }

    #[test]
    fn past_the_edge_of_the_screens_the_wallpaper_goes_on() {
        let area = (-3, -2, 5, 6);
        let points = || (area.1..area.3).flat_map(|y| (area.0..area.2).map(move |x| (x, y)));
        let color = |(x, y): (i32, i32)| (100 + 10 * y + x) as u32;
        let painted = |screens: &[Rect]| {
            let on = |(x, y)| screens.iter().any(|s| overlap((x, y, x + 1, y + 1), *s).is_some());
            let mut px: Vec<u32> = points().map(|p| if on(p) { color(p) } else { 0 }).collect();
            past_edges(&mut px, area, screens);
            points().zip(px).collect::<Vec<_>>()
        };
        let main = (0, 0, 1920, 1080);
        assert!(painted(&[main]).into_iter().all(|((x, y), c)| c == color((x.max(0), y.max(0)))), "no black beside a fence in a corner");
        let two = painted(&[main, (-1920, 0, 0, 1080)]);
        assert!(
            two.iter().all(|&((x, y), c)| if y >= 0 { c == color((x, y)) } else { c == color((x.max(0), 0)) }),
            "the other screen keeps its own"
        );
        assert!(painted(&[]).iter().all(|(_, c)| *c == 0) && painted(&[(-9, -9, 9, 9)]).iter().all(|(p, c)| *c == color(*p)));
    }

    #[test]
    fn windows_notes_which_picture_its_copy_was_made_from() {
        let text: Vec<u8> = "C:\\w\\a.jpg\0junk".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(source(&[vec![7; 24], text].concat()).as_deref(), Some("C:\\w\\a.jpg"));
        assert_eq!((source(&[7; 24]), source(&[7; 3])), (None, None));
    }

    #[test]
    fn pictures_are_read_small() {
        assert_eq!((thumb((3840, 2160), 480), thumb((100, 50), 480), thumb((1, 9000), 480)), ((480, 270), (100, 50), (1, 480)));
        assert_eq!(overlap((-100, 0, 50, 50), LEFT), Some((-100, 0, 0, 50)));
        assert_eq!(overlap((0, 0, 50, 50), LEFT), None);
    }
}
