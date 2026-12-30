use serde::{Deserialize, Serialize};

pub use crate::domain::part::Area;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Border {
    #[default]
    None,
    Oak,
    Walnut,
    White,
    Black,
    Glass,
    Mat,
    Instant,
    #[serde(skip)]
    Grip,
}

const LEAST: (i32, i32) = (120, 80);
const GRIP: i32 = 5;

impl Border {
    pub const ALL: [Border; 8] =
        [Border::None, Border::Oak, Border::Walnut, Border::White, Border::Black, Border::Glass, Border::Mat, Border::Instant];

    pub fn wooden(self) -> bool {
        matches!(self, Border::Oak | Border::Walnut | Border::White | Border::Black)
    }

    pub fn gripped(self) -> Border {
        if self == Border::None { Border::Grip } else { self }
    }

    pub fn paper(self) -> bool {
        matches!(self, Border::Mat | Border::Instant)
    }

    pub fn insets(self, (w, h): (i32, i32), s: impl Fn(i32) -> i32) -> [i32; 4] {
        let short = w.min(h);
        let part = |pct: i32, lo: i32, hi: i32| (short * pct / 100).clamp(s(lo), s(hi)).min(short / 4);
        match self {
            Border::None => [0; 4],
            Border::Grip => [s(GRIP); 4],
            Border::Oak | Border::Walnut | Border::White | Border::Black => [part(6, 11, 22); 4],
            Border::Glass => [part(4, 8, 14); 4],
            Border::Mat => [part(11, 16, 52); 4],
            Border::Instant => {
                let side = part(6, 9, 22);
                [side, side, side, part(20, 30, 76)]
            }
        }
    }

    pub fn hole(self, (x0, y0, x1, y1): Area, s: impl Fn(i32) -> i32) -> Area {
        let [l, t, r, b] = self.insets((x1 - x0, y1 - y0), s);
        (x0 + l, y0 + t, x1 - r, y1 - b)
    }

    pub fn around(self, (w, h): (i32, i32), s: impl Fn(i32) -> i32) -> (i32, i32) {
        let (mut fw, mut fh) = (w, h);
        for _ in 0..8 {
            let [l, t, r, b] = self.insets((fw, fh), &s);
            (fw, fh) = (w + l + r, h + t + b);
        }
        (fw, fh)
    }

    pub fn driven(self, (w, h): (i32, i32), wide: bool, (iw, ih): (i32, i32), s: impl Fn(i32) -> i32) -> (i32, i32) {
        let ratio = iw.max(1) as f64 / ih.max(1) as f64;
        let (mut fw, mut fh) = if wide { (w, (w as f64 / ratio) as i32) } else { ((h as f64 * ratio) as i32, h) };
        for _ in 0..8 {
            let [l, t, r, b] = self.insets((fw, fh), &s);
            match wide {
                true => fh = ((w - l - r).max(1) as f64 / ratio).round() as i32 + t + b,
                false => fw = ((h - t - b).max(1) as f64 * ratio).round() as i32 + l + r,
            }
        }
        (fw, fh)
    }

    pub fn fitted(self, body: (i32, i32), (iw, ih): (i32, i32), s: impl Fn(i32) -> i32) -> (i32, i32) {
        let (x0, y0, x1, y1) = self.hole((0, 0, body.0, body.1), &s);
        let (iw, ih) = (iw.max(1) as f64, ih.max(1) as f64);
        let k = (((x1 - x0).max(1) as f64 * (y1 - y0).max(1) as f64) / (iw * ih)).sqrt();
        let k = k.max(s(LEAST.0) as f64 / iw).max(s(LEAST.1) as f64 / ih);
        self.around(((iw * k).round() as i32, (ih * k).round() as i32), s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_stay_thin_and_leave_room_for_the_picture() {
        for b in Border::ALL {
            for size in [(120, 80), (360, 240), (240, 520), (1600, 1000)] {
                let (x0, y0, x1, y1) = b.hole((0, 34, size.0, 34 + size.1), |v| v);
                assert!(x1 - x0 >= size.0 / 2 && y1 - y0 >= size.1 / 2, "{b:?} {size:?}");
                assert!(x0 >= 0 && y0 >= 34 && x1 <= size.0 && y1 <= 34 + size.1);
            }
        }
        assert_eq!(Border::None.hole((3, 5, 90, 70), |v| v), (3, 5, 90, 70));
        assert_eq!(Border::Oak.insets((360, 240), |v| v), [14; 4]);
        assert_eq!(Border::Oak.insets((4000, 3000), |v| v * 2), [44; 4], "the thickness follows the scaling and stays bounded");
    }

    #[test]
    fn a_player_that_takes_the_mouse_leaves_the_edges_of_its_zone() {
        for b in Border::ALL {
            assert!(b.gripped().insets((480, 270), |v| v).iter().all(|i| *i >= GRIP), "{b:?}");
        }
        assert_eq!((Border::Grip.around((200, 200), |v| v), Border::Oak.gripped()), ((210, 210), Border::Oak));
        assert!(!Border::ALL.contains(&Border::Grip) && serde_json::to_string(&Border::Grip).is_err());
    }

    #[test]
    fn an_instant_photo_keeps_a_wide_strip_for_its_title() {
        let [l, t, r, b] = Border::Instant.insets((300, 360), |v| v);
        assert!(l == t && t == r && b > 3 * l);
        assert!(Border::Instant.paper() && !Border::Instant.wooden() && Border::Black.wooden());
    }

    #[test]
    fn a_zone_fitted_to_its_picture_cuts_nothing_and_stays_as_big() {
        for b in Border::ALL {
            let (w, h) = b.fitted((400, 400), (4000, 2000), |v| v);
            let (x0, y0, x1, y1) = b.hole((0, 0, w, h), |v| v);
            let (hw, hh) = (x1 - x0, y1 - y0);
            assert!((hw - 2 * hh).abs() <= 3 && w > h, "{b:?}: {hw}x{hh} in {w}x{h}");
            assert!((w * h - 160_000).abs() < 40_000, "{b:?}: {w}x{h}");
        }
        assert_eq!(Border::None.fitted((200, 100), (0, 0), |v| v), (141, 141));
        let (w, h) = Border::None.fitted((120, 80), (100, 3000), |v| v);
        assert_eq!((w, h), (120, 3600), "never narrower than a zone can be");
    }

    #[test]
    fn a_film_keeps_its_shape_while_its_zone_is_resized() {
        for b in Border::ALL {
            for (body, wide) in [((640, 100), true), ((100, 400), false), ((200, 900), true)] {
                let (w, h) = b.driven(body, wide, (1920, 1080), |v| v);
                assert!(if wide { w == body.0 } else { h == body.1 });
                let (x0, y0, x1, y1) = b.hole((0, 0, w, h), |v| v);
                assert!(((x1 - x0) as f64 / (y1 - y0) as f64 - 16. / 9.).abs() < 0.03, "{b:?} {body:?}: {:?}", (x1 - x0, y1 - y0));
            }
        }
        assert_eq!(Border::None.driven((300, 1), true, (0, 0), |v| v), (300, 300));
    }

    #[test]
    fn the_size_around_a_picture_gives_it_back() {
        for b in Border::ALL {
            let (w, h) = b.around((360, 240), |v| v);
            let (x0, y0, x1, y1) = b.hole((0, 0, w, h), |v| v);
            assert!((x1 - x0 - 360).abs() <= 1 && (y1 - y0 - 240).abs() <= 1, "{b:?} {:?}", (x1 - x0, y1 - y0));
        }
    }
}
