use crate::domain::part::Area;

pub fn rotate_cw(src: &[u32], w: i32, h: i32) -> Vec<u32> {
    let (w, h) = (w as usize, h as usize);
    let mut out = vec![0; w * h];
    for y in 0..h {
        for x in 0..w {
            out[x * h + (h - 1 - y)] = src[y * w + x];
        }
    }
    out
}

pub fn fit((w, h): (i32, i32), size: i32) -> (i32, i32) {
    let m = w.max(h).max(1);
    ((w * size / m).max(1), (h * size / m).max(1))
}

type Put = fn(&mut [u32], i32, &[u32], i32, (i32, i32));

fn fitted(put: Put, dst: &mut [u32], dw: i32, src: &[u32], (sw, sh): (i32, i32), (x, y): (i32, i32), size: i32) {
    if sw <= 0 || sh <= 0 || size <= 0 || src.len() < (sw * sh) as usize {
        return;
    }
    let (fw, fh) = fit((sw, sh), size);
    let at = (x + (size - fw) / 2, y + (size - fh) / 2);
    if (fw, fh) == (sw, sh) {
        return put(dst, dw, &src[..(sw * sh) as usize], sw, at);
    }
    let scaled: Vec<u32> = (0..fh).flat_map(|j| (0..fw).map(move |i| src[((j * sh / fh) * sw + i * sw / fw) as usize])).collect();
    put(dst, dw, &scaled, fw, at);
}

pub fn blit_fit(dst: &mut [u32], dw: i32, src: &[u32], size_of: (i32, i32), at: (i32, i32), size: i32) {
    fitted(blit, dst, dw, src, size_of, at, size)
}

pub fn blend_fit(dst: &mut [u32], dw: i32, src: &[u32], size_of: (i32, i32), at: (i32, i32), size: i32) {
    fitted(blend, dst, dw, src, size_of, at, size)
}

pub fn blit(dst: &mut [u32], dw: i32, src: &[u32], sw: i32, (dx, dy): (i32, i32)) {
    let (dh, sh) = (dst.len() as i32 / dw.max(1), src.len() as i32 / sw.max(1));
    for y in dy.max(0)..(dy + sh).min(dh) {
        let (x0, x1) = (dx.max(0), (dx + sw).min(dw));
        if x0 >= x1 {
            return;
        }
        let s = ((y - dy) * sw + x0 - dx) as usize;
        let d = (y * dw + x0) as usize;
        dst[d..d + (x1 - x0) as usize].copy_from_slice(&src[s..s + (x1 - x0) as usize]);
    }
}

pub fn reveal(dst: &mut [u32], src: &[u32], w: i32, area: Area, part: Area) {
    for y in area.1..area.3 {
        let shown =
            if (part.1..part.3).contains(&y) { (part.0.clamp(area.0, area.2), part.2.clamp(area.0, area.2)) } else { (area.0, area.0) };
        let [x0, a, b, x1] = [area.0, shown.0, shown.1, area.2].map(|x| (y * w + x) as usize);
        dst[x0..a].fill(0);
        dst[a..b].copy_from_slice(&src[a..b]);
        dst[b..x1].fill(0);
    }
}

