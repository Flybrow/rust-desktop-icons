const STUCK_MS: u64 = 30_000;
const LOST_MS: u64 = 10 * STUCK_MS;

pub type Key = (u64, bool);

#[derive(Clone, Copy)]
pub enum Why<'a> {
    Changed,
    Again,
    Shown,
    Queued(&'a [Key]),
}

impl Why<'_> {
    fn patience(self) -> u64 {
        if matches!(self, Why::Changed | Why::Shown) { STUCK_MS } else { LOST_MS }
    }

    pub fn wants(self, key: &Key) -> bool {
        if let Why::Queued(keys) = self { keys.contains(key) } else { true }
    }
}

#[derive(Default)]
pub struct Lanes {
    gens: Vec<(Key, u64)>,
    loading: [Option<u64>; 2],
    queued: [Vec<Key>; 2],
}

impl Lanes {
    fn bump(&mut self, key: Key) -> u64 {
        let i = self.gens.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
            self.gens.push((key, 0));
            self.gens.len() - 1
        });
        self.gens[i].1 += 1;
        self.gens[i].1
    }

    pub fn admit(&mut self, lane: usize, keys: &[Key], why: Why, now: u64) -> Option<Vec<u64>> {
        if self.loading[lane].is_none_or(|t| now.saturating_sub(t) >= why.patience()) {
            self.loading[lane] = Some(now);
            return Some(keys.iter().map(|key| self.bump(*key)).collect());
        }
        for key in keys {
            if matches!(why, Why::Changed) {
                self.bump(*key);
            }
            if !self.queued[lane].contains(key) {
                self.queued[lane].push(*key);
            }
        }
        None
    }

    pub fn finished(&mut self, lane: usize, began: u64) -> Vec<Key> {
        if self.loading[lane] != Some(began) {
            return vec![];
        }
        self.loading[lane] = None;
        std::mem::take(&mut self.queued[lane])
    }

    pub fn current(&self, key: Key, generation: u64) -> bool {
        self.gens.contains(&(key, generation))
    }

    pub fn keep(&mut self, tab: impl Fn(u64) -> bool) {
        self.gens.retain(|((id, _), _)| tab(*id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Key = (1, false);
    const B: Key = (2, false);
    const UNDER: Key = (1, true);

    #[test]
    fn a_folder_that_keeps_changing_while_it_is_read_still_shows() {
        let mut l = Lanes::default();
        let g = l.admit(0, &[A], Why::Changed, 0).unwrap()[0];
        assert_eq!(l.admit(0, &[A], Why::Again, 900), None);
        assert!(l.current(A, g), "what is being read is still worth showing");
        assert_eq!((l.finished(0, 0), l.finished(0, 0)), (vec![A], vec![]), "read once more, once");
    }

    #[test]
    fn a_read_of_what_the_tab_no_longer_shows_is_dropped() {
        let mut l = Lanes::default();
        let g = l.admit(0, &[A, B], Why::Changed, 0).unwrap();
        assert_eq!(l.admit(0, &[A], Why::Changed, 10), None);
        assert!(!l.current(A, g[0]) && l.current(B, g[1]));
    }

    #[test]
    fn a_tab_shown_before_it_is_read_keeps_the_read_under_way() {
        let mut l = Lanes::default();
        let g = l.admit(0, &[A, B], Why::Changed, 0).unwrap();
        assert_eq!(l.admit(0, &[B], Why::Shown, 4000), None);
        assert!(l.current(A, g[0]) && l.current(B, g[1]));
        assert!(l.admit(0, &[B], Why::Again, STUCK_MS).is_none(), "a quiet pass waits longer");
        assert!(l.admit(0, &[B], Why::Shown, STUCK_MS).is_some(), "a drive that never answers does not hold a tab forever");
        assert_eq!(l.finished(0, 0), vec![], "the end of the forgotten read frees nothing");
    }

    #[test]
    fn a_slow_share_never_holds_back_nor_restarts_the_other_lane() {
        let mut l = Lanes::default();
        assert!(l.admit(1, &[UNDER], Why::Changed, 0).is_some() && l.admit(0, &[A], Why::Changed, 1).is_some());
        assert!(l.admit(0, &[A], Why::Again, 2).is_none() && l.admit(1, &[UNDER], Why::Again, 2).is_none());
        let again = l.finished(0, 1);
        assert!(Why::Queued(&again).wants(&A) && !Why::Queued(&again).wants(&UNDER));
    }

    #[test]
    fn a_deleted_tab_is_forgotten() {
        let mut l = Lanes::default();
        let g = l.admit(0, &[A, B], Why::Changed, 0).unwrap();
        l.keep(|id| id == 2);
        assert!(!l.current(A, g[0]) && l.current(B, g[1]));
    }
}
