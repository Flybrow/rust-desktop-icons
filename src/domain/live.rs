use super::part::{Area, overlap};

const FAST_MS: u32 = 1_000;
const STEPS: u32 = 3;
const SEEN: f64 = 1.5;
pub const SLOW_MS: u32 = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulse(u32);

impl Pulse {
    pub fn next(&mut self, changed: bool) -> u32 {
        self.0 = if changed { 0 } else { (self.0 + 1).min(STEPS) };
        FAST_MS << self.0
    }
}

pub fn covers(r: Area, screens: &[Area]) -> bool {
    let size = |a: Area| (a.2 - a.0) as i64 * (a.3 - a.1) as i64;
    screens.iter().any(|s| overlap(r, *s).is_some_and(|o| size(o) * 10 >= size(*s) * 9))
}

pub fn differs(a: impl Iterator<Item = u32>, b: impl Iterator<Item = u32>) -> bool {
    let apart = |a: u32, b: u32| (0..3).map(|c| (a >> (8 * c) & 0xFF).abs_diff(b >> (8 * c) & 0xFF) as u64).sum::<u64>();
    let (sum, n) = a.zip(b).fold((0, 0u64), |(sum, n), (a, b)| (sum + apart(a, b), n + 3));
    sum as f64 > n as f64 * SEEN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wallpaper_that_rests_is_looked_at_less_and_less() {
        let mut p = Pulse::default();
        assert_eq!([true, false, false, false, false, true].map(|c| p.next(c)), [1_000, 2_000, 4_000, 8_000, 8_000, 1_000]);
    }

    #[test]
    fn only_a_window_as_big_as_a_screen_is_a_wallpaper() {
        let two = [(-1920, 0, 0, 1080), (0, 0, 1920, 1080)];
        assert!(covers((0, 0, 1920, 1080), &two) && covers((-1920, 0, 1920, 1080), &two) && covers((0, 0, 1920, 1040), &two));
        assert!(!covers((100, 100, 700, 500), &two) && !covers((-960, 0, 960, 1080), &two) && !covers((0, 0, 1920, 1080), &[]));
    }

    #[test]
    fn a_change_nobody_can_see_is_no_change() {
        let seen = |a: [u32; 4], b: [u32; 4]| differs(a.into_iter(), b.into_iter());
        assert!(!seen([0xFF40_4040; 4], [0xFF40_4040; 4]) && !seen([0xFF40_4040; 4], [0xFF41_4141; 4]));
        assert!(!seen([0; 4], [0xFF00_0000; 4]), "only the colors count");
        assert!(seen([0xFF40_4040; 4], [0xFF44_4444; 4]) && seen([0; 4], [0, 0, 0, 0xFF]));
        assert!(!differs([].into_iter(), [].into_iter()));
    }
}
