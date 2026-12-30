use super::{mill::Size, picture::Format};
use std::arch::x86_64::*;
use windows::Win32::{Foundation::RECT, Graphics::Dxgi::Common::*};

const GROUP: usize = 4;
const STEP: usize = 16;

type Four<T> = [T; GROUP];

struct Taps {
    from: Vec<usize>,
    share: Vec<Four<i16>>,
}

impl Taps {
    fn all(from: f32, to: f32, size: usize) -> Vec<Taps> {
        let step = (to - from) / size as f32;
        let groups = (step.max(1.).ceil() as usize + 1).div_ceil(GROUP);
        let (reach, end) = (step.max(1.) / 2., to.ceil() as usize);
        let one = |group: usize| {
            let mut t = Taps { from: vec![], share: vec![] };
            for i in (0..size.next_multiple_of(8)).map(|i| i.min(size - 1)) {
                let middle = from + (i as f32 + 0.5) * step;
                let (a, b) = ((middle - reach).max(from), (middle + reach).min(to));
                let first = (a as usize).min(end.saturating_sub(groups * GROUP)) + group * GROUP;
                let upto = |k: usize| (((k as f32).clamp(a, b) - a) / (b - a) * 256. + 0.5) as i16;
                t.share.push(std::array::from_fn(|k| upto(first + k + 1) - upto(first + k)));
                t.from.push(first);
            }
            t
        };
        (0..groups).map(one).collect()
    }
}

fn across(taps: &[Taps], line: &[i16], out: &mut [i16]) {
    out.fill(0);
    let two = |a: usize, b: usize| unsafe {
        let (a, b) = (line[a..a + GROUP].as_ptr(), line[b..b + GROUP].as_ptr());
        _mm_unpacklo_epi64(_mm_loadl_epi64(a as _), _mm_loadl_epi64(b as _))
    };
    for t in taps {
        let all = t.from.as_chunks::<GROUP>().0.iter().zip(t.share.as_chunks::<GROUP>().0);
        for (o, ([a, b, c, d], share)) in out.as_chunks_mut::<GROUP>().0.iter_mut().zip(all) {
            unsafe {
                let (share, o) = (share.as_ptr() as *const __m128i, o.as_mut_ptr() as *mut __m128i);
                let low = _mm_castsi128_ps(_mm_madd_epi16(two(*a, *b), _mm_loadu_si128(share)));
                let high = _mm_castsi128_ps(_mm_madd_epi16(two(*c, *d), _mm_loadu_si128(share.add(1))));
                let (even, odd) = (_mm_shuffle_ps(low, high, 0b10_00_10_00), _mm_shuffle_ps(low, high, 0b11_01_11_01));
                let sum = _mm_srai_epi32(_mm_add_epi32(_mm_castps_si128(even), _mm_castps_si128(odd)), 8);
                _mm_storel_epi64(o, _mm_add_epi16(_mm_loadl_epi64(o), _mm_packs_epi32(sum, sum)));
            }
        }
    }
}

fn down(taps: &[Taps], i: usize, plane: &[u8], stride: usize, split: Option<usize>, line: &mut [i16]) {
    line.fill(i16::MIN);
    for (row, share) in taps.iter().flat_map(|t| plane.chunks_exact(stride).skip(t.from[i]).zip(t.share[i])).filter(|(_, s)| *s != 0) {
        for (k, part) in row.chunks(STEP).enumerate() {
            let mut last = [0; STEP];
            let part = match part.first_chunk::<STEP>() {
                Some(p) => p,
                None => {
                    last[..part.len()].copy_from_slice(part);
                    &last
                }
            };
            let mut add = |at: usize, v| unsafe {
                let o = line[at..at + 8].as_mut_ptr() as *mut __m128i;
                _mm_storeu_si128(o, _mm_add_epi16(_mm_loadu_si128(o), _mm_mullo_epi16(v, _mm_set1_epi16(share))));
            };
            unsafe {
                let (r, none) = (_mm_loadu_si128(part.as_ptr() as _), _mm_setzero_si128());
                if let Some(half) = split {
                    add(8 * k, _mm_and_si128(r, _mm_set1_epi16(255)));
                    add(half + 8 * k, _mm_srli_epi16(r, 8));
                } else {
                    add(16 * k, _mm_unpacklo_epi8(r, none));
                    add(16 * k + 8, _mm_unpackhi_epi8(r, none));
                }
            }
        }
    }
}

