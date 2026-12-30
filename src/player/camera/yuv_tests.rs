use super::*;
use proptest::prelude::*;

const ALL: RECT = RECT { left: 0, top: 0, right: 64, bottom: 48 };

fn film(stride: usize, dot: impl Fn(usize, usize) -> (u8, u8, u8)) -> (Vec<u8>, Format) {
    let f = Format { stride, colour: DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, ..Format::plain((64, 48)) };
    let mut b = vec![0; stride * 72];
    for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
        let (l, u, v) = dot(x, y);
        b[y * stride + x] = l;
        (b[(48 + y / 2) * stride + x / 2 * 2], b[(48 + y / 2) * stride + x / 2 * 2 + 1]) = (u, v);
    }
    (b, f)
}

fn near(p: u32, want: u32, by: i32) -> bool {
    p >> 24 == 255 && [16, 8, 0].iter().all(|s| ((p >> s & 255) as i32 - (want >> s & 255) as i32).abs() <= by)
}

#[test]
fn colours_follow_the_matrix_and_the_range() {
    use DXGI_COLOR_SPACE_TYPE as T;
    let cases: [(T, (u8, u8, u8), u32); 8] = [
        (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, (16, 128, 128), 0x000000),
        (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, (235, 128, 128), 0xffffff),
        (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, (63, 102, 240), 0xff0000),
        (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601, (82, 90, 240), 0xff0000),
        (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601, (145, 54, 34), 0x00ff00),
        (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601, (41, 240, 110), 0x0000ff),
        (DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601, (255, 128, 128), 0xffffff),
        (DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601, (76, 85, 255), 0xff0000),
    ];
    for (colour, dot, want) in cases {
        let (b, f) = film(80, |_, _| dot);
        let px = paint(&b, &Format { colour, ..f }, &ALL, (33, 21)).unwrap();
        assert!(px.len() == 693 && px.iter().all(|p| near(*p, want, 2)), "{want:06x} {:08x}", px[0]);
    }
}

#[test]
fn a_ramp_stays_a_ramp_at_any_size() {
    let (b, f) = film(64, |x, y| (16 + (x + y) as u8 * 2, 128, 128));
    for size in [(64, 48), (32, 24), (40, 30), (13, 9), (100, 90), (640, 480), (1, 1)] {
        let px = paint(&b, &f, &ALL, size).unwrap();
        for (i, p) in px.iter().enumerate() {
            let (x, y) = ((i as i32 % size.0) as f32 + 0.5, (i as i32 / size.0) as f32 + 0.5);
            let at = (x * 64. / size.0 as f32 - 0.5).clamp(0., 63.) + (y * 48. / size.1 as f32 - 0.5).clamp(0., 47.);
            let grey = (at * 2. * 255. / 219.).round().min(255.) as u32;
            assert!(near(*p, grey * 0x01_0101, 2), "{size:?} {i}: {p:08x} {grey}");
        }
    }
}

#[test]
fn only_the_asked_part_is_read() {
    let part = RECT { left: 16, top: 8, right: 48, bottom: 40 };
    let inside = |x, y| (16..48).contains(&x) && (8..40).contains(&y);
    let (b, f) = film(64, |x, y| if inside(x, y) { (235, 128, 128) } else { (16, 255, 0) });
    for size in [(32, 32), (20, 11), (90, 77), (1, 1)] {
        assert!(paint(&b, &f, &part, size).unwrap().iter().all(|p| near(*p, 0xffffff, 1)), "{size:?}");
    }
    for (x, y) in [(0, 0), (63, 0), (0, 47), (63, 47)] {
        let dot = RECT { left: x, top: y, right: x + 1, bottom: y + 1 };
        assert_eq!(paint(&b, &f, &dot, (5, 5)).map(|p| p.len()), Some(25));
    }
}

#[test]
fn too_few_bytes_give_no_picture() {
    let (b, f) = film(64, |_, _| (0, 0, 0));
    assert_eq!(paint(&b[1..], &f, &ALL, (8, 8)), None);
    assert_eq!(paint(&b, &Format { stride: 0, ..f }, &ALL, (8, 8)), None);
    assert_eq!(paint(&[], &Format::plain((0, 0)), &RECT::default(), (8, 8)), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]

    #[test]
    fn any_part_of_any_picture_is_drawn_whole_at_any_size(
        half in (8..90i32, 8..70i32),
        spare in 0..40usize,
        dot in 0..=255u8,
        crop in prop::array::uniform4(-0.2..1.2f32),
        size in (1..160i32, 1..120i32),
    ) {
        let (w, h) = (2 * half.0, 2 * half.1);
        let f = Format { stride: w as usize + spare, ..Format::plain((w, h)) };
        let all = vec![dot; f.stride * (h + h / 2) as usize];
        let px = paint(&all, &f, &f.part(crop), size).unwrap();
        prop_assert!(px.len() == (size.0 * size.1) as usize && px.iter().all(|p| *p == px[0]), "{:08x}", px[0]);
    }
}
