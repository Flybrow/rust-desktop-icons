use super::{
    border::{Area, Border},
    deck::{Kind, deck},
    fit::fit,
    link::{parse, playlist, shortcut},
    page::page,
    svg::root,
};
use proptest::prelude::*;

const WEB: [&str; 26] = [
    "https",
    "rtsp",
    "://",
    ":",
    "/",
    "@",
    "?",
    "#",
    "&",
    "=",
    "%",
    "%4",
    "%zz",
    "youtube.com",
    "youtu.be",
    "twitch.tv",
    "watch",
    "v",
    "list",
    "t",
    "99999999999h",
    "cam",
    ".m3u8",
    ".",
    "é",
    "dQw4w9WgXcQ",
];
const MARKS: [&str; 20] = [
    "<", ">", "<!--", "-->", "svg", "<svg ", ":", "\"", "'", "=", "/", " ", "\n", "width", "height", "viewBox", "0 0 5 5", "-1", "1e39",
    "é",
];

fn scraps(words: &'static [&'static str]) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(words.to_vec()), 0..24).prop_map(|w| w.concat())
}

fn border() -> impl Strategy<Value = Border> {
    prop::sample::select(Border::ALL.into_iter().chain([Border::Grip]).collect::<Vec<_>>())
}

fn inside((a, b, c, d): Area, (x0, y0, x1, y1): Area) -> bool {
    a >= x0 && b >= y0 && c <= x1 && d <= y1 && a < c && b < d
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(600))]

    #[test]
    fn a_picture_never_leaves_its_frame(
        b in border(),
        zone in (24..4000i32, 24..3000i32),
        picture in (0..20_000i32, 0..20_000i32),
        whole: bool,
        k in 1..4i32,
    ) {
        let zone = (0, 0, zone.0 * k, zone.1 * k);
        let hole = b.hole(zone, |v| v * k);
        prop_assert!(inside(hole, zone), "{b:?} {hole:?}");
        let f = fit(whole, picture, hole);
        prop_assert!(inside(f.to, hole) && f.crop.iter().all(|v| (0. ..=1.).contains(v)));
        prop_assert!(f.crop[0] <= f.crop[2] && f.crop[1] <= f.crop[3]);
    }

    #[test]
    fn the_controls_never_overlap_nor_leave_their_bar(w in 1..3000i32, h in 1..2000i32, live: bool, many: bool, apart: bool, k in 1..4i32) {
        if let Some(d) = deck((0, 0, w, h), Kind { live, many, apart }, |v| v * k) {
            prop_assert!(inside(d.bar, (0, 0, w, h)));
            let all: Vec<Area> = d.keys.iter().map(|k| k.1).chain(d.clock).collect();
            for (i, a) in all.iter().enumerate() {
                prop_assert!(inside(*a, d.bar) && all[i + 1..].iter().all(|b| a.2 <= b.0 || b.2 <= a.0), "{all:?}");
            }
        }
    }

    #[test]
    fn whatever_is_typed_gives_a_clean_address_or_none(text in prop_oneof![scraps(&WEB), any::<String>()]) {
        if let Some((url, _)) = parse(&text) {
            prop_assert_eq!(parse(&url), Some((url, None)));
        }
        page(&text);
        shortcut(&format!("[InternetShortcut]\nURL={text}"));
        prop_assert!(playlist(&text).iter().all(|l| parse(l).is_some()));
    }

    #[test]
    fn whatever_a_drawing_says_its_shape_can_be_drawn(text in prop_oneof![scraps(&MARKS), any::<String>()]) {
        if let Some(r) = root(&text) {
            prop_assert!(r.size.0 > 0. && r.size.1 > 0. && r.size.0.is_finite() && r.size.1.is_finite(), "{r:?}");
        }
    }
}