struct Mix {
    base: i16,
    gain: i16,
    red: i16,
    green: (i16, i16),
    blue: i16,
}

impl Mix {
    fn of(colour: DXGI_COLOR_SPACE_TYPE) -> Mix {
        let full = matches!(colour, DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601 | DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709);
        let old = matches!(colour, DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601 | DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601);
        let (kr, kb) = if old { (0.299, 0.114) } else { (0.2126, 0.0722) };
        let (black, light, tint) = if full { (0., 1., 1.) } else { (16., 255. / 219., 255. / 224.) };
        let (whole, kg) = (|v: f64| (v * 8192.).round() as i16, 1. - kr - kb);
        Mix {
            base: ((128. - black) * light * 32.) as i16 + 16,
            gain: whole(light),
            red: whole(2. * (1. - kr) * tint),
            green: (whole(-2. * (1. - kb) * kb / kg * tint), whole(-2. * (1. - kr) * kr / kg * tint)),
            blue: whole(2. * (1. - kb) * tint),
        }
    }

    fn row(&self, light: &[i16], us: &[i16], vs: &[i16], out: &mut [u32]) {
        let tints = us.as_chunks::<4>().0.iter().zip(vs.as_chunks::<4>().0);
        for ((out, y), (u, v)) in out.as_chunks_mut::<8>().0.iter_mut().zip(light.as_chunks::<8>().0).zip(tints) {
            unsafe {
                let by = |v, k| _mm_mulhi_epi16(v, _mm_set1_epi16(k));
                let twice = |t: &[i16; 4]| _mm_unpacklo_epi16(_mm_loadl_epi64(t.as_ptr() as _), _mm_loadl_epi64(t.as_ptr() as _));
                let (y, u, v) = (_mm_loadu_si128(y.as_ptr() as _), twice(u), twice(v));
                let y = _mm_add_epi16(_mm_set1_epi16(self.base), by(y, self.gain));
                let green = _mm_add_epi16(by(u, self.green.0), by(v, self.green.1));
                let byte = |tint| _mm_packus_epi16(_mm_srai_epi16(_mm_add_epi16(y, tint), 5), _mm_setzero_si128());
                let bg = _mm_unpacklo_epi8(byte(by(u, self.blue)), byte(green));
                let ra = _mm_unpacklo_epi8(byte(by(v, self.red)), _mm_set1_epi8(-1));
                _mm_storeu_si128(out.as_mut_ptr() as _, _mm_unpacklo_epi16(bg, ra));
                _mm_storeu_si128(out.as_mut_ptr().add(4) as _, _mm_unpackhi_epi16(bg, ra));
            }
        }
    }
}

pub fn paint(all: &[u8], f: &Format, part: &RECT, (w, h): Size) -> Option<Vec<u32>> {
    let (stride, lines, w, h) = (f.stride, f.wide.1 as usize, w as usize, h as usize);
    if stride < 16 || lines < 16 {
        return None;
    }
    let (luma, chroma) = all.get(..stride * (lines + lines / 2))?.split_at(stride * lines);
    let [l, t, r, b] = [part.left, part.top, part.right, part.bottom].map(|v| v as f32);
    let (wide, tall) = (Taps::all(l, r, w), Taps::all(t, b, h));
    let (tint_wide, tint_tall) = (Taps::all(l / 2., r / 2., w.div_ceil(2)), Taps::all(t / 2., b / 2., h));
    let (room, half) = (stride.next_multiple_of(STEP) + GROUP, stride.next_multiple_of(STEP) / 2 + GROUP);
    let (mut line, mut tints) = (vec![0; room], vec![0; 2 * half]);
    let [mut light, mut us, mut vs] = [0; 3].map(|_| vec![0; w.next_multiple_of(8)]);
    let (mix, mut row, mut out) = (Mix::of(f.colour), vec![0; w.next_multiple_of(8)], Vec::with_capacity(w * h));
    for y in 0..h {
        down(&tall, y, luma, stride, None, &mut line);
        across(&wide, &line, &mut light);
        down(&tint_tall, y, chroma, stride, Some(half), &mut tints);
        across(&tint_wide, &tints[..half], &mut us);
        across(&tint_wide, &tints[half..], &mut vs);
        mix.row(&light, &us, &vs, &mut row);
        out.extend_from_slice(&row[..w]);
    }
    Some(out)
}

#[cfg(test)]
#[path = "yuv_tests.rs"]
mod tests;
