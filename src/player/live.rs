const ROOM: f64 = 6.;
const MOST: f64 = 40.;
const CALM: f64 = 8.;
const STUCK: f64 = 5.;
const AGAIN: f64 = 120.;
const ROW: f64 = 12.;

#[derive(Debug)]
pub struct Live {
    end: f64,
    low: f64,
    usual: f64,
    room: f64,
    moved: f64,
    still: (f64, f64),
    stalls: (u32, f64),
}

impl Live {
    pub fn new(end: f64, clock: f64) -> Self {
        Self { end, low: 0., usual: f64::INFINITY, room: ROOM, moved: clock, still: (f64::NAN, clock), stalls: (0, clock) }
    }

    pub fn newest(&mut self, end: f64, clock: f64) -> f64 {
        (self.end, self.low, self.usual, self.moved) = (self.end.max(end), 0., f64::INFINITY, clock);
        (self.still.1, self.stalls) = (clock, (0, clock));
        self.end - 0.5
    }

    pub fn tick(&mut self, now: f64, end: f64, clock: f64) -> Option<f64> {
        let calm = clock - self.moved > CALM;
        if end > self.end + 0.05 {
            (self.low, self.end) = (self.end - now, end);
            if calm {
                self.usual = self.usual.min(self.low);
            }
        }
        if now != self.still.0 {
            self.still = (now, clock);
        }
        let late = calm && self.low > self.usual + self.room;
        let stuck = clock - self.still.1 > STUCK && self.end - now > 1.;
        if late {
            self.room = if clock - self.moved < AGAIN { (self.room * 1.5).min(MOST) } else { ROOM };
        }
        (late || stuck).then(|| self.newest(end, clock))
    }

    pub fn stalled(&mut self, end: f64, clock: f64) -> Option<f64> {
        if clock - self.moved < 1. {
            return None;
        }
        self.stalls = (if clock - self.stalls.1 < ROW { self.stalls.0 + 1 } else { 1 }, clock);
        (self.stalls.0 > 2).then(|| self.newest(end, clock))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn played(l: &mut Live, (now, end): (&mut f64, &mut f64), secs: std::ops::Range<usize>) -> Vec<(usize, f64)> {
        secs.filter_map(|s| {
            *now += 1.;
            *end += if s % 2 == 0 { 2. } else { 0. };
            l.tick(*now, *end, s as f64).map(|to| (s, to))
        })
        .collect()
    }

    #[test]
    fn a_stream_starts_at_the_live_edge_and_is_left_alone_while_it_keeps_up() {
        let mut l = Live::new(100., 0.);
        assert_eq!(l.newest(100., 0.), 99.5);
        let (mut now, mut end) = (99.5, 106.);
        assert_eq!(played(&mut l, (&mut now, &mut end), 1..200), []);
    }

    #[test]
    fn a_stream_that_fell_behind_jumps_back_and_less_readily_each_time() {
        let mut l = Live::new(100., 0.);
        let (mut now, mut end) = (99.5, 106.);
        played(&mut l, (&mut now, &mut end), 1..20);
        now -= 4.;
        assert_eq!(played(&mut l, (&mut now, &mut end), 20..30), [], "a short stall is no reason to jump");
        now -= 6.;
        let jumps = played(&mut l, (&mut now, &mut end), 30..40);
        assert!(matches!(jumps[..], [(30..34, _)]), "{jumps:?}");
        now = end - 6.;
        assert_eq!(played(&mut l, (&mut now, &mut end), 40..60), []);
        now -= 8.;
        assert_eq!(played(&mut l, (&mut now, &mut end), 60..80), [], "the line stalls often");
        assert_eq!(l.room, 9.);
    }

    #[test]
    fn a_jump_that_gains_nothing_is_not_tried_again() {
        let mut l = Live::new(100., 0.);
        let (mut now, mut end) = (70., 100.);
        assert_eq!(played(&mut l, (&mut now, &mut end), 1..100), []);
    }

    #[test]
    fn a_stream_that_stands_still_jumps_only_when_there_is_something_to_show() {
        let mut l = Live::new(100., 0.);
        assert!((0..12).all(|s| l.tick(99.5, 100., s as f64).is_none()), "nothing new from the source");
        let mut l = Live::new(100., 0.);
        assert!((0..6).all(|s| l.tick(96., 100., s as f64).is_none()));
        assert_eq!(l.tick(96., 100., 6.), Some(99.5));
        assert_eq!(l.tick(96.5, 100., 7.), None);
    }

    #[test]
    fn a_stream_that_stalls_at_every_piece_starts_again_further_from_the_edge() {
        let mut l = Live::new(100., 0.);
        assert!(l.stalled(100., 0.4).is_none() && l.stalled(120., 20.).is_none() && l.stalled(124., 24.).is_none());
        assert_eq!(l.stalled(126., 26.), Some(125.5));
        assert!(l.stalled(127., 26.5).is_none(), "loading after a jump is no stall");
        assert!((3..9).all(|s| l.stalled(200., s as f64 * 20.).is_none()), "now and then is no habit");
    }
}
