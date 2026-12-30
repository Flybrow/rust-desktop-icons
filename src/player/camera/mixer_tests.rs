use super::*;
use std::mem::replace;

const LOUD: f64 = 0.5;

struct Deck {
    mixer: Mixer,
    rate: u32,
    sent: usize,
    out: Vec<f32>,
}

fn wave(i: usize, rate: u32) -> (f64, f64) {
    (i as f64 * 440. * std::f64::consts::TAU / rate as f64).sin_cos()
}

fn deck(rate: u32, out: u32) -> Deck {
    Deck { mixer: Mixer::new(out, 1), rate, sent: 0, out: vec![] }
}

impl Deck {
    fn send(&mut self, secs: f32) {
        let n = (secs * self.rate as f32).round() as usize;
        let pcm: Vec<f32> = (self.sent..self.sent + n).map(|i| (wave(i, self.rate).0 * LOUD) as f32).collect();
        self.sent += n;
        self.mixer.push(&pcm, self.rate, 1);
    }

    fn play(&mut self, secs: f32) {
        let from = self.out.len();
        self.out.resize(from + (secs * self.mixer.out as f32).round() as usize, 9.);
        self.mixer.pull(&mut self.out[from..], 1.);
    }

    fn run(&mut self, rounds: usize, each: usize) {
        for n in 0..rounds {
            if n % each == 0 {
                self.send(0.01 * each as f32);
            }
            self.play(0.01);
        }
    }

    fn last(&self, secs: f32) -> &[f32] {
        &self.out[self.out.len() - (secs * self.mixer.out as f32) as usize..]
    }

    fn jump(&self) -> f32 {
        let slope = 440. * std::f32::consts::TAU * LOUD as f32 / self.mixer.out as f32;
        (self.out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f32::max) - slope) * self.mixer.out as f32 / 48_000.
    }
}

fn tone(out: &[f32], rate: u32) -> (f64, f64) {
    let sums = out.iter().enumerate().map(|(i, v)| (wave(i, rate), *v as f64)).fold((0., 0.), |t, ((s, c), v)| (t.0 + s * v, t.1 + c * v));
    let (a, b) = (sums.0 * 2. / out.len() as f64, sums.1 * 2. / out.len() as f64);
    let rest: f64 = out.iter().enumerate().map(|(i, v)| (wave(i, rate), *v as f64)).map(|((s, c), v)| (v - a * s - b * c).powi(2)).sum();
    (a.hypot(b), 10. * (a.hypot(b).powi(2) / 2. * out.len() as f64 / rest).log10())
}

#[test]
fn a_tone_stays_the_same_at_every_rate() {
    for (rate, out) in
        [(8000, 48_000), (16_000, 48_000), (44_100, 48_000), (48_000, 48_000), (8000, 44_100), (48_000, 44_100), (44_100, 16_000)]
    {
        let mut d = deck(rate, out);
        d.run(100, 2);
        let (loud, clean) = tone(d.last(0.5), out);
        assert!((loud - LOUD).abs() < 0.005 && clean > 50., "{rate} -> {out}: {loud}, {clean} dB");
        assert!((0.02..0.06).contains(&d.mixer.left()), "{}", d.mixer.left());
    }
}

#[test]
fn a_change_of_volume_is_quick_and_makes_no_jump() {
    let mut m = Mixer::new(48_000, 2);
    let mut heard = |volume: f32, n: usize| {
        let mut all = vec![];
        for _ in 0..n {
            m.push(&[1.; 80], 8000, 1);
            all.extend([0.; 960]);
            let from = all.len() - 960;
            m.pull(&mut all[from..], volume);
        }
        all.as_chunks().0.iter().map(|[a, b]: &[f32; 2]| (a == b).then_some(*a).unwrap()).collect::<Vec<f32>>()
    };
    heard(1., 20);
    for (from, to) in [(1f32, 0.25f32), (0.25, 0.8), (0.8, 0.), (0., 1.)] {
        let all = heard(to, 10);
        let done = all.iter().position(|v| (v - to).abs() < 0.002).unwrap();
        assert!(done <= 730 && all[done + 2..].iter().all(|v| (v - to).abs() < 0.002), "{from} -> {to} after {done}");
        assert!(all.windows(2).all(|w| (w[1] - w[0]).abs() < 0.002) && (all[0] - from).abs() < 0.003, "{from} -> {to}");
    }
}

#[test]
fn a_burst_is_brought_back_without_a_click() {
    let mut d = deck(8000, 48_000);
    d.run(50, 2);
    d.send(1.);
    assert!(d.mixer.left() < WIDEST, "a second too much is cut at once: {}", d.mixer.left());
    d.run(50, 2);
    d.send(0.2);
    assert!(d.mixer.left() > 0.2);
    d.run(100, 2);
    assert!(d.mixer.left() < SLACK + SPARE + 0.02, "{}", d.mixer.left());
    assert!(d.jump() < 0.005, "{}", d.jump());
    assert!(tone(d.last(0.1), 48_000).1 > 50.);
}