pub fn blend(dst: &mut [u32], dw: i32, src: &[u32], sw: i32, (dx, dy): (i32, i32)) {
    let (dh, sh) = (dst.len() as i32 / dw.max(1), src.len() as i32 / sw.max(1));
    let (x0, x1) = (dx.max(0), (dx + sw).min(dw));
    for y in (dy.max(0)..(dy + sh).min(dh)).filter(|_| x0 < x1) {
        let (d, s) = (y * dw, (y - dy) * sw - dx);
        super::row::lay(&mut dst[(d + x0) as usize..(d + x1) as usize], &src[(s + x0) as usize..(s + x1) as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_revealed_row_by_row_and_hidden_again() {
        let src: Vec<u32> = (1..=48).collect();
        let shown = |part: Area| (0..48).map(|i| if inside(part, i) { src[i as usize] } else { 0 }).collect::<Vec<u32>>();
        fn inside(p: Area, i: i32) -> bool {
            (p.0..p.2).contains(&(i % 8)) && (p.1..p.3).contains(&(i / 8))
        }
        let mut dst = vec![0; 48];
        let mut was = (0, 0, 8, 1);
        reveal(&mut dst, &src, 8, (0, 0, 8, 6), was);
        for part in [(0, 0, 8, 3), (0, 0, 8, 6), (0, 0, 8, 2), (0, 0, 5, 2), (0, 0, 3, 2)] {
            reveal(&mut dst, &src, 8, crate::domain::part::strip(was, part).unwrap(), part);
            assert_eq!(dst, shown(part), "{part:?}");
            was = part;
        }
        reveal(&mut dst, &src, 8, (0, 0, 8, 6), (4, 2, 7, 5));
        assert_eq!(dst, shown((4, 2, 7, 5)), "anywhere in the picture");
        reveal(&mut dst, &src, 8, (0, 0, 0, 0), (0, 0, 8, 6));
        assert_eq!(dst, shown((4, 2, 7, 5)), "an empty area changes nothing");
    }

    #[test]
    fn thumbnails_fit_their_box() {
        assert_eq!((fit((200, 100), 48), fit((50, 100), 48), fit((48, 48), 48)), ((48, 24), (24, 48), (48, 48)));
        let mut dst = vec![0u32; 8 * 8];
        blit_fit(&mut dst, 8, &[1, 2, 3, 4], (2, 2), (2, 2), 4);
        assert_eq!(&dst[2 * 8 + 2..2 * 8 + 6], &[1, 1, 2, 2]);
        assert_eq!(&dst[5 * 8 + 2..5 * 8 + 6], &[3, 3, 4, 4]);
        let mut dst = vec![0u32; 8 * 8];
        blit_fit(&mut dst, 8, &[7, 8], (2, 1), (0, 0), 4);
        assert_eq!((dst[8], dst[2 * 8 + 3], dst[0]), (7, 8, 0));
    }

    #[test]
    fn quarter_turn_reads_top_to_bottom() {
        let src = [1, 2, 3, 4, 5, 6];
        assert_eq!(rotate_cw(&src, 3, 2), vec![4, 1, 5, 2, 6, 3]);
        assert_eq!(rotate_cw(&rotate_cw(&rotate_cw(&rotate_cw(&src, 3, 2), 2, 3), 3, 2), 2, 3), src.to_vec());
    }

    #[test]
    fn blit_overwrites_and_clips() {
        let mut dst = vec![9; 12];
        blit(&mut dst, 4, &[1, 2, 3, 4], 2, (3, 2));
        assert_eq!(dst, vec![9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 1]);
        let mut dst = vec![0; 4];
        blit(&mut dst, 2, &[7, 7, 7, 7], 2, (-1, -1));
        assert_eq!(dst, vec![7, 0, 0, 0]);
    }

    #[test]
    fn blend_keeps_what_shows_through_and_clips() {
        let mut dst = vec![0xFF_10_20_30; 4];
        blend(&mut dst, 2, &[0, 0xFF_FF_FF_FF, 0x80_40_40_40, 0], 2, (0, 0));
        assert_eq!(dst, vec![0xFF_10_20_30, 0xFF_FF_FF_FF, 0xFF_47_4F_57, 0xFF_10_20_30]);
        let mut dst = vec![0u32; 4];
        blend(&mut dst, 2, &[0xFF_00_00_01; 4], 2, (1, 1));
        assert_eq!(dst, vec![0, 0, 0, 0xFF_00_00_01]);
    }

    #[test]
    fn thumbnails_are_centered_in_their_box() {
        let mut dst = vec![0u32; 8 * 8];
        blit_fit(&mut dst, 8, &[7, 8], (1, 2), (2, 2), 4);
        let at = |x: usize, y: usize, d: &[u32]| d[y * 8 + x];
        assert_eq!((at(3, 2, &dst), at(4, 3, &dst), at(3, 4, &dst), at(4, 5, &dst), at(2, 2, &dst), at(5, 2, &dst)), (7, 7, 8, 8, 0, 0));
        let mut dst = vec![0u32; 8 * 8];
        blit_fit(&mut dst, 8, &[7, 8], (2, 1), (2, 2), 4);
        assert_eq!((at(2, 3, &dst), at(5, 4, &dst), at(2, 2, &dst), at(2, 5, &dst)), (7, 8, 0, 0));
    }

    #[test]
    fn empty_or_short_thumbnails_draw_nothing() {
        let mut dst = vec![5u32; 16];
        blit_fit(&mut dst, 4, &[], (0, 0), (0, 0), 4);
        blit_fit(&mut dst, 4, &[], (3, 0), (0, 0), 4);
        blit_fit(&mut dst, 4, &[1, 2], (2, 2), (0, 0), 4);
        blit_fit(&mut dst, 4, &[1], (1, 1), (0, 0), 0);
        assert_eq!(dst, vec![5u32; 16]);
    }

    #[test]
    fn a_fitted_icon_blends_over_what_is_below() {
        let mut dst = vec![0xFF_10_20_30u32; 16];
        blend_fit(&mut dst, 4, &[0, 0xFF_FF_FF_FF, 0xFF_FF_FF_FF, 0], (2, 2), (1, 1), 2);
        assert_eq!((dst[5], dst[6], dst[9], dst[10], dst[0]), (0xFF_10_20_30, 0xFF_FF_FF_FF, 0xFF_FF_FF_FF, 0xFF_10_20_30, 0xFF_10_20_30));
        let mut big = vec![0u32; 64];
        blend_fit(&mut big, 8, &[0xFF_00_00_01; 4], (2, 2), (0, 0), 4);
        assert_eq!((big[0], big[3 * 8 + 3], big[4]), (0xFF_00_00_01, 0xFF_00_00_01, 0));
    }

    #[test]
    fn small_thumbnails_sit_in_the_middle() {
        let at = |x: usize, y: usize, d: &[u32]| d[y * 10 + x];
        let mut dst = vec![0u32; 100];
        blit_fit(&mut dst, 10, &[7, 8, 9], (1, 3), (0, 0), 6);
        assert_eq!((at(2, 0, &dst), at(3, 5, &dst), at(1, 0, &dst), at(4, 0, &dst)), (7, 9, 0, 0));
        let mut dst = vec![0u32; 100];
        blit_fit(&mut dst, 10, &[7, 8, 9], (3, 1), (0, 0), 6);
        assert_eq!((at(0, 2, &dst), at(5, 3, &dst), at(0, 1, &dst), at(0, 4, &dst)), (7, 9, 0, 0));
    }
}
