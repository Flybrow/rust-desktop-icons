type Size = (i32, i32);

fn blend4(p: [u32; 4], fx: u32, fy: u32) -> u32 {
    let k = [(256 - fx) * (256 - fy), fx * (256 - fy), (256 - fx) * fy, fx * fy];
    (0..4).fold(0, |out, c| {
        let sum: u32 = (0..4).map(|i| (p[i] >> (8 * c) & 0xFF) * k[i]).sum();
        out | ((sum + 0x8000) >> 16) << (8 * c)
    })
}

pub fn resample(src: &[u32], (sw, sh): Size, [l, t, r, b]: [f32; 4], (w, h): Size) -> Vec<u32> {
    if sw <= 0 || sh <= 0 || w <= 0 || h <= 0 || src.len() < (sw * sh) as usize {
        return vec![0; (w.max(0) * h.max(0)) as usize];
    }
    let axis = |n: i32, size: i32, lo: f32, hi: f32| {
        let step = (hi - lo) * size as f32 / n as f32;
        (0..n).map(move |i| {
            let at = ((lo * size as f32 + (i as f32 + 0.5) * step - 0.5) * 256.).round().clamp(0., (size - 1) as f32 * 256.) as i32;
            (at >> 8, ((at >> 8) + 1).min(size - 1), (at & 255) as u32)
        })
    };
    let xs: Vec<_> = axis(w, sw, l, r).collect();
    let mut out = Vec::with_capacity((w * h) as usize);
    for (y0, y1, fy) in axis(h, sh, t, b) {
        let (up, down) = (&src[(y0 * sw) as usize..], &src[(y1 * sw) as usize..]);
        out.extend(xs.iter().map(|&(x0, x1, fx)| {
            let p = [up[x0 as usize], up[x1 as usize], down[x0 as usize], down[x1 as usize]];
            if fx | fy == 0 { p[0] } else { blend4(p, fx, fy) }
        }));
    }
    out
}

pub fn mix(out: &mut [u32], from: &[u32], to: &[u32], k: u32) {
    let (a, b) = (256 - k.min(256), k.min(256));
    for ((o, f), t) in out.iter_mut().zip(from).zip(to) {
        let rb = (f & 0xFF_00FF) * a + (t & 0xFF_00FF) * b + 0x80_0080;
        let ag = (f >> 8 & 0xFF_00FF) * a + (t >> 8 & 0xFF_00FF) * b + 0x80_0080;
        *o = rb >> 8 & 0xFF_00FF | ag & 0xFF00_FF00;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [f32; 4] = [0., 0., 1., 1.];

    #[test]
    fn the_same_size_gives_the_same_picture() {
        let src: Vec<u32> = (0..12).map(|i| 0xFF00_0000 | (i * 0x01_0305)).collect();
        assert_eq!(resample(&src, (4, 3), ALL, (4, 3)), src);
        assert_eq!(resample(&src, (4, 3), [0.5, 0., 1., 1.], (2, 3)), [src[2], src[3], src[6], src[7], src[10], src[11]]);
    }

    #[test]
    fn a_bigger_picture_goes_smoothly_from_one_color_to_the_next() {
        let out = resample(&[0xFF00_0000, 0xFF00_00FF], (2, 1), ALL, (8, 2));
        assert_eq!(out[..8], out[8..]);
        let blue: Vec<u32> = out[..8].iter().map(|p| p & 0xFF).collect();
        assert!(blue.windows(2).all(|w| w[0] <= w[1]) && blue[0] == 0 && blue[7] == 0xFF && blue[4] > 0x7F, "{blue:?}");
        assert!(out.iter().all(|p| p >> 24 == 0xFF));
        let past = resample(&[1, 2], (2, 1), [-1., 0., 2., 1.], (6, 1));
        assert_eq!((past[0], past[5]), (1, 2), "what is past the edge repeats the edge");
    }

    #[test]
    fn nothing_is_drawn_from_an_empty_picture() {
        assert_eq!(resample(&[], (0, 0), ALL, (2, 1)), [0, 0]);
        assert_eq!(resample(&[1], (2, 2), ALL, (1, 1)), [0]);
        assert!(resample(&[1], (1, 1), ALL, (0, 5)).is_empty());
    }

    #[test]
    fn a_fade_goes_from_one_picture_to_the_other_without_dimming_what_stays() {
        let (a, b) = ([0xFF10_2030, 0x8040_4040, 0xFFFF_FFFF, 0], [0xFF10_2030, 0, 0xFF00_0000, 0xFFFF_FFFF]);
        let at = |k: u32| {
            let mut out = [7; 4];
            mix(&mut out, &a, &b, k);
            out
        };
        assert_eq!((at(0), at(256), at(999)), (a, b, b));
        for k in 0..=256 {
            assert_eq!(at(k)[0], a[0], "the same pixel never flickers");
        }
        assert_eq!(at(128), [0xFF10_2030, 0x4020_2020, 0xFF80_8080, 0x8080_8080]);
    }
}
