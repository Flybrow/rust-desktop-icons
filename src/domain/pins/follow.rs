use super::{Pin, key};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

pub const GRACE_MS: u64 = 2000;

#[derive(Debug, Default)]
pub struct Missing(HashMap<String, u64>);

impl Missing {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn prune<'a>(&mut self, pins: impl IntoIterator<Item = &'a Pin>) {
        let live: HashSet<String> = pins.into_iter().map(|p| key(&p.path)).collect();
        self.0.retain(|k, _| live.contains(k));
    }

    fn lasted(&mut self, k: &str, now: u64) -> bool {
        let since = *self.0.entry(k.to_string()).or_insert(now);
        now.saturating_sub(since) >= GRACE_MS
    }
}

pub fn temp(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('~') && n.to_ascii_lowercase().ends_with(".tmp"))
}

pub struct Listing {
    paths: HashMap<String, (PathBuf, u64)>,
    ids: HashMap<u64, PathBuf>,
    desks: Vec<PathBuf>,
}

impl Listing {
    pub fn new(entries: Vec<(PathBuf, u64)>, desks: Vec<PathBuf>) -> Self {
        let mut ids = HashMap::new();
        for (p, id) in entries.iter().filter(|(p, id)| *id != 0 && !temp(p)) {
            ids.entry(*id).or_insert_with(|| p.clone());
        }
        Self { paths: entries.into_iter().map(|(p, id)| (key(&p), (p, id))).collect(), ids, desks }
    }

    fn away(&self, p: &Path) -> bool {
        let dir = |d: &Path| key(d).trim_end_matches('\\').to_string();
        p.parent().is_some_and(|d| !self.desks.iter().any(|k| dir(k) == dir(d)))
    }

    fn heir(&self, p: &Pin, away: bool) -> Option<&(PathBuf, u64)> {
        let path = match away {
            true => self.desks.iter().filter_map(|d| Some(d.join(p.path.file_name()?))).find(|n| self.paths.contains_key(&key(n))),
            false => self.ids.get(&p.id).filter(|_| p.id != 0).cloned(),
        };
        self.paths.get(&key(&path?))
    }

    pub fn follow(&self, pins: &[Pin], missing: &mut Missing, now: u64, exists: impl Fn(&Path) -> bool) -> (Vec<Pin>, Vec<PathBuf>) {
        let (mut out, mut seen, mut held) = (vec![], HashSet::new(), vec![]);
        for p in pins {
            let k = key(&p.path);
            let away = self.away(&p.path);
            let there = away && exists(&p.path);
            let moved = self.heir(p, away);
            let unplugged = away && !there && moved.is_none() && p.path.ancestors().last().is_some_and(|root| !exists(root));
            let found = match self.paths.get(&k) {
                Some(e) => {
                    missing.0.remove(&k);
                    Some(e.clone())
                }
                None if there || unplugged => {
                    missing.0.remove(&k);
                    Some((p.path.clone(), p.id))
                }
                None if !missing.lasted(&k, now) => {
                    held.extend(moved.map(|m| m.0.clone()));
                    Some((p.path.clone(), p.id))
                }
                None => {
                    missing.0.remove(&k);
                    moved.cloned()
                }
            };
            if let Some((path, id)) = found.filter(|(path, _)| seen.insert(key(path))) {
                out.push(Pin { path, id });
            }
        }
        (out, held)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::pin, *};

    fn listing(e: &[(&str, u64)]) -> Listing {
        Listing::new(e.iter().map(|(p, id)| (PathBuf::from(p), *id)).collect(), vec!["D:\\".into()])
    }

    fn nowhere(_: &Path) -> bool {
        false
    }

    #[test]
    fn pins_follow_a_desktop_moved_to_another_drive() {
        let (mut m, pins) = (Missing::default(), [pin("C:\\Desk\\A.txt", 1), pin("C:\\Desk\\late.txt", 9), pin("C:\\Desk\\gone.txt", 3)]);
        let l = listing(&[("D:\\a.txt", 71), ("D:\\other.txt", 9)]);
        let there = |p: &Path| p.ends_with("late.txt") || p == Path::new("C:\\");
        let (kept, held) = l.follow(&pins, &mut m, 0, there);
        assert_eq!((kept, held), (pins.to_vec(), vec![PathBuf::from("D:\\a.txt")]));
        let after = l.follow(&pins, &mut m, GRACE_MS, there).0;
        assert_eq!(after, [pin("D:\\a.txt", 71), pin("C:\\Desk\\late.txt", 9)], "found by name: ids belong to a drive");
        assert!(!m.any(), "a file still in the old folder is not checked again and again");
    }

