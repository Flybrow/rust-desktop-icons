use super::{
    Config, Fence,
    layouts::{last, place},
    screens::{Adapt, KEPT, Rect, Screen, same, settle},
};
use std::collections::HashMap;

type Places = HashMap<u64, Rect>;

#[derive(Default)]
pub struct Rest {
    areas: Vec<(Vec<Screen>, Places)>,
    last: Places,
}

fn places(fences: &[Fence]) -> Places {
    fences.iter().map(|f| (f.id, f.rect())).collect()
}

impl Rest {
    fn of(&self, area: &[Screen], id: u64) -> Option<Rect> {
        self.areas.iter().find(|(s, _)| s == area)?.1.get(&id).copied()
    }

    fn leave(&mut self, area: &[Screen], now: Places) {
        self.areas.retain(|(s, _)| same(s, area) && s != area);
        for (_, p) in &mut self.areas {
            p.retain(|id, _| now.get(id) == self.last.get(id));
        }
        self.areas.push((area.to_vec(), now));
        last(&mut self.areas, KEPT);
    }
}

impl Config {
    pub fn shift(&mut self, now: &[Screen], rest: &mut Rest) -> bool {
        let (old, before) = (std::mem::replace(&mut self.screens, now.to_vec()), places(&self.fences));
        rest.leave(&old, before.clone());
        self.settle_all(&old, |f| rest.of(now, f.id));
        self.reach(now);
        rest.last = places(&self.fences);
        rest.last != before
    }

    pub fn catch_up(&mut self, now: &Config, rest: &Rest) {
        if self.screens == now.screens || !same(&self.screens, &now.screens) {
            return;
        }
        let old = std::mem::replace(&mut self.screens, now.screens.clone());
        self.settle_all(&old, |f| now.fence(f.id).filter(|_| rest.of(&old, f.id) == Some(f.rect())).map(Fence::rect));
    }

    fn settle_all(&mut self, old: &[Screen], known: impl Fn(&Fence) -> Option<Rect>) {
        let keep = self.screen_adapt == Adapt::Keep;
        for f in &mut self.fences {
            let to = known(f).unwrap_or_else(|| if keep { f.rect() } else { settle(f, f.rect(), old, &self.screens) });
            place(f, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: Rect = [0, 0, 1920, 1032];
    const KEYBOARD: Rect = [0, 0, 1920, 560];
    const BANNER: Rect = [0, 130, 1920, 1032];

    fn one(work: Rect) -> [Screen; 1] {
        [Screen { full: [0, 0, 1920, 1080], work, dpi: 96 }]
    }

    fn at(id: u64, y: i32) -> Fence {
        Fence { id, x: 100, y, w: 300, h: 240, rolled: true, ..Fence::default() }
    }

    fn tops(c: &Config) -> Vec<i32> {
        c.fences.iter().map(|f| f.y).collect()
    }

    fn start() -> Config {
        Config { fences: vec![at(1, 10), at(2, 50), at(3, 520), at(4, 998)], screens: one(USUAL).to_vec(), ..Config::default() }
    }

    #[test]
    fn an_area_reserved_for_a_while_gives_every_fence_its_place_back() {
        let (mut c, mut rest) = (start(), Rest::default());
        assert!(c.shift(&one(BANNER), &mut rest));
        assert_eq!(tops(&c), [130, 130, 520, 998], "no title stays under a bar at the top");
        assert!(c.shift(&one(USUAL), &mut rest) && c.shift(&one(KEYBOARD), &mut rest));
        assert_eq!(tops(&c), [10, 50, 520, 526], "only the fence docked at the bottom follows");
        assert!(c.shift(&one(USUAL), &mut rest));
        assert_eq!(tops(&c), [10, 50, 520, 998], "one that was near the reserved edge by chance stays");
        c.shift(&one(KEYBOARD), &mut rest);
        c.shift(&one(BANNER), &mut rest);
        c.shift(&one(KEYBOARD), &mut rest);
        (c.fences[0].y, c.fences[1].y) = (300, 526);
        c.shift(&one(USUAL), &mut rest);
        assert_eq!(tops(&c), [300, 998, 520, 998], "a fence moved meanwhile counts from its new place");
    }

    #[test]
    fn places_come_back_after_a_lasting_change_too() {
        let (mut c, mut rest, tall) = (start(), Rest::default(), one([0, 0, 1920, 1000]));
        c.shift(&tall, &mut rest);
        assert_eq!(tops(&c), [10, 50, 520, 966], "a taller taskbar");
        c.shift(&one(KEYBOARD), &mut rest);
        c.shift(&tall, &mut rest);
        assert_eq!(tops(&c), [10, 50, 520, 966]);
    }

    #[test]
    fn fences_kept_where_they_are_only_move_to_stay_in_sight() {
        let (mut c, mut rest) = (Config { screen_adapt: Adapt::Keep, ..start() }, Rest::default());
        assert!(!c.shift(&one([0, 0, 1920, 1016]), &mut rest), "still half in sight");
        assert!(c.shift(&one(KEYBOARD), &mut rest));
        assert_eq!(tops(&c), [10, 50, 520, 526]);
        c.shift(&one(USUAL), &mut rest);
        assert_eq!((tops(&c), c.screens), (tops(&start()), one(USUAL).to_vec()));
    }

    #[test]
    fn undoing_a_step_made_while_an_area_was_reserved_moves_no_other_fence() {
        let (mut c, mut rest) = (start(), Rest::default());
        c.shift(&one(KEYBOARD), &mut rest);
        let mut before = c.clone();
        c.fences[0].y = 200;
        c.shift(&one(USUAL), &mut rest);
        assert_eq!(tops(&c), [200, 50, 520, 998]);
        before.catch_up(&c, &rest);
        assert_eq!((tops(&before), &before.screens), (vec![10, 50, 520, 998], &c.screens), "only the fence moved by the step goes back");
        let same = c.clone();
        c.catch_up(&same, &rest);
        assert_eq!(c, same);
    }
}