#[test]
fn packets_that_come_in_groups_are_neither_cut_nor_starved() {
    for each in [1, 2, 4, 6, 10] {
        let mut d = deck(16_000, 48_000);
        d.run(300, each);
        let (loud, clean) = tone(d.last(2.), 48_000);
        assert!((loud - LOUD).abs() < 0.005 && clean > 50., "{each}: {loud}, {clean} dB");
    }
}

#[test]
fn a_gap_is_faded_and_gives_more_room() {
    let mut d = deck(8000, 48_000);
    for gaps in 1..9 {
        d.run(50, 2);
        d.play(0.3);
        assert!(d.last(0.1).iter().all(|v| *v == 0.) && (0.099..0.3).contains(&d.mixer.calm()));
        assert!(d.jump() < 0.005, "{gaps}: {}", d.jump());
    }
    d.send(0.02);
    assert!((d.mixer.left() - WIDEST - 0.02).abs() < 0.002, "never more than so much: {}", d.mixer.left());
}

#[test]
fn a_clock_that_drifts_is_followed_without_a_cut() {
    for pace in [0.997, 0.9995, 1.0005, 1.003] {
        let (mut d, mut least, mut most) = (deck(8000, 8000), 1f32, 0f32);
        d.run(10, 2);
        for _ in 0..1500 {
            (least, most) = (least.min(d.mixer.left()), most.max(d.mixer.left()));
            d.send(0.02 * pace);
            d.play(0.02);
        }
        assert!(least > 0.002 && most < 0.05 && d.jump() < 0.0008, "{pace}: {least}, {most}, {}", d.jump());
        assert!(d.last(29.).windows(9).all(|w| w.iter().any(|v| *v != 0.)));
    }
}

#[test]
fn a_network_that_holds_packets_back_now_and_then_is_learnt() {
    let mut d = deck(8000, 8000);
    let mut gaps = |late: usize, secs: usize| {
        let (mut held, mut dry, mut level) = (0, 0, 0.);
        for n in 0..secs * 100 {
            held += (n % 2 == 0) as usize;
            if n % 200 >= late {
                (0..replace(&mut held, 0)).for_each(|_| d.send(0.02));
            }
            let before = d.mixer.left();
            d.play(0.01);
            dry += (before > 0. && d.mixer.left() == 0.) as usize;
            level = d.mixer.left();
        }
        (dry, level)
    };
    let (first, _) = gaps(7, 20);
    let (then, high) = gaps(7, 100);
    let (last, low) = gaps(0, 100);
    assert!((1..=3).contains(&first) && then == 0 && last == 0, "{first} {then} {last}");
    assert!(high < 0.1 && low < 0.05, "{high} {low}");
}

#[test]
fn a_clock_that_is_far_off_is_cut_or_faded() {
    for pace in [0.98, 1.02] {
        let (mut d, mut most) = (deck(8000, 8000), 0f32);
        for _ in 0..1000 {
            d.send(0.02 * pace);
            d.play(0.02);
            most = most.max(d.mixer.left());
        }
        assert!(most < 0.13 && d.jump() < 0.005, "{pace}: {most}, {}", d.jump());
    }
}

#[test]
fn every_channel_of_the_device_is_filled() {
    for channels in 1..9 {
        let mut m = Mixer::new(8000, channels);
        m.push(&[0.25, 0.75].repeat(1600), 8000, 2);
        let mut out = vec![9.; 800 * channels];
        m.pull(&mut out, 1.);
        let last: Vec<f32> = out[799 * channels..].iter().map(|v| (v * 100.).round() / 100.).collect();
        let wanted: Vec<f32> = if channels == 1 { vec![0.5] } else { [&[0.25, 0.75][..], &vec![0.; channels - 2]].concat() };
        assert_eq!(last, wanted);
    }
}

#[test]
fn nonsense_does_no_harm() {
    let mut m = Mixer::new(48_000, 2);
    let mut out = [9.; 961];
    m.pull(&mut out, 1.);
    assert!(out.iter().all(|v| *v == 0.) && m.calm() > 0.);
    for (pcm, rate, channels) in
        [(&[1.; 9][..], 0, 1), (&[1.; 9], 8000, 0), (&[], 8000, 1), (&[1.; 5], 8000, 9), (&[f32::NAN, f32::INFINITY, 5.], 4000, 1)]
    {
        m.push(pcm, rate, channels);
        m.pull(&mut out, 1.);
        assert!(out.iter().all(|v| v.abs() <= 1.2), "{rate} {channels}");
    }
    for _ in 0..50 {
        m.push(&[1.; 60_000], 96_000, 1);
        assert!(m.queue.len() < 120_000);
    }
    m.pull(&mut [], 1.);
    Mixer::new(48_000, 0).pull(&mut out, 1.);
}
