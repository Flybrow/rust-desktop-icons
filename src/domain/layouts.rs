use super::{
    Config, Fence, compat,
    model::clean,
    screens::{self, KEPT, Rect, Screen, same, scale, settle},
    side,
};
use serde::{Deserialize, Serialize};

pub const SNAPSHOTS: usize = 10;
const PLACES: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    #[serde(deserialize_with = "compat::known")]
    pub screens: Vec<Screen>,
    #[serde(deserialize_with = "compat::known")]
    pub fences: Vec<(u64, Rect)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    #[serde(deserialize_with = "compat::text")]
    pub name: String,
    pub layout: Layout,
}

impl Layout {
    pub fn rect(&self, id: u64) -> Option<Rect> {
        self.fences.iter().find(|(f, _)| *f == id).map(|(_, r)| *r)
    }

    fn sanitized(mut self) -> Self {
        self.fences.truncate(PLACES);
        self.fences.iter_mut().for_each(|(_, r)| *r = Fence::bounded(*r));
        Layout { screens: screens::sanitized(self.screens), ..self }
    }
}

pub(super) fn last<T>(v: &mut Vec<T>, n: usize) {
    let extra = v.len().saturating_sub(n);
    v.drain(..extra);
}

const STEP: usize = 16;

pub struct Around<'a> {
    pub area: Rect,
    pub from: Rect,
    pub others: &'a [Rect],
    pub gap: i32,
    pub bar: i32,
    pub margin: i32,
}

impl Around<'_> {
    fn anchor(&self, f: &Fence) -> (i32, i32) {
        let (x, y) = beside(self.from, self.area, self.gap, self.others);
        let (was_far, [ax, ay, aw, ah]) = (self.from[0] < f.x || self.from[1] < f.y, self.area);
        let along = |pos: i32, len: i32, span: (i32, i32)| {
            let (far, end) = (|p| side::far(p, self.bar, len, span, self.margin), pos + len - self.bar);
            if far(end) && (was_far || far(pos)) { end } else { pos }
        };
        match (f.vertical, f.rolled) {
            (true, _) => (along(x, self.from[2], (ax, ax + aw)), y),
            (false, true) => (x, along(y, self.from[3], (ay, ay + ah))),
            _ => (x, y),
        }
    }
}

pub fn beside([fx, fy, w, h]: Rect, [ax, ay, aw, ah]: Rect, gap: i32, others: &[Rect]) -> (i32, i32) {
    let fits = |&(x, y): &(i32, i32)| x >= ax && y >= ay && x + w <= ax + aw && y + h <= ay + ah;
    let free = |&(x, y): &(i32, i32)| {
        others.iter().all(|&[ox, oy, ow, oh]| x + w + gap <= ox || ox + ow + gap <= x || y + h + gap <= oy || oy + oh + gap <= y)
    };
    let near = [(fx + w + gap, fy), (fx - w - gap, fy), (fx, fy + h + gap), (fx, fy - h - gap)];
    let dist = |&(x, y): &(i32, i32)| (x as i64 - fx as i64).pow(2) + (y as i64 - fy as i64).pow(2);
    let spots = (ay..=ay + ah - h).step_by(STEP).flat_map(|y| (ax..=ax + aw - w).step_by(STEP).map(move |x| (x, y)));
    near.into_iter()
        .filter(fits)
        .find(free)
        .or_else(|| spots.filter(free).min_by_key(dist))
        .or_else(|| near.into_iter().find(fits))
        .unwrap_or((fx + gap, fy + gap))
}

impl Config {
    pub fn duplicate(&mut self, id: u64, at: &Around, taken: &[u64]) -> Option<Fence> {
        let src = self.fence(id)?.clone();
        let mut ids = self.ids(taken);
        let mut fresh = || ids.take();
        let (x, y) = at.anchor(&src);
        let tabs = src.tabs.iter().map(|t| super::Tab { id: fresh(), order: vec![], pins: vec![], system: vec![], ..t.clone() }).collect();
        let copy = Fence { id: fresh(), x, y, tabs, tab: 0, group: None, away: None, apart: None, ..src };
        self.fences.push(copy.clone());
        Some(copy)
    }
}

pub fn place(f: &mut Fence, r: Rect) {
    [f.x, f.y, f.w, f.h] = Fence::bounded(r);
}

impl Config {
    pub(super) fn sanitize_places(&mut self) {
        self.screens = screens::sanitized(std::mem::take(&mut self.screens));
        last(&mut self.layouts, KEPT);
        self.layouts = std::mem::take(&mut self.layouts).into_iter().map(Layout::sanitized).collect();
        last(&mut self.snapshots, SNAPSHOTS);
        for s in &mut self.snapshots {
            s.name = clean(&s.name);
            s.layout = std::mem::take(&mut s.layout).sanitized();
        }
    }

    pub fn layout(&self) -> Layout {
        Layout { screens: self.screens.clone(), fences: self.fences.iter().map(|f| (f.id, f.rect())).collect() }
    }

