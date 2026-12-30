use super::{fade, premul};

pub fn opaque_if_flat(px: &mut [u32], w: i32, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
    let idx = |x: i32, y: i32| (y * w + x) as usize;
    let cells = || (y0.max(0)..y1).flat_map(move |y| (x0.max(0)..x1.min(w)).map(move |x| idx(x, y)));
    if cells().filter(|&i| i < px.len()).all(|i| px[i] >> 24 == 0) {
        let len = px.len();
        for i in cells().filter(|&i| i < len) {
            if px[i] != 0 {
                px[i] |= 0xFF00_0000;
            }
        }
    }
}

pub fn gray(px: &mut [u32]) {
    for p in px {
        *p = ((*p & 0xFF) + (*p >> 8 & 0xFF) + (*p >> 16 & 0xFF)) / 3 * 0x0101_0101;
    }
}

pub fn straight(px: &mut [u32]) {
    for p in px.iter_mut() {
        let a = *p >> 24;
        if a != 0 && a != 255 {
            let k = |v: u32| (v * 255 / a).min(255);
            *p = a << 24 | k(*p >> 16 & 0xFF) << 16 | k(*p >> 8 & 0xFF) << 8 | k(*p & 0xFF);
        }
    }
}

pub fn premultiplied(px: &mut [u32]) {
    let opaque = px.iter().all(|p| *p >> 24 == 0);
    for p in px.iter_mut() {
        let a = if opaque { 255 } else { *p >> 24 };
        let k = |v: u32| v * a / 255;
        *p = a << 24 | k(*p >> 16 & 0xFF) << 16 | k(*p >> 8 & 0xFF) << 8 | k(*p & 0xFF);
    }
}

pub fn full_range(px: &mut [u32]) {
    let parts = |p: u32| [p >> 16 & 0xFF, p >> 8 & 0xFF, p & 0xFF];
    let beyond = px.iter().flat_map(|p| parts(*p)).filter(|v| !(6..=249).contains(v)).count();
    if beyond * 100 > px.len() * 3 {
        return;
    }
    let k = |v: u32| ((v.max(16) - 16) * 255 / 219).min(255);
    for p in px {
        let [r, g, b] = parts(*p).map(k);
        *p = *p & 0xFF00_0000 | r << 16 | g << 8 | b;
    }
}

pub fn tint(px: &mut [u32], color: u32) {
    let t = premul(color, 255) & 0xFF_FFFF;
    for p in px.iter_mut().filter(|p| **p >> 24 != 0) {
        let a = *p >> 24;
        let lum = ((*p >> 16 & 0xFF) * 77 + (*p >> 8 & 0xFF) * 150 + (*p & 0xFF) * 29) >> 8;
        *p = a << 24 | fade(t, (lum + a) / 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_a_film_gets_its_black_and_white_back() {
        let mut px = [0xFF10_1010, 0xFFEB_EBEB, 0xFF7D_7D7D, 0xFF0C_10F0].repeat(50);
        full_range(&mut px);
        assert_eq!(px[..4], [0xFF00_0000, 0xFFFF_FFFF, 0xFF7E_7E7E, 0xFF00_00FF]);
        let mut done = [0xFF00_0000, 0xFFFF_FFFF, 0xFF80_8080].repeat(50);
        full_range(&mut done);
        assert_eq!(done[..3], [0xFF00_0000, 0xFFFF_FFFF, 0xFF80_8080], "a full picture stays as it is");
    }

    #[test]
    fn cleartype_to_gray() {
        let mut px = [0x00_FF_00_00, 0x00_30_60_90, 0];
        gray(&mut px);
        assert_eq!(px, [0x5555_5555, 0x6060_6060, 0]);
    }

    #[test]
    fn unpremultiply() {
        let mut px = [premul(0x00_80_FF, 128), 0xFF_12_34_56, 0];
        straight(&mut px);
        assert_eq!(px, [0x80_FF_7F_00, 0xFF_12_34_56, 0]);
    }

    #[test]
    fn tinting() {
        let mut px = [0xFF_FF_FF_FF, 0x80_00_00_00, 0];
        tint(&mut px, 0x00_00_FF);
        assert_eq!(px, [0xFF_FF_00_00, 0x80_40_00_00, 0]);
    }

    #[test]
    fn only_fully_clear_areas_become_opaque() {
        let mut px = [0xFF00_0001, 0, 0, 0x0012_3456];
        opaque_if_flat(&mut px, 2, (1, 1, 2, 2));
        assert_eq!(px, [0xFF00_0001, 0, 0, 0xFF12_3456]);
        let mut px = [0x0000_0001, 0xFF00_0002];
        opaque_if_flat(&mut px, 2, (0, 0, 2, 1));
        assert_eq!(px, [0x0000_0001, 0xFF00_0002]);
        let mut px = [0x123, 0x456];
        opaque_if_flat(&mut px, 2, (0, 0, 2, 3));
        assert_eq!(px, [0xFF00_0123, 0xFF00_0456]);
        let mut px = [0x80_10_20_30];
        straight(&mut px);
        assert_eq!(px, [0x80_1F_3F_5F]);
    }

    #[test]
    fn icons_get_premultiplied_and_alpha_less_ones_turn_opaque() {
        let mut px = [0x80_FF_40_00, 0x00_FF_FF_FF];
        premultiplied(&mut px);
        assert_eq!(px, [0x80_80_20_00, 0]);
        let mut px = [0x00_FF_40_00];
        premultiplied(&mut px);
        assert_eq!(px, [0xFF_FF_40_00]);
    }
}
