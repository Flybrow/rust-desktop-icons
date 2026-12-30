use super::{Fill, Media, border::Border};
use crate::domain::{Config, Corner, Fence, Look, layouts::place, screens::Rect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Away {
    home: Rect,
    rolled: bool,
    locked: bool,
    group: Option<u64>,
    desktop: Option<String>,
    full: bool,
    back: Option<Rect>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    guest: bool,
}

pub type Afloat = Vec<(u64, Rect, Away)>;

impl Fence {
    pub fn full(&self) -> bool {
        self.away.as_ref().is_some_and(|a| a.full)
    }

    pub fn shown_media(&self) -> Option<Media> {
        let m = self.active().media.clone()?;
        Some(if self.full() { Media { border: Border::None, fill: Fill::Whole, back: true, ..m } } else { m })
    }

    pub fn on_screen(&self) -> Option<Fence> {
        let look =
            Look { corner: Corner::Square, corners: None, glass: false, color: 0, alpha: 255, wallpaper: false, ..self.look.clone() };
        let mut f = self.full().then(|| Fence { look, ..self.clone() })?;
        f.active_mut().media = self.shown_media();
        Some(f)
    }

    pub fn float(&mut self, to: Rect) {
        if self.away.is_none() {
            let (group, desktop) = (self.group.take(), self.desktop.take());
            let (home, rolled, locked) = (self.rect(), self.rolled, self.locked);
            self.away = Some(Away { home, rolled, locked, group, desktop, ..Away::default() });
            (self.rolled, self.locked) = (false, false);
        }
        place(self, to);
    }

    pub fn visit(&mut self) {
        self.float(self.rect());
        self.away.iter_mut().for_each(|a| a.guest = true);
    }

    pub fn guest(&self) -> bool {
        self.away.as_ref().is_some_and(|a| a.guest)
    }

    pub fn fill(&mut self, screen: Rect) {
        let back = self.away.is_some().then(|| self.rect());
        self.float(screen);
        if let Some(a) = self.away.as_mut().filter(|a| !a.full) {
            (a.full, a.back) = (true, back);
        }
    }

    pub fn unfill(&mut self) {
        let Some(a) = self.away.as_mut().filter(|a| a.full) else { return };
        match a.back.take() {
            Some(r) => {
                a.full = false;
                place(self, r);
            }
            None => _ = self.land(),
        }
    }

    pub fn land(&mut self) -> bool {
        let Some(a) = self.away.take() else { return false };
        let now = if a.full { a.back } else { Some(self.rect()) };
        self.apart = now.or(self.apart).filter(|_| !a.guest);
        (self.rolled, self.locked, self.group, self.desktop) = (a.rolled, a.locked, a.group, a.desktop);
        place(self, now.filter(|_| a.guest).unwrap_or(a.home));
        true
    }
}

impl Config {
    pub fn afloat(&self) -> Afloat {
        self.fences.iter().filter_map(|f| Some((f.id, f.rect(), f.away.clone()?))).collect()
    }

    pub fn land_all(&mut self) {
        self.fences.iter_mut().for_each(|f| _ = f.land());
    }

    pub fn refloat(&mut self, all: Afloat) {
        for (id, rect, was) in all {
            let Some(f) = self.fence_mut(id).filter(|f| f.active().media.is_some()) else { continue };
            f.float(rect);
            if let Some(a) = f.away.as_mut() {
                (a.full, a.back, a.guest) = (was.full, was.back, was.guest);
            }
        }
    }

    pub fn landed<R>(&mut self, f: impl FnOnce(&mut Config) -> R) -> R {
        let all = self.afloat();
        self.land_all();
        let out = f(self);
        self.refloat(all);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Look, Tab};

    fn zone() -> Fence {
        let mut f = Fence::new(1, "F", (100, 100, 480, 270), Look::default());
        f.tabs = vec![Tab::media(1, "M", vec![])];
        Fence { locked: true, rolled: true, group: Some(4), desktop: Some("{d}".into()), ..f }
    }

    #[test]
    fn a_zone_that_floats_comes_back_exactly_as_it_was() {
        let (was, mut f) = (zone(), zone());
        f.float([1500, 700, 400, 225]);
        assert_eq!((f.rect(), f.rolled, f.locked, f.group, f.desktop.clone()), ([1500, 700, 400, 225], false, false, None, None));
        f.float([10, 10, 300, 200]);
        assert!(f.land() && !f.land());
        assert_eq!(f, Fence { apart: Some([10, 10, 300, 200]), ..was }, "and its last place in front is remembered");
    }

    #[test]
    fn leaving_the_full_screen_goes_back_one_step() {
        let mut f = zone();
        f.fill([0, 0, 1920, 1080]);
        assert!(f.full() && f.rect() == [0, 0, 1920, 1080]);
        f.unfill();
        assert_eq!(f, zone());
        f.float([1500, 700, 400, 225]);
        f.fill([0, 0, 1920, 1080]);
        f.fill([1920, 0, 1920, 1080]);
        f.unfill();
        assert_eq!((f.full(), f.rect(), f.away.is_some()), (false, [1500, 700, 400, 225], true));
        f.unfill();
        assert!(f.away.is_some());
        f.fill([0, 0, 1920, 1080]);
        f.land();
        assert_eq!((f.rect(), f.apart), ([100, 100, 480, 270], Some([1500, 700, 400, 225])));
    }

    #[test]
    fn a_zone_opened_from_the_explorer_stays_where_it_was_put() {
        let mut f = Fence { locked: false, rolled: false, group: None, desktop: None, ..zone() };
        f.visit();
        assert!(f.guest() && !zone().guest());
        f.float([700, 80, 300, 200]);
        assert!(f.guest() && f.land());
        assert_eq!((f.rect(), f.guest(), f.apart), ([700, 80, 300, 200], false, None));
        f.visit();
        f.fill([0, 0, 1920, 1080]);
        f.unfill();
        assert_eq!((f.guest(), f.rect()), (true, [700, 80, 300, 200]));
        let mut c = Config { fences: vec![f], ..Config::default() };
        c.landed(|c| assert!(!c.fences[0].guest()));
        assert!(c.fences[0].guest());
    }

    #[test]
    fn what_moves_the_zones_of_the_desktop_moves_the_place_they_go_back_to() {
        let mut c = Config { fences: vec![zone()], ..Config::default() };
        c.fences[0].float([1500, 700, 400, 225]);
        c.landed(|c| c.fences[0].x += 50);
        assert_eq!(c.fences[0].rect(), [1500, 700, 400, 225]);
        c.fences[0].fill([0, 0, 1920, 1080]);
        c.landed(|c| assert_eq!(c.fences[0].rect(), [150, 100, 480, 270]));
        assert!(c.fences[0].full());
        c.fences[0].unfill();
        assert_eq!(c.fences[0].rect(), [1500, 700, 400, 225]);
        c.land_all();
        assert_eq!(c.fences[0].rect(), [150, 100, 480, 270]);
        assert!(c.afloat().is_empty());
    }
}
