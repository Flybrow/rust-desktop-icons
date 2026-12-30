use super::{anim, config::Config, motion::Kind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    Press,
    Launch,
    Hover,
    Select,
    Arrive,
    Reorder,
    Roll,
    Size,
    Tabs,
    Fade,
    Menus,
    Photos,
    Live,
}

impl Motion {
    pub const ICONS: [Motion; 6] = [Motion::Hover, Motion::Press, Motion::Select, Motion::Launch, Motion::Arrive, Motion::Reorder];
    pub const FENCES: [Motion; 6] = [Motion::Roll, Motion::Size, Motion::Fade, Motion::Tabs, Motion::Photos, Motion::Live];
    const TIMED: [Motion; 4] = [Motion::Roll, Motion::Size, Motion::Fade, Motion::Reorder];

    pub fn all() -> impl Iterator<Item = Motion> {
        Self::ICONS.into_iter().chain(Self::FENCES).chain([Motion::Menus])
    }

    pub fn mark(self) -> &'static str {
        match self {
            Motion::Press => "fx.press",
            Motion::Launch => "fx.launch",
            Motion::Hover => "fx.hover",
            Motion::Select => "fx.select",
            Motion::Arrive => "fx.arrive",
            Motion::Reorder => "fx.reorder",
            Motion::Tabs => "fx.tabs",
            Motion::Photos => "fx.photos",
            Motion::Live => "fx.live",
            Motion::Roll | Motion::Size | Motion::Fade | Motion::Menus => "fx",
        }
    }

    pub fn follows_windows(self) -> bool {
        !matches!(self, Motion::Roll | Motion::Size | Motion::Fade)
    }
}

impl From<Kind> for Motion {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Press => Motion::Press,
            Kind::Launch => Motion::Launch,
            Kind::Hover => Motion::Hover,
            Kind::Select => Motion::Select,
            Kind::Arrive => Motion::Arrive,
        }
    }
}

impl Config {
    pub fn moves(&self, m: Motion, windows: bool) -> bool {
        !self.still.contains(&m) && (windows || !m.follows_windows() || self.lively.contains(&m))
    }

    pub fn all_move(&self, windows: bool) -> bool {
        Motion::all().all(|m| self.moves(m, windows))
    }

    pub fn motion_ms(&self, m: Motion) -> u32 {
        if self.still.contains(&m) { 0 } else { self.roll_ms }
    }

    fn set_motion(&mut self, m: Motion, on: bool, windows: bool) {
        self.still.retain(|x| *x != m);
        self.lively.retain(|x| *x != m);
        if !on {
            self.still.push(m);
        } else if !windows && m.follows_windows() {
            self.lively.push(m);
        }
    }

    pub fn toggle_motion(&mut self, m: Motion, windows: bool) {
        self.set_motion(m, !self.moves(m, windows), windows);
    }

    pub fn toggle_motions(&mut self, windows: bool) {
        let on = !self.all_move(windows);
        Motion::all().for_each(|m| self.set_motion(m, on, windows));
    }

    pub(super) fn sanitize_motions(&mut self) {
        if self.roll_ms == 0 {
            self.still.extend(Motion::TIMED);
            self.roll_ms = anim::DEFAULT_MS;
        }
        let (off, on) = (std::mem::take(&mut self.still), std::mem::take(&mut self.lively));
        self.still = Motion::all().filter(|m| off.contains(m)).collect();
        self.lively = Motion::all().filter(|m| m.follows_windows() && on.contains(m) && !off.contains(m)).collect();
        self.roll_ms = *anim::SPEEDS.iter().min_by_key(|s| s.abs_diff(self.roll_ms)).unwrap_or(&anim::DEFAULT_MS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_animation_is_turned_off_alone_and_back_on() {
        for m in Motion::all() {
            let mut c = Config::default();
            c.toggle_motion(m, true);
            assert_eq!(Motion::all().filter(|x| !c.moves(*x, true)).collect::<Vec<_>>(), [m]);
            assert_eq!((c.motion_ms(m), Config::default().motion_ms(m)), (0, anim::DEFAULT_MS));
            c.toggle_motion(m, true);
            assert_eq!(c, Config::default());
        }
    }

    #[test]
    fn one_switch_stops_everything_then_brings_everything_back() {
        let mut c = Config::default();
        assert!(c.all_move(true));
        c.toggle_motions(true);
        assert!(!Motion::all().any(|m| c.moves(m, true)) && c.clone().sanitized().still == c.still);
        c.toggle_motion(Motion::Menus, true);
        assert!(!c.all_move(true), "the switch is on once everything moves");
        c.toggle_motions(true);
        assert_eq!(c, Config::default());
    }

    #[test]
    fn what_is_turned_on_here_plays_even_when_windows_has_its_animations_off() {
        let mut c = Config::default();
        let moving = |c: &Config, windows| Motion::all().filter(|m| c.moves(*m, windows)).collect::<Vec<_>>();
        assert_eq!(
            moving(&c, false),
            [Motion::Roll, Motion::Size, Motion::Fade],
            "the others follow Windows until the user says otherwise"
        );
        c.toggle_motion(Motion::Hover, false);
        assert_eq!(moving(&c, false), [Motion::Hover, Motion::Roll, Motion::Size, Motion::Fade]);
        assert!(c.all_move(true) && c.clone().sanitized() == c && !c.all_move(false));
        c.toggle_motions(false);
        assert!(c.all_move(false) && c.clone().sanitized() == c);
        c.toggle_motion(Motion::Hover, false);
        assert!(!c.moves(Motion::Hover, false) && !c.moves(Motion::Hover, true));
        c.toggle_motion(Motion::Hover, true);
        assert!(c.moves(Motion::Hover, true) && !c.moves(Motion::Hover, false), "turned on while Windows moves: it follows Windows again");
        c.toggle_motions(false);
        c.toggle_motions(false);
        assert!(moving(&c, true).is_empty() && c.lively.is_empty());
    }

    #[test]
    fn the_old_instant_speed_becomes_animations_turned_off() {
        let c = Config::parse(br#"{"roll_ms":0}"#).unwrap().sanitized();
        assert_eq!(c.roll_ms, anim::DEFAULT_MS);
        assert_eq!(c.still, [Motion::Reorder, Motion::Roll, Motion::Size, Motion::Fade]);
        assert_eq!(c.clone().sanitized(), c);
        let mut back = c;
        back.toggle_motion(Motion::Roll, true);
        assert_eq!((back.motion_ms(Motion::Roll), back.motion_ms(Motion::Fade)), (anim::DEFAULT_MS, 0));
    }

    #[test]
    fn unknown_or_repeated_animations_are_dropped() {
        let c = Config::parse(br#"{"still":["Menus","Confetti","Press","Menus"]}"#).unwrap().sanitized();
        assert_eq!(c.still, [Motion::Press, Motion::Menus]);
        assert_eq!(Config::parse(b"{}").unwrap().sanitized().still, []);
        let c = Config::parse(br#"{"still":["Press"],"lively":["Roll","Tabs","Press","Confetti","Tabs"]}"#).unwrap().sanitized();
        assert_eq!((c.still, c.lively), (vec![Motion::Press], vec![Motion::Tabs]));
    }

    #[test]
    fn every_icon_effect_has_its_switch() {
        let kinds = [Kind::Press, Kind::Launch, Kind::Hover, Kind::Select, Kind::Arrive].map(Motion::from);
        assert!(kinds.iter().all(|m| Motion::ICONS.contains(m) && m.follows_windows()));
        assert!(!Motion::Roll.follows_windows() && Motion::Menus.follows_windows() && Motion::Tabs.follows_windows());
    }
}
