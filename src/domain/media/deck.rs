use super::{border::Area, spots::within};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Play,
    Back,
    On,
    Sound,
    Pin,
    Full,
    Shut,
    Line,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kind {
    pub live: bool,
    pub many: bool,
    pub apart: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub bar: Area,
    pub keys: Vec<(Part, Area)>,
    pub line: Option<Area>,
    pub clock: Option<Area>,
}

const KEY: i32 = 28;
const PAD: i32 = 4;
const GAP: i32 = 8;
const LINE: i32 = 14;
const CLOCK: i32 = 60;
const WIDEST: i32 = 720;

pub fn deck((x0, y0, x1, y1): Area, kind: Kind, s: impl Fn(i32) -> i32) -> Option<Deck> {
    let (key, pad, gap, high) = (s(KEY), s(PAD), s(GAP), if kind.live { 0 } else { s(LINE) });
    let (w, h) = (x1 - x0, y1 - y0);
    let side = ((w - s(WIDEST)) / 2).max(0);
    let (x0, x1) = (x0 + side, x1 - side);
    if w < 3 * key + 2 * (pad + gap) || h < 2 * key + 2 * (pad + gap) + high {
        let (x, y) = ((x0 + x1 - key) / 2, (y0 + y1 - key) / 2);
        let bar = (x - pad, y - pad, x + key + pad, y + key + pad);
        return (w >= key + 2 * pad && h >= key + 2 * pad).then(|| Deck {
            bar,
            keys: vec![(Part::Play, (x, y, x + key, y + key))],
            line: None,
            clock: None,
        });
    }
    let bar = (x0 + gap, y1 - gap - 2 * pad - key - high, x1 - gap, y1 - gap);
    let y = bar.3 - pad - key;
    let mut left = bar.0 + pad;
    let mut right = bar.2 - pad;
    let mut keys = vec![];
    let mut put = |part: Part, end: bool, left: &mut i32, right: &mut i32| {
        if *right - *left < key {
            return;
        }
        let x = if end { *right - key } else { *left };
        *(if end { right } else { left }) += if end { -key } else { key };
        keys.push((part, (x, y, x + key, y + key)));
    };
    put(Part::Play, false, &mut left, &mut right);
    if kind.apart {
        put(Part::Shut, true, &mut left, &mut right);
    }
    put(Part::Full, true, &mut left, &mut right);
    put(Part::Pin, true, &mut left, &mut right);
    if kind.many && right - left >= 3 * key {
        put(Part::Back, false, &mut left, &mut right);
        put(Part::On, false, &mut left, &mut right);
    }
    put(Part::Sound, false, &mut left, &mut right);
    let clock = (right - left >= s(CLOCK)).then_some((left + pad, y, right - pad, y + key));
    let line = (!kind.live).then_some((bar.0 + 2 * pad, bar.1 + pad, bar.2 - 2 * pad, y));
    Some(Deck { bar, keys, line, clock })
}

impl Deck {
    pub fn hit(&self, p: (i32, i32)) -> Option<Part> {
        let key = self.keys.iter().find(|(_, a)| within(*a, p)).map(|k| k.0);
        key.or_else(|| self.line.is_some_and(|a| within(a, p)).then_some(Part::Line))
    }

    pub fn ratio(&self, x: i32) -> f64 {
        self.line.map_or(0., |(l, _, r, _)| ((x - l) as f64 / (r - l).max(1) as f64).clamp(0., 1.))
    }
}

