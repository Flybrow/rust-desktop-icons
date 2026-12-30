const LULL: f64 = 0.6;
const NEAR: f64 = 0.25;
const TRIES: u8 = 3;

pub struct Beat {
    pub due: f64,
    ms: f64,
    odd: u8,
}

impl Beat {
    pub fn new(now: f64, ms: f64, beam: Option<f64>) -> Self {
        Beat { due: now + ms * beam.map_or(1., |x| (LULL - x).rem_euclid(1.)), ms, odd: 0 }
    }

    pub fn turn(&mut self, now: f64, beam: Option<f64>) -> f64 {
        let off = beam.filter(|_| self.odd < TRIES).map(|x| (LULL - x + 0.5).rem_euclid(1.) - 0.5);
        self.odd = if off.is_some_and(|o| o.abs() < NEAR) { 0 } else { (self.odd + 1).min(TRIES) };
        let at = off.map_or(self.due.max(now - self.ms / 2.), |o| now + o * self.ms);
        self.due = (at + self.ms).max(now + self.ms / 2.);
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: f64 = 13.34;

    fn beam(t: f64) -> Option<f64> {
        Some((t / REAL + 0.3).fract())
    }

    fn run(from: f64, ms: f64, tell: impl Fn(usize, f64) -> Option<f64>, late: impl Fn(usize) -> f64) -> Vec<f64> {
        let mut b = Beat::new(from, ms, tell(0, from));
        let turn = |i: usize| {
            let now = b.due + late(i);
            b.turn(now, tell(i, now))
        };
        (0..60).map(turn).collect()
    }

    #[test]
    fn every_picture_comes_at_the_same_place_of_the_screen() {
        for from in [0., 3., 9.5, 12.] {
            let at = run(from, 1000. / 75., |_, t| beam(t), |i| [0., 0.3, 0.1, 0.5][i % 4]);
            assert!(at[0] >= from && at[0] <= from + REAL, "the first one within a refresh");
            assert!(at.iter().all(|t| (beam(*t).unwrap() - LULL).abs() < 0.001), "far from the moment Windows takes them");
            assert!(at.windows(2).all(|w| (w[1] - w[0] - REAL).abs() < 0.01), "one step per refresh, whatever the wake-ups");
        }
    }

    #[test]
    fn a_screen_that_does_not_tell_keeps_the_pace_of_its_rate() {
        for tell in [None, Some(0.), Some(0.9)] {
            let at = run(5., 10., |_, _| tell, |_| 0.2);
            assert!(at.windows(2).skip(TRIES as usize).all(|w| (w[1] - w[0] - 10.).abs() < 0.001), "{tell:?}");
        }
        assert_eq!(run(5., 10., |_, _| None, |_| 0.)[..3], [15., 25., 35.]);
    }

    #[test]
    fn a_late_wake_up_takes_no_picture_twice_and_falls_back_in_step() {
        let steps = |at: Vec<f64>, ms: f64| at.windows(2).map(|w| (w[1] - w[0]) / ms).collect::<Vec<_>>();
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        let at = run(0., 1000. / 75., |_, t| beam(t), |i| if i == 20 { 31. } else { 0.1 });
        assert!(at.iter().all(|t| (beam(*t).unwrap() - LULL).abs() < 0.001));
        assert!(
            steps(at, REAL).iter().enumerate().all(|(i, s)| near(*s, if i == 19 { 3. } else { 1. })),
            "it shows where things are by now"
        );
        let slow = run(0., 10., |_, _| None, |i| if i == 20 { 34. } else { 0. });
        assert!(steps(slow, 10.).iter().enumerate().all(|(i, s)| near(*s, if i == 19 { 3.9 } else { 1. })));
    }
}
