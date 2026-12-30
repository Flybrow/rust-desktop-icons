use super::Config;
use std::path::PathBuf;

pub const CAP: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Moved(PathBuf, PathBuf),
    Created(PathBuf, u64),
    Copied(PathBuf, u64, Option<std::time::SystemTime>),
    Lasting,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub before: Config,
    pub ops: Vec<Op>,
}

fn note(c: &Config, tab: u64) -> Option<&String> {
    c.fences.iter().flat_map(|f| &f.tabs).find(|t| t.id == tab)?.note.as_ref()
}

fn rewritten(step: &Step, before: &Config, tab: u64) -> bool {
    note(&step.before, tab).is_some_and(|n| Some(n) != note(before, tab))
}

#[derive(Debug, Default)]
pub struct History {
    steps: Vec<Step>,
    open: Option<(Step, usize)>,
    paused: Vec<Option<(Step, usize, bool)>>,
}

fn keep_play(before: &mut Config, now: &Config) {
    let tabs = |c: &'_ Config| {
        c.fences.iter().flat_map(|f| &f.tabs).filter_map(|t| Some((t.id, t.media.as_ref()?.play.clone()))).collect::<Vec<_>>()
    };
    let plays: std::collections::HashMap<_, _> = tabs(now).into_iter().collect();
    for t in before.fences.iter_mut().flat_map(|f| &mut f.tabs) {
        if let (Some(m), Some(play)) = (&mut t.media, plays.get(&t.id)) {
            m.play = play.clone();
        }
    }
}

pub fn keep_tabs(mut before: Config, now: &Config) -> Config {
    before.land_all();
    before.refloat(now.afloat());
    keep_play(&mut before, now);
    for f in &mut before.fences {
        let shown = now.fences.iter().find(|n| n.id == f.id).map(|n| n.active().id);
        if let Some(i) = shown.and_then(|id| f.tabs.iter().position(|t| t.id == id)) {
            f.tab = i;
        }
    }
    before
}

fn changed(before: &Config, now: &Config) -> bool {
    if before == now {
        return false;
    }
    let mut same_tabs = before.clone();
    for (f, n) in same_tabs.fences.iter_mut().zip(&now.fences).filter(|(f, n)| f.id == n.id) {
        f.tab = n.tab;
    }
    keep_play(&mut same_tabs, now);
    let mut now = now.clone();
    for c in [&mut same_tabs, &mut now] {
        c.land_all();
        c.fences.iter_mut().for_each(|f| f.apart = None);
    }
    let unnumbered = |c: &mut Config| c.fences.iter_mut().flat_map(|f| &mut f.tabs).flat_map(|t| &mut t.pins).for_each(|p| p.id = 0);
    unnumbered(&mut same_tabs);
    unnumbered(&mut now);
    same_tabs != now
}

impl History {
    pub fn begin(&mut self, now: impl FnOnce() -> Option<Config>) -> bool {
        match &mut self.open {
            Some((_, depth)) => *depth += 1,
            None => match now() {
                Some(before) => {
                    self.cut(&before);
                    self.open = Some((Step { before, ops: vec![] }, 1));
                }
                None => return false,
            },
        }
        true
    }

    pub fn suspend(&mut self) -> Option<(Step, usize)> {
        self.open.take()
    }

    pub fn resume(&mut self, held: Option<(Step, usize)>, recorded: bool, now: Option<Config>) {
        self.open = held.map(|(mut step, depth)| {
            if let Some(now) = now.filter(|_| recorded) {
                step.before = now;
            }
            (step, depth)
        });
    }

    pub fn pause(&mut self) {
        let held = self.open.take().map(|(step, depth)| (step, depth, false));
        self.paused.push(held);
    }

    pub fn cut(&mut self, now: &Config) {
        for i in 0..self.paused.len() {
            let Some((step, _, cut)) = &mut self.paused[i] else { continue };
            if !std::mem::replace(cut, true) {
                let done = std::mem::replace(step, Step { before: now.clone(), ops: vec![] });
                self.close(done, || Some(now.clone()));
            }
        }
    }

    pub fn unpause(&mut self, now: impl FnOnce() -> Option<Config>) {
        self.open = self.paused.pop().flatten().map(|(mut step, depth, cut)| {
            if let Some(now) = cut.then(now).flatten() {
                step.before = now;
            }
            (step, depth)
        });
    }

    pub fn note(&mut self, op: Op) {
        if let Some((step, _)) = &mut self.open {
            step.ops.push(op);
        }
    }

    pub fn seal(&mut self) {
        self.steps.clear();
        self.note(Op::Lasting);
    }

    pub fn end(&mut self, now: impl FnOnce() -> Option<Config>) -> bool {
        let Some((step, depth)) = self.open.take() else { return false };
        if depth > 1 {
            self.open = Some((step, depth - 1));
            return false;
        }
        self.close(step, now)
    }

    fn close(&mut self, step: Step, now: impl FnOnce() -> Option<Config>) -> bool {
        if step.ops.contains(&Op::Lasting) {
            self.steps.clear();
        } else if !step.ops.is_empty() || now().is_none_or(|now| changed(&step.before, &now)) {
            self.steps.push(step);
            self.trim();
            return true;
        }
        false
    }

    fn trim(&mut self) {
        let extra = self.steps.len().saturating_sub(CAP);
        self.steps.drain(..extra);
    }

    pub fn open(&self) -> bool {
        self.open.is_some()
    }

    pub fn under_open(&mut self, before: Config, tab: u64) {
        if self.open.as_ref().is_some_and(|(s, _)| rewritten(s, &before, tab)) {
            self.steps.push(Step { before, ops: vec![] });
            self.trim();
        }
    }

    pub fn under_last(&mut self, before: Config, tab: u64) {
        let Some(last) = self.steps.len().checked_sub(1) else { return };
        if rewritten(&self.steps[last], &before, tab) {
            self.steps.insert(last, Step { before, ops: vec![] });
            self.trim();
        }
    }

    pub fn rebase(&mut self, now: &Config) {
        if let Some((step, _)) = &mut self.open {
            *step = Step { before: now.clone(), ops: vec![] };
        }
    }

    pub fn clear(&mut self, now: Option<&Config>) {
        self.steps.clear();
        let fresh = |c: &Config| Step { before: c.clone(), ops: vec![] };
        for held in &mut self.paused {
            *held = held.take().and_then(|(_, depth, _)| Some((fresh(now?), depth, true)));
        }
        match now {
            Some(c) => self.rebase(c),
            None => self.open = None,
        }
    }

    pub fn pop(&mut self) -> Option<Step> {
        self.steps.pop()
    }

    #[cfg(test)]
    pub fn held(&self) -> Option<&Config> {
        self.open.as_ref().map(|(s, _)| &s.before)
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.steps.len()
    }

    pub fn any(&self) -> bool {
        let moved = |s: &Step| s.ops.iter().any(|o| *o != Op::Lasting);
        !self.steps.is_empty() || self.paused.iter().flatten().any(|(s, _, _)| moved(s))
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
