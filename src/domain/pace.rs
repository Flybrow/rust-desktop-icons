pub const RELOAD_MS: u32 = 150;
const STEPS: u32 = 6;
const LATEST_MS: f64 = 1000.;
const QUIET_MS: f64 = 30_000.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace {
    idle: u32,
    since: Option<f64>,
    last: f64,
}

impl Pace {
    pub fn next(&mut self, touched_only: bool, now: f64) -> Option<u32> {
        if !touched_only || now - self.last > QUIET_MS {
            self.idle = 0;
        }
        self.last = now;
        let waiting = self.since.is_some();
        let since = *self.since.get_or_insert(now);
        if self.idle > 0 {
            return (!waiting).then_some(RELOAD_MS << self.idle);
        }
        Some(((since + LATEST_MS - now) as i64).clamp(10, RELOAD_MS as i64) as u32)
    }

    pub fn fired(&mut self) {
        self.since = None;
    }

    pub fn done(&mut self, changed: bool) {
        self.idle = if changed { 0 } else { (self.idle + 1).min(STEPS) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_rewritten_all_day_reloads_its_fence_less_and_less() {
        let (mut p, mut now, mut loads) = (Pace::default(), 0., 0);
        let mut due = None;
        while now < 60_000. {
            if let Some(ms) = p.next(true, now) {
                due = Some(now + ms as f64);
            }
            now += 400.;
            if due.is_some_and(|d| d <= now) {
                (due, loads) = (None, loads + 1);
                p.fired();
                p.done(false);
            }
        }
        assert!((8..16).contains(&loads), "{loads} reloads in a minute, there were 150");
    }

    #[test]
    fn a_new_file_never_waits_for_the_log_beside_it() {
        let mut p = Pace::default();
        (0..9).for_each(|_| p.done(false));
        assert_eq!(p.next(true, 1000.), Some(RELOAD_MS << STEPS));
        assert_eq!(p.next(true, 1100.), None, "the timer already runs");
        assert_eq!(p.next(false, 1200.), Some(RELOAD_MS), "a file that comes, goes or is renamed shows at once");
        p.fired();
        p.done(false);
        assert_eq!(p.next(true, 2000.), Some(RELOAD_MS << 1));
        p.fired();
        p.done(true);
        assert_eq!(p.next(true, 5000.), Some(RELOAD_MS), "a reload that changed something resets the pace");
        p.fired();
        (0..9).for_each(|_| p.done(false));
        assert_eq!(p.next(true, 5000. + QUIET_MS + 1.), Some(RELOAD_MS), "and so does a quiet moment");
    }

    #[test]
    fn a_long_burst_still_shows_within_a_second() {
        let mut p = Pace::default();
        let waits: Vec<u32> = (0..11).map(|i| p.next(false, i as f64 * 100.).unwrap()).collect();
        assert_eq!((waits[0], waits[8], waits[9], waits[10]), (150, 150, 100, 10));
        p.fired();
        assert_eq!(p.next(false, 1100.), Some(150));
    }
}
