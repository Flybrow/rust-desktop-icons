#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Press,
    Launch,
    Hover,
    Select,
    Arrive,
}

impl Kind {
    pub fn ms(self) -> f32 {
        match self {
            Kind::Press => 140.,
            Kind::Launch => 320.,
            Kind::Hover => 100.,
            Kind::Select => 140.,
            Kind::Arrive => 280.,
        }
    }
}

pub const TAB_MS: f32 = 180.;
pub const MENU_MS: f32 = 220.;
pub const MENU_SLIDE: i32 = 10;
pub const PRESSED: f32 = 0.9;
const CAP: usize = 64;

pub fn ease_out(q: f32) -> f32 {
    let q = q.clamp(0., 1.);
    1. - (1. - q).powi(3)
}

pub fn back_out(q: f32) -> f32 {
    let (c, q) = (1.7, q.clamp(0., 1.) - 1.);
    1. + (c + 1.) * q.powi(3) + c * q.powi(2)
}

pub fn progress(start: f64, ms: f32, now: f64) -> f32 {
    ((now - start) as f32 / ms).clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub scale: f32,
    pub hover: f32,
    pub select: f32,
    pub halo: Option<(f32, f32)>,
}

impl Default for Look {
    fn default() -> Self {
        Look { scale: 1., hover: 1., select: 1., halo: None }
    }
}

impl Look {
    pub fn still(&self) -> bool {
        *self == Look::default()
    }
}

pub struct Fx<K> {
    list: Vec<(K, Kind, f64)>,
    held: Option<K>,
    tab: Option<(f32, f64)>,
}

impl<K> Default for Fx<K> {
    fn default() -> Self {
        Fx { list: vec![], held: None, tab: None }
    }
}

impl<K: PartialEq> Fx<K> {
    pub fn start(&mut self, k: K, kind: Kind, now: f64) {
        self.list.retain(|(x, t, _)| !(*x == k && *t == kind));
        if self.list.len() < CAP {
            self.list.push((k, kind, now));
        }
    }

