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
}

impl Motion {
    pub const ICONS: [Motion; 6] = [Motion::Hover, Motion::Press, Motion::Select, Motion::Launch, Motion::Arrive, Motion::Reorder];
    pub const FENCES: [Motion; 4] = [Motion::Roll, Motion::Size, Motion::Fade, Motion::Tabs];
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
    pub fn moves(&self, m: Motion) -> bool {
        !self.still.contains(&m)
    }

    pub fn any_moves(&self) -> bool {
        Motion::all().any(|m| self.moves(m))
    }

    pub fn motion_ms(&self, m: Motion) -> u32 {
        if self.moves(m) { self.roll_ms } else { 0 }
    }

    pub fn toggle_motion(&mut self, m: Motion) {
        match self.moves(m) {
            true => self.still.push(m),
            false => self.still.retain(|x| *x != m),
        }
    }

    pub fn toggle_motions(&mut self) {
        self.still = if self.any_moves() { Motion::all().collect() } else { vec![] };
    }

    pub(super) fn sanitize_motions(&mut self) {
        if self.roll_ms == 0 {
            self.still.extend(Motion::TIMED);
            self.roll_ms = anim::DEFAULT_MS;
        }
        let off = std::mem::take(&mut self.still);
        self.still = Motion::all().filter(|m| off.contains(m)).collect();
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
            c.toggle_motion(m);
            assert_eq!(Motion::all().filter(|x| !c.moves(*x)).collect::<Vec<_>>(), [m]);
            assert_eq!((c.motion_ms(m), Config::default().motion_ms(m)), (0, anim::DEFAULT_MS));
            c.toggle_motion(m);
            assert_eq!(c, Config::default());
        }
    }

    #[test]
    fn one_switch_stops_everything_then_brings_everything_back() {
        let mut c = Config::default();
        c.toggle_motion(Motion::Menus);
        assert!(c.any_moves(), "the switch is on while something still moves");
        c.toggle_motions();
        assert!(!c.any_moves() && c.clone().sanitized().still == c.still, "so a click stops what is left");
        c.toggle_motions();
        assert!(Motion::all().all(|m| c.moves(m)));
    }

    #[test]
    fn the_old_instant_speed_becomes_animations_turned_off() {
        let c = Config::parse(br#"{"roll_ms":0}"#).unwrap().sanitized();
        assert_eq!(c.roll_ms, anim::DEFAULT_MS);
        assert_eq!(Motion::all().filter(|m| !c.moves(*m)).collect::<Vec<_>>(), [Motion::Reorder, Motion::Roll, Motion::Size, Motion::Fade]);
        assert_eq!(c.clone().sanitized(), c);
        let mut back = c;
        back.toggle_motion(Motion::Roll);
        assert_eq!((back.motion_ms(Motion::Roll), back.motion_ms(Motion::Fade)), (anim::DEFAULT_MS, 0));
    }

    #[test]
    fn unknown_or_repeated_animations_are_dropped() {
        let c = Config::parse(br#"{"still":["Menus","Confetti","Press","Menus"]}"#).unwrap().sanitized();
        assert_eq!(c.still, [Motion::Press, Motion::Menus]);
        assert_eq!(Config::parse(b"{}").unwrap().sanitized().still, []);
    }

    #[test]
    fn every_icon_effect_has_its_switch() {
        let kinds = [Kind::Press, Kind::Launch, Kind::Hover, Kind::Select, Kind::Arrive].map(Motion::from);
        assert!(kinds.iter().all(|m| Motion::ICONS.contains(m) && m.follows_windows()));
        assert!(!Motion::Roll.follows_windows() && Motion::Menus.follows_windows() && Motion::Tabs.follows_windows());
    }
}
