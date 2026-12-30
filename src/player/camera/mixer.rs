use std::{arch::x86_64::*, f32::consts::PI};

const SLACK: f32 = 0.03;
const TIGHT: f32 = 0.02;
const NEAR: f32 = 0.01;
const SPARE: f32 = 0.03;
const WIDEST: f32 = 0.1;
const MOST: f32 = 0.3;
const WINDOW: f32 = 0.4;
const ROUNDS: usize = 60;
const STILL: f32 = 0.005;
const LEAN: f32 = 0.005;
const FADE: f32 = 0.005;
const RAMP: f32 = 0.015;
const REACH: f32 = 12.;
const PHASES: usize = 240;

#[derive(Default)]
pub struct Mixer {
    out: u32,
    channels: usize,
    rate: u32,
    half: usize,
    kernel: Vec<f32>,
    queue: Vec<[f32; 2]>,
    at: f64,
    gain: f32,
    swell: f32,
    slack: f32,
    least: f32,
    low: f32,
    rounds: usize,
    lean: f32,
    heard: usize,
    calm: usize,
}

impl Mixer {
    pub fn new(out: u32, channels: usize) -> Mixer {
        Mixer { out, channels, half: 1, slack: SLACK, least: MOST, low: MOST, ..Default::default() }
    }

    pub fn left(&self) -> f32 {
        let frames = self.queue.len() as f64 - self.half as f64 - self.at;
        (frames / self.rate.max(1) as f64).max(0.) as f32
    }

    pub fn calm(&self) -> f32 {
        self.calm as f32 / self.out as f32
    }

    pub fn push(&mut self, pcm: &[f32], rate: u32, channels: usize) {
        if rate == 0 || channels == 0 || pcm.len() < channels {
            return;
        }
        if rate != self.rate {
            self.tune(rate);
        }
        let left = self.left();
        if left == 0. {
            self.slack = if self.heard == 0 { self.slack } else { (self.slack + 0.02).min(WIDEST) };
            self.queue.resize(self.queue.len() + self.frames(self.slack), [0.; 2]);
            (self.least, self.low, self.rounds, self.heard) = (MOST, MOST, 0, 0);
        } else {
            self.least = self.least.min(left);
        }
        let (soft, from) = (self.frames(FADE), self.heard);
        self.queue.extend(pcm.chunks_exact(channels).enumerate().map(|(i, f)| {
            let by = ((from + i) as f32 / soft as f32).min(1.);
            [f[0], f[f.len().min(2) - 1]].map(|v| if v.is_nan() { 0. } else { v.clamp(-1., 1.) * by })
        }));
        self.heard += pcm.len() / channels;
        if self.left() > MOST + self.slack {
            self.cut(self.left() - self.slack);
        } else if self.heard > self.frames(WINDOW) {
            self.steer();
            (self.least, self.heard) = (MOST, soft);
        }
    }

    fn steer(&mut self) {
        let mut over = self.least - self.slack;
        if over > SPARE {
            self.cut(over);
            over = 0.;
        }
        self.lean = if over.abs() < STILL { 0. } else { (over / 4.).clamp(-LEAN, LEAN) };
        (self.low, self.rounds) = (self.low.min(self.least), self.rounds + 1);
        if self.rounds == ROUNDS {
            let spare = self.low - NEAR;
            self.slack = (self.slack - if spare > 0. { spare / 2. } else { spare }).clamp(TIGHT, WIDEST);
            (self.low, self.rounds) = (MOST, 0);
        }
    }

    pub fn pull(&mut self, out: &mut [f32], volume: f32) {
        let (step, fade, ramp) =
            (self.rate as f64 / self.out as f64 * (1. + self.lean as f64), FADE * self.out as f32, 1. / (RAMP * self.out as f32));
        for frame in out.chunks_mut(self.channels.max(1)) {
            self.gain += (volume - self.gain).clamp(-ramp, ramp);
            self.swell = (self.swell + 1. / fade).min(self.left() / FADE).min(1.);
            let by = self.gain * self.swell;
            let [a, b] = if self.swell > 0. { self.sample().map(|v| v * by) } else { [0.; 2] };
            if self.left() > 0. {
                self.at += step;
            }
            frame.fill(0.);
            match frame {
                [one] => *one = (a + b) / 2.,
                [left, right, ..] => (*left, *right) = (a, b),
                [] => {}
            }
            self.calm = if by == 0. { self.calm + 1 } else { 0 };
        }
        let played = (self.at as usize + 1).saturating_sub(self.half).min(self.queue.len());
        self.queue.drain(..played);
        self.at -= played as f64;
    }

    fn frames(&self, secs: f32) -> usize {
        (secs * self.rate as f32) as usize
    }

    fn tune(&mut self, rate: u32) {
        let cut = (self.out as f32 / rate.max(1) as f32).min(1.);
        self.half = ((REACH / cut).ceil() as usize).next_multiple_of(2);
        let tap = |phase: usize, i: usize| {
            let x = i as f32 + 1. - self.half as f32 - phase as f32 / PHASES as f32;
            let (sinc, edge) = (PI * x * cut * 0.92, (PI * x / self.half as f32).cos());
            (if sinc.abs() < 1e-4 { 1. } else { sinc.sin() / sinc }) * (1. + edge) / 2.
        };
        let row = |phase: usize| {
            let taps: Vec<f32> = (0..2 * self.half).map(|i| tap(phase, i)).collect();
            let sum: f32 = taps.iter().sum();
            taps.into_iter().map(move |t| t / sum)
        };
        self.kernel = (0..=PHASES).flat_map(row).collect();
        (self.rate, self.queue, self.at) = (rate, vec![[0.; 2]; 2 * self.half - 1], self.half as f64 - 1.);
        (self.swell, self.heard) = (0., 0);
    }

    fn sample(&self) -> [f32; 2] {
        let whole = self.at as usize;
        let phase = ((self.at - whole as f64) * PHASES as f64 + 0.5) as usize;
        let (near, taps) = (&self.queue[whole + 1 - self.half..], &self.kernel[phase * 2 * self.half..][..2 * self.half]);
        unsafe {
            let mut sum = _mm_setzero_ps();
            for (f, t) in near.as_chunks::<4>().0.iter().zip(taps.as_chunks::<4>().0) {
                let (f, t) = (f.as_ptr() as *const f32, _mm_loadu_ps(t.as_ptr()));
                sum = _mm_add_ps(sum, _mm_mul_ps(_mm_loadu_ps(f), _mm_unpacklo_ps(t, t)));
                sum = _mm_add_ps(sum, _mm_mul_ps(_mm_loadu_ps(f.add(4)), _mm_unpackhi_ps(t, t)));
            }
            let mut out = [0.; 4];
            _mm_storeu_ps(out.as_mut_ptr(), _mm_add_ps(sum, _mm_movehl_ps(sum, sum)));
            [out[0], out[1]]
        }
    }

    fn cut(&mut self, secs: f32) {
        let (from, blend, n) = (self.at as usize + self.half + 1, self.frames(FADE), self.frames(secs));
        if n == 0 || from + blend + n > self.queue.len() {
            return;
        }
        for i in 0..blend {
            let (share, later) = ((i + 1) as f32 / blend as f32, self.queue[from + n + i]);
            let now = &mut self.queue[from + i];
            *now = [0, 1].map(|c| now[c] * (1. - share) + later[c] * share);
        }
        self.queue.drain(from + blend..from + blend + n);
    }
}

#[cfg(test)]
#[path = "mixer_tests.rs"]
mod tests;