    pub fn hold(&mut self, k: Option<K>) {
        self.held = k;
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn tab(&mut self, from: f32, now: f64) {
        self.tab = Some((from, now));
    }

    pub fn tab_at(&self, to: usize, now: f64) -> f32 {
        match self.tab {
            Some((from, start)) => from + (to as f32 - from) * ease_out(progress(start, TAB_MS, now)),
            None => to as f32,
        }
    }

    pub fn look(&self, k: &K, now: f64) -> Look {
        let mut out = Look::default();
        if self.held.as_ref() == Some(k) {
            out.scale = PRESSED;
        }
        let held = self.held.as_ref() == Some(k);
        for (_, kind, start) in self.list.iter().filter(|(x, _, _)| x == k) {
            let q = progress(*start, kind.ms(), now);
            match kind {
                Kind::Press => out.scale *= PRESSED + (1. - PRESSED) * ease_out(q),
                Kind::Arrive => out.scale *= 0.6 + 0.4 * back_out(q),
                Kind::Launch => out.halo = (q < 1.).then(|| (1. + 0.9 * ease_out(q), 0.75 * (1. - q))),
                Kind::Hover | Kind::Select if held => {}
                Kind::Hover => out.hover = ease_out(q),
                Kind::Select => out.select = ease_out(q),
            }
        }
        out
    }

    pub fn tick(&mut self, now: f64) -> bool {
        self.list.retain(|(_, kind, start)| progress(*start, kind.ms(), now) < 1.);
        self.tab = self.tab.filter(|(_, start)| progress(*start, TAB_MS, now) < 1.);
        self.running()
    }

    pub fn moving(&self) -> (bool, impl Iterator<Item = &K>) {
        (self.tab.is_some(), self.list.iter().map(|(k, _, _)| k))
    }

    pub fn running(&self) -> bool {
        !self.list.is_empty() || self.tab.is_some()
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.tab = None;
        self.held = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_zero_and_settle_at_one() {
        for f in [ease_out, back_out] {
            assert!(f(0.).abs() < 1e-6 && (f(1.) - 1.).abs() < 1e-6);
        }
        assert!(ease_out(0.5) > 0.5 && ease_out(2.) == 1. && ease_out(-1.) == 0.);
        assert!((1..10).map(|i| back_out(i as f32 / 10.)).any(|v| v > 1.));
    }

    #[test]
    fn a_pressed_icon_sinks_while_held_then_springs_back() {
        let mut fx: Fx<u8> = Fx::default();
        fx.hold(Some(1));
        assert_eq!((fx.look(&1, 0.).scale, fx.look(&2, 0.).scale), (PRESSED, 1.));
        fx.start(1, Kind::Select, 0.);
        fx.start(1, Kind::Hover, 0.);
        assert_eq!((fx.look(&1, 0.).select, fx.look(&1, 0.).hover), (1., 1.), "a pressed icon shows its highlight at once");
        fx.hold(None);
        fx.start(1, Kind::Press, 100.);
        let s = |t| fx.look(&1, t).scale;
        assert!(s(100.) == PRESSED && s(150.) > PRESSED && s(150.) < 1. && s(240.) == 1.);
        assert!(fx.tick(200.) && !fx.tick(240.));
    }

    #[test]
    fn a_launch_halo_grows_and_fades_out() {
        let mut fx: Fx<u8> = Fx::default();
        fx.start(3, Kind::Launch, 0.);
        let (a, b) = (fx.look(&3, 0.).halo.unwrap(), fx.look(&3, 200.).halo.unwrap());
        assert!(a == (1., 0.75) && b.0 > a.0 && b.1 < a.1);
        assert_eq!(fx.look(&3, 320.).halo, None);
    }

    #[test]
    fn hover_and_selection_fade_in_and_new_files_pop_in() {
        let mut fx: Fx<u8> = Fx::default();
        fx.start(1, Kind::Hover, 0.);
        fx.start(2, Kind::Select, 0.);
        fx.start(4, Kind::Arrive, 0.);
        assert_eq!((fx.look(&1, 0.).hover, fx.look(&2, 0.).select, fx.look(&4, 0.).scale), (0., 0., 0.6));
        assert!(fx.look(&1, 50.).hover > 0.5 && fx.look(&2, 70.).select < 1. && fx.look(&4, 200.).scale > 1.);
        assert!(fx.look(&1, 100.).still() && fx.look(&2, 140.).still() && fx.look(&4, 280.).still());
        assert!(fx.look(&9, 10.).still());
    }

    #[test]
    fn restarting_an_effect_replaces_it_and_the_list_stays_bounded() {
        let mut fx: Fx<usize> = Fx::default();
        fx.start(1, Kind::Hover, 0.);
        fx.start(1, Kind::Hover, 90.);
        assert!(fx.look(&1, 100.).hover < 1. && fx.moving().1.eq([&1]));
        (0..200).for_each(|i| fx.start(i, Kind::Arrive, 0.));
        assert!(fx.list.len() <= CAP);
        fx.clear();
        assert!(!fx.running());
    }

    #[test]
    fn the_tab_mark_glides_to_the_new_tab() {
        let mut fx: Fx<u8> = Fx::default();
        assert_eq!(fx.tab_at(2, 0.), 2.);
        fx.tab(0., 0.);
        let mid = fx.tab_at(2, 60.);
        assert!(mid > 0. && mid < 2. && fx.tab_at(2, 180.) == 2.);
        assert!(fx.tick(100.) && fx.moving().0 && !fx.tick(180.) && !fx.moving().0);
    }

    #[test]
    fn a_second_tab_switch_glides_on_from_where_the_mark_is() {
        let mut fx: Fx<u8> = Fx::default();
        fx.tab(0., 0.);
        let mid = fx.tab_at(2, 40.);
        fx.tab(mid, 40.);
        assert_eq!(fx.tab_at(1, 40.), mid);
        assert_eq!(fx.tab_at(1, 220.), 1.);
    }
}
