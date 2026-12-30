use crate::domain::part::Area;

pub struct Coarse {
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) shift: u32,
    pub(super) px: Vec<u32>,
}

pub(super) fn channels(src: &[u32], (w, h): (i32, i32), shift: u32, step: usize) -> ([Vec<u8>; 3], i32, i32) {
    let scale = 1 << shift;
    let (dw, dh) = ((w + scale - 1) >> shift, (h + scale - 1) >> shift);
    let mut out = [vec![0u8; (dw * dh) as usize], vec![0u8; (dw * dh) as usize], vec![0u8; (dw * dh) as usize]];
    for dy in 0..dh {
        for dx in 0..dw {
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            for y in (dy * scale..((dy + 1) * scale).min(h)).step_by(step) {
                for x in (dx * scale..((dx + 1) * scale).min(w)).step_by(step) {
                    let p = src[(y * w + x) as usize];
                    (0..3).for_each(|c| sum[c] += p >> (8 * c) & 0xFF);
                    n += 1;
                }
            }
            (0..3).for_each(|c| out[c][(dy * dw + dx) as usize] = (sum[c] / n.max(1)) as u8);
        }
    }
    (out, dw, dh)
}

fn axis(v: i32, n: i32, shift: u32) -> (usize, usize, u32) {
    let f = (((v * 256 + 128) >> shift) - 128).max(0);
    let i = (f >> 8).min(n - 1);
    (i as usize, (i + 1).min(n - 1) as usize, if i == n - 1 { 0 } else { (f & 0xFF) as u32 })
}

impl Coarse {
    pub fn of(src: &[u32], size: (i32, i32), shift: u32, step: usize) -> Self {
        let (ch, w, h) = channels(src, size, shift, step);
        let px = (0..(w * h) as usize).map(|i| (0..3).fold(0xFF00_0000, |p, c| p | (ch[c][i] as u32) << (8 * c))).collect();
        Self { w, h, shift, px }
    }

    pub fn fill(&self, line: &mut [u32], (x, y): (i32, i32)) {
        let (y0, y1, k) = axis(y, self.h, self.shift);
        let row = |y: usize| &self.px[y * self.w as usize..(y + 1) * self.w as usize];
        let (up, down) = (row(y0), row(y1));
        let mixed = |i: usize| [0, 8, 16].map(|c| (up[i] >> c & 0xFF) * (256 - k) + (down[i] >> c & 0xFF) * k);
        let mut ends = (usize::MAX, [0; 3], [0; 3]);
        for (p, x) in line.iter_mut().zip(x..) {
            let (x0, x1, k) = axis(x, self.w, self.shift);
            if ends.0 != x0 {
                ends = (x0, mixed(x0), mixed(x1));
            }
            *p = (0..3).fold(0xFF00_0000, |out, i| out | ((ends.1[i] * (256 - k) + ends.2[i] * k + 32768) >> 16) << (8 * i));
        }
    }

    pub fn cells(&self, (x0, y0, x1, y1): Area) -> impl Iterator<Item = u32> + '_ {
        let cut = |a: i32, b: i32, n: i32| (a >> self.shift).clamp(0, n)..(b >> self.shift).saturating_add(1).clamp(0, n);
        let (xs, w) = (cut(x0, x1, self.w), self.w);
        cut(y0, y1, self.h).flat_map(move |y| xs.clone().map(move |x| self.px[(y * w + x) as usize]))
    }

    #[cfg(test)]
    pub(super) fn at(&self, x: i32, y: i32) -> u32 {
        let mut one = [0];
        self.fill(&mut one, (x, y));
        one[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_mixes_the_four_pixels_around_each_point() {
        for shift in [2, 3] {
            let src: Vec<u32> = (0..171 * 159).map(|i| (i as u32 * 911).wrapping_mul(0x01_0703)).collect();
            let m = Coarse::of(&src, (171, 159), shift, 1);
            let around = |x: i32, y: i32| {
                let ((x0, x1, kx), (y0, y1, ky)) = (axis(x, m.w, shift), axis(y, m.h, shift));
                let p = |x: usize, y: usize| m.px[y * m.w as usize + x];
                let all = [(p(x0, y0), 256 - kx, 256 - ky), (p(x1, y0), kx, 256 - ky), (p(x0, y1), 256 - kx, ky), (p(x1, y1), kx, ky)];
                let mix = |i: u32| (all.iter().map(|(p, a, b)| (p >> (8 * i) & 0xFF) * a * b).sum::<u32>() + 32768) >> 16;
                (0..3).fold(0xFF00_0000, |out, i| out | mix(i) << (8 * i))
            };
            for y in -3..170 {
                let mut line = [0; 190];
                m.fill(&mut line, (-5, y));
                assert!(line.iter().zip(-5..).all(|(p, x)| *p == around(x, y)), "row {y}");
            }
        }
    }

    #[test]
    fn a_small_picture_keeps_its_colors_and_its_places() {
        let src: Vec<u32> = (0..64 * 32).map(|i| if i % 64 < 32 { 0x20_4060 } else { 0xC0_A080 }).collect();
        for step in [1, 2] {
            let m = Coarse::of(&src, (64, 32), 3, step);
            assert_eq!((m.w, m.h, m.at(4, 16), m.at(60, 16)), (8, 4, 0xFF20_4060, 0xFFC0_A080));
            assert_eq!((m.cells((0, 0, 64, 32)).count(), m.cells((8, 8, 15, 15)).count()), (32, 1));
            assert!(m.cells((-50, -50, -9, -9)).count() == 0 && m.cells((33, 0, 900, 900)).all(|p| p == 0xFFC0_A080));
        }
    }
}