pub fn clock(t: f64) -> String {
    let t = if t.is_finite() { t.max(0.) as u64 } else { 0 };
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

pub fn louder(volume: u8, muted: bool, by: i32) -> (u8, bool) {
    let from = if muted && by > 0 { 0 } else { volume as i32 };
    let to = (from + by * 5).clamp(0, 100) as u8;
    (to, to == 0 || muted && by < 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILM: Kind = Kind { live: false, many: false, apart: false };

    fn at(d: &Deck, p: Part) -> Area {
        d.keys.iter().find(|k| k.0 == p).unwrap().1
    }

    #[test]
    fn the_buttons_stand_in_a_bar_at_the_bottom_of_the_film() {
        let d = deck((0, 34, 480, 304), FILM, |v| v).unwrap();
        assert_eq!(d.bar, (8, 246, 472, 296));
        assert_eq!(
            (at(&d, Part::Play), at(&d, Part::Full), at(&d, Part::Pin)),
            ((12, 264, 40, 292), (440, 264, 468, 292), (412, 264, 440, 292))
        );
        assert_eq!((d.line, d.clock), (Some((16, 250, 464, 264)), Some((72, 264, 408, 292))));
        for (part, a) in &d.keys {
            assert_eq!(d.hit((a.0, a.1)), Some(*part));
        }
        assert_eq!((d.hit((100, 255)), d.hit((100, 280)), d.hit((100, 100))), (Some(Part::Line), None, None));
        assert_eq!((d.ratio(16), d.ratio(240), d.ratio(9000)), (0., 0.5, 1.));
    }

    #[test]
    fn on_a_whole_screen_the_buttons_stay_together() {
        let d = deck((0, 0, 1920, 1080), FILM, |v| v).unwrap();
        assert_eq!((d.bar.0, d.bar.2), (608, 1312));
    }

    #[test]
    fn a_live_stream_has_no_timeline_and_a_slideshow_has_its_arrows() {
        let d = deck((0, 0, 480, 270), Kind { live: true, many: true, apart: false }, |v| v).unwrap();
        assert_eq!((d.line, d.bar), (None, (8, 226, 472, 262)));
        assert_eq!(d.keys.iter().map(|k| k.0).collect::<Vec<_>>(), [Part::Play, Part::Full, Part::Pin, Part::Back, Part::On, Part::Sound]);
    }

    #[test]
    fn a_floating_film_can_be_closed_from_its_corner() {
        let d = deck((0, 0, 480, 270), Kind { apart: true, ..FILM }, |v| v).unwrap();
        assert_eq!((at(&d, Part::Shut), at(&d, Part::Full)), ((440, 230, 468, 258), (412, 230, 440, 258)));
    }

    #[test]
    fn a_tiny_film_keeps_what_fits() {
        let wide = |w: i32, many: bool| deck((0, 0, w, 200), Kind { many, ..FILM }, |v| v).map(|d| (d.keys.len(), d.clock.is_some()));
        assert_eq!(
            (wide(108, true), wide(160, true), wide(240, true), wide(36, false), wide(30, false)),
            (Some((3, false)), Some((4, false)), Some((6, false)), Some((1, false)), None)
        );
        let d = deck((0, 0, 400, 60), FILM, |v| v).unwrap();
        assert_eq!((d.keys.len(), d.bar), (1, (182, 12, 218, 48)), "a low zone only has its play button, in the middle");
        for w in 36..600 {
            let d = deck((0, 0, w, 300), Kind { many: true, ..FILM }, |v| v).unwrap();
            let mut xs: Vec<_> = d.keys.iter().map(|k| k.1).collect();
            xs.sort();
            assert!(xs.windows(2).all(|p| p[0].2 <= p[1].0) && xs.iter().all(|a| a.0 >= d.bar.0 && a.2 <= d.bar.2), "{w}");
        }
    }

    #[test]
    fn times_are_short_and_the_volume_stays_in_its_range() {
        assert_eq!(
            [0., 9.9, 65., 3600., 36_061., -3., f64::NAN].map(clock),
            ["0:00", "0:09", "1:05", "1:00:00", "10:01:01", "0:00", "0:00"]
        );
        assert_eq!((louder(50, false, 1), louder(98, false, 1), louder(5, false, -1)), ((55, false), (100, false), (0, true)));
        assert_eq!((louder(80, true, 1), louder(80, true, -1)), ((5, false), (75, true)), "a muted film comes back softly");
    }
}
