use super::{fade, over};
use std::arch::x86_64::*;

type Four = __m128i;

fn load(p: &[u32; 4]) -> Four {
    unsafe { _mm_loadu_si128(p.as_ptr().cast()) }
}

fn save(p: &mut [u32; 4], v: Four) {
    unsafe { _mm_storeu_si128(p.as_mut_ptr().cast(), v) }
}

fn all(c: u32) -> Four {
    unsafe { _mm_set1_epi32(c as i32) }
}

fn times(k: u32) -> [Four; 2] {
    [unsafe { _mm_set1_epi16(k as i16) }; 2]
}

fn same(a: Four, b: Four) -> bool {
    unsafe { _mm_movemask_epi8(_mm_cmpeq_epi32(a, b)) == 0xFFFF }
}

fn alphas(v: Four) -> Four {
    unsafe { _mm_srli_epi32::<24>(v) }
}

fn plus(a: Four, b: Four) -> Four {
    unsafe { _mm_add_epi32(a, b) }
}

fn wide(v: Four) -> [Four; 2] {
    unsafe {
        let zero = _mm_setzero_si128();
        [_mm_unpacklo_epi8(v, zero), _mm_unpackhi_epi8(v, zero)]
    }
}

fn spread(m: &[u8; 4]) -> [Four; 2] {
    unsafe {
        let m = _mm_cvtsi32_si128(i32::from_ne_bytes(*m));
        let m = _mm_unpacklo_epi8(m, m);
        wide(_mm_unpacklo_epi16(m, m))
    }
}

fn faded(p: Four, [k0, k1]: [Four; 2]) -> Four {
    let ([a, b], [by, _]) = (wide(p), times(0x8081));
    unsafe {
        let a = _mm_srli_epi16::<7>(_mm_mulhi_epu16(_mm_mullo_epi16(a, k0), by));
        let b = _mm_srli_epi16::<7>(_mm_mulhi_epu16(_mm_mullo_epi16(b, k1), by));
        _mm_packus_epi16(a, b)
    }
}

fn laid(p: Four, s: Four) -> Four {
    let ([a, b], [full, _]) = (wide(s), times(255));
    let clear = unsafe {
        [
            _mm_sub_epi16(full, _mm_shufflehi_epi16::<0xFF>(_mm_shufflelo_epi16::<0xFF>(a))),
            _mm_sub_epi16(full, _mm_shufflehi_epi16::<0xFF>(_mm_shufflelo_epi16::<0xFF>(b))),
        ]
    };
    plus(s, faded(p, clear))
}

pub fn cover(px: &mut [u32], c: u32) {
    if c == 0 || c >> 24 == 255 {
        return if c != 0 {
            px.fill(c)
        };
    }
    let (s, k) = (all(c), times(255 - (c >> 24)));
    let (fours, rest) = px.as_chunks_mut();
    fours.iter_mut().for_each(|p| save(p, plus(s, faded(load(p), k))));
    rest.iter_mut().for_each(|p| *p = over(*p, c));
}

pub fn dim(px: &mut [u32], k: u32) {
    if k < 255 {
        let (by, (fours, rest)) = (times(k), px.as_chunks_mut());
        fours.iter_mut().for_each(|p| save(p, faded(load(p), by)));
        rest.iter_mut().for_each(|p| *p = fade(*p, k));
    }
}

pub fn stain(px: &mut [u32], mask: &[u8], c: u32) {
    let s = all(c);
    let ((fours, rest), (masks, last)) = (px.as_chunks_mut(), mask.as_chunks::<4>());
    for (p, m) in fours.iter_mut().zip(masks).filter(|(_, m)| **m != [0; 4]) {
        save(p, laid(load(p), faded(s, spread(m))));
    }
    rest.iter_mut().zip(last).for_each(|(p, m)| *p = over(*p, fade(c, *m as u32)));
}

pub fn lay(px: &mut [u32], src: &[u32]) {
    let ((fours, rest), (from, last)) = (px.as_chunks_mut(), src.as_chunks());
    let (none, full) = (all(0), all(255));
    for (p, s) in fours.iter_mut().zip(from) {
        let s = load(s);
        if same(alphas(s), full) {
            save(p, s);
        } else if !same(s, none) {
            save(p, laid(load(p), s));
        }
    }
    rest.iter_mut().zip(last).for_each(|(p, s)| *p = over(*p, *s));
}

#[cfg(test)]
mod tests {
    use super::super::premul;
    use super::*;

    fn some(n: usize, seed: u32) -> Vec<u32> {
        let mut x = seed | 1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        (0..n).map(|i| [premul(next(), next() as u8), 0, premul(next(), 255)][i / 5 % 3]).collect()
    }

    #[test]
    fn every_product_is_divided_by_255_and_rounded_down() {
        for k in 0..=255u32 {
            let mut px: Vec<u32> = (0..256u32).map(|c| c << 24 | (255 - c) << 16 | c << 8 | (255 - c)).collect();
            let want: Vec<u32> = px.iter().map(|p| (0..4).fold(0, |o, i| o | ((p >> (8 * i) & 0xFF) * k / 255) << (8 * i))).collect();
            assert!(px.iter().map(|p| fade(*p, k)).eq(want.iter().copied()), "one pixel, {k}");
            dim(&mut px, k);
            assert!(px == want, "four pixels, {k}");
        }
    }

    #[test]
    fn a_row_is_drawn_as_its_pixels_one_by_one() {
        for n in 0..23 {
            let (under, src) = (some(n, 77), some(n, 1234));
            let mask: Vec<u8> = some(n, 9).iter().map(|p| *p as u8).collect();
            let row = |f: &dyn Fn(&mut [u32])| {
                let mut px = under.clone();
                f(&mut px);
                px
            };
            let one = |f: &dyn Fn(usize) -> u32| (0..n).map(|i| over(under[i], f(i))).collect::<Vec<_>>();
            assert_eq!(row(&|px| lay(px, &src)), one(&|i| src[i]), "{n}");
            for c in [0, 0xFF_12_34_56, 0x80_40_80_10, 0x01_01_00_00, 0xFE_FE_01_80] {
                assert_eq!(row(&|px| cover(px, c)), one(&|_| c), "{n} {c:x}");
                assert_eq!(row(&|px| stain(px, &mask, c)), one(&|i| fade(c, mask[i] as u32)), "{n} {c:x}");
            }
        }
    }
}
