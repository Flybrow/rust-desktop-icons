mod follow;
pub mod journal;
mod slots;

use super::{Config, Tab};
pub use follow::{GRACE_MS, Listing, Missing};
use serde::{Deserialize, Serialize};
pub use slots::{Wall, clear_spot, corner_slot, covered, free_slots};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pin {
    pub path: PathBuf,
    pub id: u64,
}

pub fn key(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

pub fn keys<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> HashSet<String> {
    paths.into_iter().map(|p| key(p)).collect()
}

impl Tab {
    pub fn pin_keys(&self) -> HashSet<String> {
        keys(self.pins.iter().map(|p| &p.path))
    }
}

impl Config {
    pub fn pinned(&self) -> Vec<PathBuf> {
        self.fences.iter().flat_map(|f| &f.tabs).flat_map(|t| &t.pins).map(|p| p.path.clone()).collect()
    }

    pub fn pin_keys(&self) -> HashSet<String> {
        self.fences.iter().flat_map(|f| &f.tabs).flat_map(|t| &t.pins).map(|p| key(&p.path)).collect()
    }

    pub fn unpin(&mut self, paths: &[PathBuf]) {
        let gone = keys(paths);
        for t in self.fences.iter_mut().flat_map(|f| f.tabs.iter_mut()) {
            t.pins.retain(|p| !gone.contains(&key(&p.path)));
        }
    }

    pub fn repin(&mut self, from: &Path, to: &Path) -> bool {
        let k = key(from);
        let mut hit = false;
        for p in self.fences.iter_mut().flat_map(|f| f.tabs.iter_mut()).flat_map(|t| t.pins.iter_mut()).filter(|p| key(&p.path) == k) {
            (p.path, hit) = (to.to_path_buf(), true);
        }
        hit
    }

    pub fn renamed(&mut self, from: &Path, to: &Path, dir: impl Fn(&Tab) -> PathBuf) -> bool {
        self.reface(from, to);
        if let Some((old, new)) = from.file_name().zip(to.file_name()) {
            let (k, old, new) = (key(from), old.to_string_lossy(), new.to_string_lossy());
            let holds = |t: &Tab| t.pins.iter().any(|p| key(&p.path) == k) || from.parent() == Some(dir(t).as_path());
            let tabs = self.fences.iter_mut().flat_map(|f| f.tabs.iter_mut());
            tabs.filter(|t| holds(t)).for_each(|t| super::order::rename(&mut t.order, &old, &new));
        }
        self.repin(from, to)
    }

    pub fn identify(&mut self, ids: &HashMap<String, u64>) -> bool {
        let mut hit = false;
        for p in self.fences.iter_mut().flat_map(|f| f.tabs.iter_mut()).flat_map(|t| t.pins.iter_mut()) {
            if let Some(&id) = ids.get(&key(&p.path)).filter(|id| **id != 0 && **id != p.id) {
                (p.id, hit) = (id, true);
            }
        }
        hit
    }

    pub fn repinned(&mut self, fence: u64, tab: u64, pins: Vec<Pin>) {
        let Some(t) = self.tab_mut(fence, tab) else { return };
        let old = std::mem::replace(&mut t.pins, pins);
        let (had, has) = (keys(old.iter().map(|p| &p.path)), t.pin_keys());
        let next = |o: &Pin| {
            let mut new = t.pins.iter().filter(|n| !had.contains(&key(&n.path)));
            let same = |n: &&Pin| o.id != 0 && o.id == n.id;
            new.clone().find(same).or_else(|| new.find(|n| n.path.file_name() == o.path.file_name()))
        };
        let gone = old.iter().filter(|o| !has.contains(&key(&o.path)));
        let renamed: Vec<(PathBuf, PathBuf)> = gone.filter_map(|o| Some((o.path.clone(), next(o)?.path.clone()))).collect();
        for (from, to) in &renamed {
            if let Some((from, to)) = from.file_name().zip(to.file_name()) {
                super::order::rename(&mut t.order, &from.to_string_lossy(), &to.to_string_lossy());
            }
        }
        renamed.iter().for_each(|(from, to)| _ = self.reface(from, to));
    }

    pub fn pin(&mut self, fence: u64, tab: u64, pins: Vec<Pin>) {
        let paths: Vec<PathBuf> = pins.iter().map(|p| p.path.clone()).collect();
        self.unpin(&paths);
        if let Some(t) = self.tab_mut(fence, tab) {
            t.pins.extend(pins);
        }
    }
}

#[cfg(test)]
fn pin(p: &str, id: u64) -> Pin {
    Pin { path: p.into(), id }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_pinned(c: &Config, p: &Path) -> bool {
        c.pin_keys().contains(&key(p))
    }
    use crate::domain::{Fence, Look};

    #[test]
    fn pins_move_between_tabs() {
        let mut a = Fence::new(1, "A", (0, 0, 200, 200), Look::default());
        a.tabs.push(Tab { id: 5, ..Tab::default() });
        let mut c = Config { fences: vec![a], ..Config::default() };
        c.pin(1, 1, vec![pin("D:\\a.txt", 1), pin("D:\\b.txt", 2)]);
        c.pin(1, 5, vec![pin("d:\\A.txt", 1)]);
        assert_eq!(c.tab(1, 1).unwrap().pins, vec![pin("D:\\b.txt", 2)]);
        assert!(c.tab(1, 5).unwrap().pin_keys().contains(&key(Path::new("D:\\a.txt"))) && is_pinned(&c, Path::new("D:\\B.TXT")));
        c.unpin(&["D:\\b.txt".into()]);
        assert_eq!(c.pinned(), vec![PathBuf::from("d:\\A.txt")]);
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap().sanitized().pinned(), c.pinned());
    }

    #[test]
    fn a_pinned_file_saved_again_by_its_program_is_still_followed() {
        let mut c = Config { fences: vec![Fence::new(1, "A", (0, 0, 9, 9), Look::default())], ..Config::default() };
        c.pin(1, 1, vec![pin("D:\\Report.docx", 5), pin("D:\\b.txt", 7), pin("D:\\gone.txt", 9)]);
        let ids = HashMap::from([("d:\\report.docx".to_string(), 50), ("d:\\b.txt".to_string(), 7), ("d:\\c.txt".to_string(), 0)]);
        assert!(c.identify(&ids) && !c.identify(&ids));
        assert_eq!(c.tab(1, 1).unwrap().pins.iter().map(|p| p.id).collect::<Vec<_>>(), [50, 7, 9]);
    }

    #[test]
    fn a_pinned_file_renamed_by_explorer_keeps_its_place_and_icon() {
        let mut c = Config { fences: vec![Fence::new(1, "A", (0, 0, 9, 9), Look::default())], ..Config::default() };
        let t = &mut c.fences[0].tabs[0];
        (t.pins, t.order) = (vec![pin("D:\\a.txt", 1), pin("D:\\b.txt", 7)], ["a.txt", "b.txt", "c.txt"].map(String::from).into());
        c.set_face(Path::new("D:\\b.txt"), Some(("x.ico".into(), 3)));
        c.repinned(1, 1, vec![pin("D:\\a.txt", 1), pin("D:\\z.txt", 7)]);
        let t = &c.fences[0].tabs[0];
        assert_eq!((t.order.join(" "), t.pins.len()), ("a.txt z.txt c.txt".into(), 2));
        assert_eq!(c.face(Path::new("D:\\z.txt")).map(|f| f.index), Some(3));
        c.repinned(1, 1, vec![pin("D:\\z.txt", 7)]);
        assert_eq!(c.fences[0].tabs[0].order.len(), 3, "a pin that goes away leaves the order alone");
    }

    #[test]
    fn pinned_files_that_follow_a_moved_desktop_keep_their_place_and_icon() {
        let mut c = Config { fences: vec![Fence::new(1, "A", (0, 0, 9, 9), Look::default())], ..Config::default() };
        let t = &mut c.fences[0].tabs[0];
        (t.pins, t.order) = (vec![pin("C:\\D\\a.txt", 1), pin("C:\\D\\b.txt", 2)], ["b.txt", "a.txt"].map(String::from).into());
        c.set_face(Path::new("C:\\D\\b.txt"), Some(("x.ico".into(), 3)));
        c.repinned(1, 1, vec![pin("E:\\D\\a.txt", 71), pin("E:\\D\\b.txt", 72)]);
        assert_eq!(c.fences[0].tabs[0].order.join(" "), "b.txt a.txt");
        assert_eq!(c.face(Path::new("E:\\D\\b.txt")).map(|f| f.index), Some(3), "the files have new ids on the other drive");
    }

    #[test]
    fn a_renamed_file_keeps_its_place_whether_it_is_pinned_or_in_the_tab_folder() {
        let mut c = Config { fences: vec![Fence::new(1, "A", (0, 0, 9, 9), Look::default())], ..Config::default() };
        c.fences[0].tabs.push(Tab { id: 5, order: vec!["a.txt".into()], ..Tab::default() });
        c.fences[0].tabs[0].order = vec!["a.txt".into(), "b.txt".into()];
        c.set_face(Path::new("D:\\1\\a.txt"), Some(("x.ico".into(), 3)));
        let dir = |t: &Tab| PathBuf::from(format!("D:\\{}", t.id));
        assert!(!c.renamed(Path::new("D:\\1\\a.txt"), Path::new("D:\\1\\z.txt"), dir));
        assert_eq!(c.fences[0].tabs[0].order.join(" "), "z.txt b.txt");
        assert_eq!((c.fences[0].tabs[1].order.join(" "), c.face(Path::new("D:\\1\\z.txt")).is_some()), ("a.txt".into(), true));
        c.fences[0].tabs[1].pins = vec![pin("C:\\Desk\\a.txt", 4)];
        assert!(c.renamed(Path::new("C:\\Desk\\a.txt"), Path::new("C:\\Desk\\a (2).txt"), dir));
        let t = &c.fences[0].tabs[1];
        assert_eq!((t.order.join(" "), t.pins.clone()), ("a (2).txt".into(), vec![pin("C:\\Desk\\a (2).txt", 4)]));
    }

    #[test]
    fn a_renamed_pinned_icon_keeps_its_pin() {
        let mut c = Config { fences: vec![Fence::new(1, "A", (0, 0, 9, 9), Look::default())], ..Config::default() };
        c.fences[0].tabs[0].pins.push(Pin { path: "D:\\Desk\\a.txt".into(), id: 3 });
        assert!(c.repin(Path::new("d:\\desk\\A.TXT"), Path::new("D:\\Desk\\b.txt")));
        assert_eq!(c.fences[0].tabs[0].pins, vec![Pin { path: "D:\\Desk\\b.txt".into(), id: 3 }]);
        assert!(!c.repin(Path::new("D:\\Desk\\a.txt"), Path::new("D:\\x")));
    }

    #[test]
    fn pins_are_found_only_where_they_are() {
        let mut c = Config { fences: vec![Fence::new(1, "A", (0, 0, 9, 9), Look::default())], ..Config::default() };
        c.fences[0].tabs[0].pins = vec![pin("D:\\a.txt", 1), pin("D:\\Été.txt", 2)];
        assert!(is_pinned(&c, Path::new("d:\\A.TXT")) && !is_pinned(&c, Path::new("D:\\b.txt")));
        assert!(is_pinned(&c, Path::new("d:\\éTÉ.txt")) && !Tab::default().pin_keys().contains(&key(Path::new("D:\\a.txt"))));
        let set = c.pin_keys();
        assert!(set.contains(&key(Path::new("D:\\A.TXT"))) && set.contains("d:\\été.txt") && set.len() == 2);
        assert_eq!(keys(&[PathBuf::from("X:\\A"), PathBuf::from("x:\\a")]).len(), 1);
    }
}