    #[test]
    fn a_pin_of_an_old_desktop_waits_for_its_drive_and_never_takes_a_namesake() {
        let (mut m, pins) = (Missing::default(), [pin("E:\\Old\\read.txt", 1), pin("E:\\Old\\a.txt", 2)]);
        let l = listing(&[("D:\\other.txt", 3)]);
        l.follow(&pins, &mut m, 0, nowhere);
        assert_eq!(l.follow(&pins, &mut m, GRACE_MS, nowhere).0, pins.to_vec(), "the drive is away, not the files");
        let l = listing(&[("D:\\read.txt", 9)]);
        let plugged = |p: &Path| p.ends_with("read.txt") || p == Path::new("E:\\");
        l.follow(&pins, &mut m, 0, plugged);
        assert_eq!(
            l.follow(&pins, &mut m, GRACE_MS, plugged).0,
            [pin("E:\\Old\\read.txt", 1)],
            "still there: not the one of the new desktop"
        );
    }

    #[test]
    fn a_rename_is_followed_on_a_desktop_at_the_root_of_a_share() {
        let (mut m, pins) = (Missing::default(), [pin(r"\\nas\desk\a.txt", 1)]);
        let l = Listing::new(vec![(PathBuf::from(r"\\nas\desk\b.txt"), 1)], vec![r"\\nas\desk".into()]);
        l.follow(&pins, &mut m, 0, nowhere);
        assert_eq!(l.follow(&pins, &mut m, GRACE_MS, nowhere).0, [pin(r"\\nas\desk\b.txt", 1)]);
    }

    #[test]
    fn present_pins_follow_the_listing_case_and_id() {
        let mut m = Missing::default();
        let l = listing(&[("D:\\A.TXT", 7), ("D:\\other.txt", 9)]);
        assert_eq!(l.follow(&[pin("D:\\a.txt", 1)], &mut m, 0, nowhere), (vec![pin("D:\\A.TXT", 7)], vec![]));
        assert_eq!(l.follow(&[pin("D:\\a.txt", 1), pin("D:\\A.txt", 1)], &mut m, 0, nowhere).0.len(), 1);
    }

    #[test]
    fn a_missing_pin_waits_for_a_second_scan_before_moving_or_going() {
        let mut m = Missing::default();
        let pins = [pin("D:\\b.txt", 2), pin("D:\\c.txt", 3), pin("D:\\x.txt", 0)];
        let l = listing(&[("D:\\renamed.txt", 2)]);
        let (kept, held) = l.follow(&pins, &mut m, 1000, nowhere);
        assert_eq!((kept, held), (pins.to_vec(), vec![PathBuf::from("D:\\renamed.txt")]), "first scan: nothing changes");
        assert_eq!(l.follow(&pins, &mut m, 1000 + GRACE_MS - 1, nowhere).0, pins.to_vec(), "too soon");
        assert_eq!(l.follow(&pins, &mut m, 1000 + GRACE_MS, nowhere).0, vec![pin("D:\\renamed.txt", 2)]);
        assert_eq!(l.follow(&pins, &mut m, 1000 + GRACE_MS + 1, nowhere).0, pins.to_vec(), "a new absence starts a new wait");
    }

    #[test]
    fn a_pin_back_in_time_is_kept_and_forgets_its_absence() {
        let mut m = Missing::default();
        let doc = [pin("D:\\doc.docx", 5)];
        let saving = listing(&[("D:\\~WRL0001.tmp", 5)]);
        assert_eq!(saving.follow(&doc, &mut m, 0, nowhere), (doc.to_vec(), vec![]), "never follows an Office temp name");
        assert_eq!(listing(&[("D:\\doc.docx", 6)]).follow(&doc, &mut m, 10, nowhere).0, vec![pin("D:\\doc.docx", 6)]);
        assert_eq!(saving.follow(&doc, &mut m, GRACE_MS, nowhere).0, doc.to_vec(), "the absence was forgotten");
        assert!(saving.follow(&doc, &mut m, GRACE_MS * 2, nowhere).0.is_empty());
    }

    #[test]
    fn absences_of_unpinned_paths_are_pruned() {
        let mut m = Missing::default();
        let gone = [pin("D:\\gone.txt", 0)];
        listing(&[]).follow(&gone, &mut m, 0, nowhere);
        m.prune(&[]);
        assert_eq!(listing(&[]).follow(&gone, &mut m, GRACE_MS, nowhere).0, gone.to_vec(), "pruned: the wait starts again");
        assert!(m.any());
        m.clear();
        assert!(!m.any());
        assert!(temp(Path::new("C:\\d\\~WRD0003.TMP")) && !temp(Path::new("C:\\d\\a.tmp")) && !temp(Path::new("C:\\d\\~a.txt")));
    }
}
