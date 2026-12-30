use super::reel::Reel;
use crate::{
    app::with,
    domain::{
        media::{Shows as Kind, Source, link::Link},
        start::Place,
    },
    fence::shot::Shot,
};
use std::{
    collections::HashMap,
    sync::{Arc, atomic::AtomicU64},
};

const STUCK_MS: f64 = 30_000.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Loading,
    Empty,
    Gone,
    Shown,
}

#[derive(Default)]
pub struct Show {
    pub(super) turn: Arc<AtomicU64>,
    pub(super) owed: i32,
    pub(super) began: Option<(isize, f64)>,
    pub(super) again: bool,
    pub(super) index: usize,
    pub count: usize,
    pub state: State,
    pub pic: Option<Shot>,
    pub film: Option<Source>,
    pub reel: Option<Reel>,
    pub(super) fit: Option<Place>,
    pub(super) falls: u8,
    pub(super) extra: bool,
    pub(super) asked: bool,
}

impl Show {
    pub(super) fn awaited(&self, by: isize, now: f64) -> bool {
        self.began.is_some_and(|(h, at)| h == by && now - at < STUCK_MS)
    }

    pub(super) fn link(&self) -> Option<&Link> {
        if let Some(Source::Link(l)) = &self.film { Some(l) } else { None }
    }

    pub(super) fn page(&self) -> bool {
        self.link().is_some_and(|l| l.shows() == Kind::Page)
    }

    pub(super) fn unseen(&self) -> bool {
        self.link().is_some() && !self.page() && !self.pic.as_ref().is_some_and(|p| p.drawn())
    }

    pub(super) fn swap(&mut self, pic: Option<Shot>, film: Option<Source>) {
        if self.film != film {
            (self.reel, self.falls, self.extra, self.asked) = (None, 0, false, false);
        }
        (self.pic, self.film) = (pic, film);
    }

    pub(super) fn extra(&mut self) {
        (self.reel, self.falls, self.extra) = (None, 0, true);
    }

    pub(super) fn film(&mut self, of: Source, mut pic: Shot) -> bool {
        let same = self.film.as_ref() == Some(&of);
        let was = self.pic.as_ref().filter(|_| same);
        if was.is_some_and(|p| !pic.drawn() || p.stamp == pic.stamp) {
            return false;
        }
        if let Some(size) = self.reel.as_ref().filter(|_| same).and_then(|r| r.size) {
            pic.size = size;
        }
        self.swap(Some(pic), Some(of));
        true
    }
}

pub type Shows = HashMap<u64, Show>;

pub fn prune() {
    with(|a| {
        let live: std::collections::HashSet<u64> = a.cfg.fences.iter().flat_map(|f| &f.tabs).map(|t| t.id).collect();
        a.shows.retain(|id, _| live.contains(id));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_asked_by_a_window_that_closed_is_asked_again() {
        let s = Show { began: Some((1, 1_000.)), ..Show::default() };
        assert!(s.awaited(1, 2_000.), "the same window waits for its answer");
        assert!(!s.awaited(2, 2_000.), "the answer goes to a window that is gone: the new one asks for itself");
        assert!(!s.awaited(1, 1_000. + STUCK_MS), "a load that never ends is given up");
        assert!(!Show::default().awaited(1, 0.));
    }
}