    pub fn snapshot(&mut self, name: String) -> bool {
        let room = self.snapshots.len() < SNAPSHOTS;
        if room {
            let layout = self.layout();
            self.snapshots.push(Snapshot { name, layout });
        }
        room
    }

    pub fn restore(&mut self, i: usize) -> bool {
        let Some(l) = self.snapshots.get(i).map(|s| s.layout.clone()) else { return false };
        let moved = !l.screens.is_empty() && !self.screens.is_empty() && !same(&l.screens, &self.screens);
        for f in &mut self.fences {
            if let Some(r) = l.rect(f.id) {
                let to = if moved { scale } else { settle };
                place(f, to(f, Fence::bounded(r), &l.screens, &self.screens));
            }
        }
        true
    }

    pub fn rename_snapshot(&mut self, i: usize, was: &str, name: &str) {
        let name = clean(name.trim());
        if let Some(s) = self.snapshots.get_mut(i).filter(|s| s.name == was && !name.is_empty()) {
            s.name = name;
        }
    }

    pub fn forget_snapshot(&mut self, i: usize) {
        if i < self.snapshots.len() {
            self.snapshots.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Kind, Look, Tab, system::Sys};

    fn copy(c: &mut Config, area: Rect, gap: i32) -> Option<Fence> {
        let others: Vec<Rect> = c.fences.iter().map(Fence::rect).collect();
        c.duplicate(1, &Around { area, from: others[0], others: &others, gap, bar: 34, margin: 16 }, &[])
    }

    #[test]
    fn a_copy_of_a_docked_fence_is_drawn_beside_it_not_over_it() {
        let area = [0, 0, 1920, 1040];
        let made = |f: Fence, from: Rect, others: &[Rect]| {
            let mut c = Config { fences: vec![f], ..Config::default() };
            let d = c.duplicate(1, &Around { area, from, others, gap: 16, bar: 34, margin: 16 }, &[]).unwrap();
            (d.x, d.y)
        };
        let right = Fence { vertical: true, ..Fence::new(1, "R", (1886, 100, 360, 300), Look::default()) };
        let from = [1560, 100, 360, 300];
        assert_eq!(made(right.clone(), from, &[from]), (1184, 100), "it opens to the right again, beside the first one");
        let block = [1184, 100, 360, 300];
        assert_eq!(made(right, from, &[from, block]), (1886, 416), "below, docked on the same edge");
        let bottom = Fence { rolled: true, ..Fence::new(1, "B", (100, 1006, 300, 240), Look::default()) };
        let from = [100, 800, 300, 240];
        assert_eq!(made(bottom, from, &[from]), (416, 1006), "a rolled one stays at the bottom");
        let open = Fence::new(1, "O", (100, 100, 300, 240), Look::default());
        assert_eq!(made(open, [100, 100, 300, 120], &[[100, 100, 300, 120]]), (416, 100));
    }

    #[test]
    fn duplicate_copies_look_and_tabs_without_content() {
        let mut a = Fence::new(1, "Docs", (100, 100, 300, 200), Look { color: 0x123, ..Look::default() });
        a.tabs[0].kinds = vec![Kind::Images];
        a.tabs[0].order = vec!["x.txt".into()];
        a.tabs[0].system = vec![Sys::RecycleBin];
        a.tabs.push(Tab { id: 2, title: "Web".into(), portal: Some("/w".into()), ..Tab::default() });
        a.group = Some(4);
        let mut c = Config { fences: vec![a], ..Config::default() };
        let d = copy(&mut c, [0, 0, 1000, 800], 10).unwrap();
        assert_eq!((d.id, d.x, d.y, d.w, d.h, d.look.color, d.group), (5, 410, 100, 300, 200, 0x123, None));
        assert_eq!(d.tabs.iter().map(|t| (t.id, t.title.as_str())).collect::<Vec<_>>(), vec![(3, "Docs"), (4, "Web")]);
        assert!(d.tabs[0].order.is_empty() && d.tabs[0].system.is_empty() && d.tabs[0].kinds == vec![Kind::Images]);
        assert_eq!((d.tabs[1].portal.as_deref(), c.fences.len(), c.next_id(&[])), (Some(std::path::Path::new("/w")), 2, 6));
        let own = [700, 600, 300, 200];
        assert_eq!(c.duplicate(9, &Around { area: own, from: own, others: &[], gap: 10, bar: 34, margin: 16 }, &[]), None);
        assert_eq!((beside(own, [0, 0, 1000, 800], 10, &[own]), beside(own, own, 10, &[own])), ((390, 600), (710, 610)));
    }

    #[test]
    fn duplicate_avoids_other_fences() {
        let (own, right) = ([100, 100, 300, 200], [410, 100, 300, 200]);
        let area = [0, 0, 1900, 1000];
        assert_eq!(beside(own, area, 10, &[own, right]), (100, 310));
        let all = [own, right, [100, 310, 300, 200], [720, 0, 300, 600]];
        let p = beside(own, area, 10, &all);
        assert!(all.iter().all(|&[x, y, w, h]| p.0 + 300 + 10 <= x || x + w + 10 <= p.0 || p.1 + 200 + 10 <= y || y + h + 10 <= p.1));
        assert_eq!(p, (96, 528));
        let full = [[0, 0, 1900, 1000]];
        assert_eq!(beside(own, area, 10, &full), (410, 100));
    }

    fn fence(id: u64, x: i32) -> Fence {
        Fence { id, x, y: 10, w: 300, h: 200, ..Fence::default() }
    }

    #[test]
    fn snapshots_restore_known_fences() {
        let mut c = Config { fences: vec![fence(1, 100), fence(2, 500)], ..Config::default() };
        assert!(c.snapshot("A".into()));
        c.fences[0].x = 900;
        c.fences.push(fence(3, 50));
        assert!(c.restore(0));
        assert_eq!(c.fences.iter().map(|f| f.x).collect::<Vec<_>>(), vec![100, 500, 50]);
        assert!(!c.restore(4));
        let saved: Vec<bool> = (0..12).map(|k| c.snapshot(format!("S{k}"))).collect();
        assert_eq!(saved.iter().filter(|s| **s).count(), SNAPSHOTS - 1, "a full list refuses, it never drops the oldest");
        assert_eq!((c.snapshots.len(), c.snapshots[0].name.as_str()), (SNAPSHOTS, "A"));
        c.forget_snapshot(0);
        c.forget_snapshot(99);
        assert_eq!(c.snapshots[0].name, "S0");
        assert!(c.snapshot("again".into()));
        c.rename_snapshot(0, "S0", "  Bureau\tmaison  ");
        c.rename_snapshot(0, "Bureaumaison", "   ");
        c.rename_snapshot(42, "S0", "x");
        c.rename_snapshot(0, "S1", "Another layout took its place while the name was typed");
        assert_eq!(c.snapshots[0].name, "Bureaumaison");
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.snapshots, c.snapshots);
    }

