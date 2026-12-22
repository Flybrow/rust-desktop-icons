pub const WAIT_MS: u64 = 2000;
pub const MAX_WAIT_MS: u64 = 30_000;
pub const RETRY_MS: u64 = 60_000;

pub fn wait_ms(paths: usize) -> u64 {
    (WAIT_MS + paths as u64 / 2).min(MAX_WAIT_MS)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    Send,
    Wait,
    Done,
    Failed,
    Broke,
}

struct Out {
    keys: Vec<String>,
    before: u32,
    at: u64,
    wait: u64,
}

#[derive(Default)]
pub struct Flight {
    sent: Option<Vec<String>>,
    out: Option<Out>,
    late: Option<Out>,
    failed: Option<u64>,
}

impl Flight {
    pub fn next(&mut self, keys: &[String], passes: u32, done: bool, now: u64) -> Next {
        if let Some(o) = self.out.take() {
            if passes == o.before && now < o.at + o.wait {
                self.out = Some(o);
                return Next::Wait;
            }
            if passes == o.before || !done {
                self.fail(now);
                self.late = Some(o).filter(|o| passes == o.before);
                return Next::Broke;
            }
            (self.sent, self.failed) = (Some(o.keys), None);
        } else if let Some(o) = self.late.take_if(|o| passes != o.before)
            && done
        {
            (self.sent, self.failed) = (Some(o.keys), None);
        }
        if self.failed.is_some_and(|t| now < t + RETRY_MS) {
            Next::Failed
        } else if self.sent.as_deref() == Some(keys) {
            Next::Done
        } else {
            Next::Send
        }
    }

    pub fn sending(&mut self, keys: Vec<String>, before: u32, now: u64) {
        let wait = wait_ms(self.load().max(keys.len()));
        (self.out, self.late) = (Some(Out { keys, before, at: now, wait }), None);
    }

    pub fn load(&self) -> usize {
        self.sent.iter().chain(self.out.iter().map(|o| &o.keys)).map(Vec::len).max().unwrap_or(0)
    }

    pub fn fail(&mut self, now: u64) {
        self.failed = Some(now);
        (self.sent, self.out, self.late) = (None, None, None);
    }

    pub fn cleared(&mut self) {
        *self = Self::default();
    }

    pub fn due(&self, now: u64) -> bool {
        self.failed.is_some_and(|t| now >= t + RETRY_MS)
    }

    pub fn before(&self) -> Option<u32> {
        self.out.as_ref().or(self.late.as_ref()).map(|o| o.before)
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<(u32, u64)> {
        self.out.as_ref().map(|o| (o.before, o.wait))
    }
}

#[cfg(test)]
mod tests {
    use super::{Next::*, *};

    fn keys(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn sends_once_then_waits_for_the_answer() {
        let mut f = Flight::default();
        let a = keys(&["a"]);
        assert_eq!(f.next(&a, 0, false, 0), Send);
        f.sending(a.clone(), 0, 0);
        assert_eq!(f.pending(), Some((0, WAIT_MS)));
        assert_eq!(f.next(&a, 0, false, 100), Wait);
        assert_eq!(f.next(&keys(&["b"]), 0, true, 200), Wait, "never sends while a pass runs");
        assert_eq!(f.next(&a, 1, true, 300), Done);
        assert_eq!(f.pending(), None);
        assert_eq!(f.next(&a, 1, true, 400), Done, "an unchanged list is not sent again");
        assert_eq!(f.next(&keys(&["a", "b"]), 1, true, 500), Send);
    }

    #[test]
    fn a_list_shown_again_is_sent_again() {
        let mut f = Flight::default();
        let a = keys(&["a"]);
        f.sending(a.clone(), 0, 0);
        assert_eq!(f.next(&a, 1, true, 5), Done);
        f.cleared();
        assert_eq!(f.next(&a, 1, true, 10), Send, "Explorer shows everything since: the same pins must be hidden again");
    }

    #[test]
    fn big_lists_get_more_time_up_to_a_cap() {
        assert_eq!((wait_ms(0), wait_ms(4000), wait_ms(1_000_000)), (WAIT_MS, WAIT_MS + 2000, MAX_WAIT_MS));
        let mut f = Flight::default();
        let big: Vec<String> = (0..4000).map(|i| i.to_string()).collect();
        f.sending(big.clone(), 0, 0);
        assert_eq!(f.next(&big, 0, false, WAIT_MS + 1999), Wait, "a big first pass is not a failure");
        assert_eq!(f.next(&big, 1, true, WAIT_MS + 2000), Done);
        assert_eq!(f.load(), 4000);
        f.sending(vec![], 1, 0);
        assert_eq!(f.pending(), Some((1, WAIT_MS + 2000)), "showing everything again takes as long");
        assert_eq!(f.next(&[], 1, false, WAIT_MS + 2000), Broke);
    }

    #[test]
    fn an_answer_that_comes_too_late_still_counts() {
        let (mut f, a) = (Flight::default(), keys(&["a", "b"]));
        f.sending(a.clone(), 4, 0);
        assert_eq!(f.next(&a, 4, false, WAIT_MS + 1), Broke);
        assert_eq!((f.next(&a, 4, false, WAIT_MS + 10), f.before()), (Failed, Some(4)), "the stack hides the icons meanwhile");
        assert_eq!(f.next(&a, 5, true, WAIT_MS + 500), Done, "Explorer was only busy: its filter is on, the stack is not needed");
        f.sending(a.clone(), 5, 10_000);
        assert_eq!(f.next(&a, 5, false, 10_001 + WAIT_MS), Broke);
        assert_eq!(f.next(&keys(&["a"]), 6, true, 13_000), Send, "b was dragged out meanwhile: the late filter must stop hiding it");
        f.sending(a.clone(), 6, 20_000);
        assert_eq!(f.next(&a, 6, false, 20_001 + WAIT_MS), Broke);
        assert_eq!(f.next(&a, 7, false, 23_000), Failed, "a late pass that failed is a failure");
        assert_eq!(f.next(&a, 7, true, 23_100), Failed);
    }

    #[test]
    fn a_failed_or_silent_pass_falls_back_then_retries() {
        let mut f = Flight::default();
        let a = keys(&["a"]);
        f.sending(a.clone(), 4, 0);
        assert_eq!(f.next(&a, 5, false, 10), Broke, "the pass stopped before the end");
        assert_eq!(f.next(&a, 5, false, 20), Failed);
        assert_eq!(f.next(&a, 5, false, RETRY_MS - 1), Failed);
        assert!(!f.due(RETRY_MS - 1) && f.due(RETRY_MS + 10), "a retry falls due 60 s after the failure");
        assert_eq!(f.next(&a, 5, false, RETRY_MS + 10), Send);
        f.sending(a.clone(), 5, RETRY_MS + 10);
        assert_eq!(f.next(&a, 5, true, RETRY_MS + 10 + WAIT_MS - 1), Wait, "a stale DONE is not an answer");
        assert_eq!(f.next(&a, 5, true, RETRY_MS + 10 + WAIT_MS), Broke, "no answer in time");
        let t = RETRY_MS * 3;
        f.sending(a.clone(), 5, t);
        assert_eq!(f.next(&a, 6, true, t + 5), Done, "a success clears the failure");
        f.fail(t + 6);
        assert_eq!(f.pending(), None);
        assert_eq!(f.next(&a, 6, true, t + 6 + RETRY_MS), Send, "a failure forgets what was sent");
    }
}