    #[test]
    fn snapshots_follow_the_screen() {
        let big = Screen { full: [0, 0, 3840, 2160], work: [0, 0, 3840, 2160], dpi: 96 };
        let small = Screen { full: [0, 0, 1920, 1080], work: [0, 0, 1920, 1080], dpi: 96 };
        let mut c = Config { fences: vec![fence(1, 2000)], screens: vec![big], ..Config::default() };
        c.snapshot("big".into());
        c.screens = vec![small];
        c.restore(0);
        assert_eq!((c.fences[0].x, c.fences[0].w), (1000, 150));
    }

    #[test]
    fn a_copy_goes_left_then_below_then_above() {
        let (own, area) = ([400, 400, 100, 100], [0, 0, 1000, 1000]);
        let (right, left, below) = ([510, 400, 100, 100], [290, 400, 100, 100], [400, 510, 100, 100]);
        assert_eq!(beside(own, area, 10, &[own, right]), (290, 400));
        assert_eq!(beside(own, area, 10, &[own, right, left]), (400, 510));
        assert_eq!(beside(own, area, 10, &[own, right, left, below]), (400, 290));
        let ring = [own, right, left, below, [400, 290, 100, 100]];
        let (x, y) = beside(own, area, 10, &ring);
        assert!((x - 400).abs() <= 250 && (y - 400).abs() <= 250 && (x, y) != (400, 400), "{x} {y}");
        let mut a = Fence::new(1, "A", (400, 400, 100, 100), Look::default());
        a.tabs.push(Tab { id: 2, pins: vec![crate::domain::pins::Pin { path: "x".into(), id: 1 }], ..Tab::default() });
        a.tab = 1;
        let mut c = Config {
            fences: vec![a, Fence { id: 3, x: 510, y: 400, w: 100, h: 100, ..Fence::new(3, "B", (510, 400, 100, 100), Look::default()) }],
            ..Config::default()
        };
        c.fences.push(Fence::new(4, "C", (290, 400, 100, 100), Look::default()));
        let d = copy(&mut c, area, 10).unwrap();
        assert_eq!((d.x, d.y, d.tab), (400, 510, 0));
        assert!(d.tabs.iter().all(|t| t.pins.is_empty()));
        c.snapshot("A".into());
        c.forget_snapshot(1);
        assert_eq!(c.snapshots.len(), 1);
    }

    #[test]
    fn saved_layouts_bound_their_screens() {
        let wild = screens::Screen { full: [-2_000_000_000, 0, 2_000_000_000, -5], work: [9, 9, 1, 1], dpi: 0 };
        let l = Layout { screens: vec![wild; 3], fences: vec![] };
        let c = Config { layouts: vec![l.clone()], snapshots: vec![Snapshot { name: "S".into(), layout: l }], ..Config::default() };
        let (c, bounded) = (c.sanitized(), screens::sanitized(vec![wild; 3]));
        assert_eq!((&c.layouts[0].screens, &c.snapshots[0].layout.screens), (&bounded, &bounded));
    }
}
