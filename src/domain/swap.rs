use super::lasso::Point;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Swap {
    #[default]
    Idle,
    Held(Point),
    Drawn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Play {
    Click,
    Draw(Point),
    Drop,
}

impl Swap {
    pub fn press(&mut self, empty: Option<Point>) -> bool {
        *self = empty.map_or(Self::Idle, Self::Held);
        empty.is_some()
    }

    pub fn moved(&mut self, (x, y): Point, reach: Point) -> Option<Play> {
        let Self::Held(at) = *self else { return None };
        let far = (x - at.0).abs() > reach.0 || (y - at.1).abs() > reach.1;
        far.then(|| {
            *self = Self::Drawn;
            Play::Draw(at)
        })
    }

    pub fn release(&mut self) -> Option<Play> {
        match std::mem::take(self) {
            Self::Idle => None,
            Self::Held(_) => Some(Play::Click),
            Self::Drawn => Some(Play::Drop),
        }
    }

    pub fn idle(self) -> bool {
        self == Self::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_click_stays_one_and_a_box_is_drawn_as_the_left_button_does() {
        let mut s = Swap::default();
        assert!(s.press(Some((100, 100))) && s.moved((103, 97), (4, 4)).is_none());
        assert_eq!((s.release(), s.idle()), (Some(Play::Click), true));
        assert!(s.press(Some((100, 100))));
        assert_eq!((s.moved((100, 105), (4, 4)), s.moved((300, 300), (4, 4))), (Some(Play::Draw((100, 100))), None));
        assert_eq!((s.release(), s.release()), (Some(Play::Drop), None));
    }

    #[test]
    fn what_begins_on_an_icon_or_a_window_is_left_to_windows() {
        let mut s = Swap::default();
        assert!(!s.press(None) && s.moved((900, 900), (4, 4)).is_none() && s.release().is_none());
        assert!(s.press(Some((5, 5))) && !s.press(None) && s.idle(), "a press whose end was never seen");
    }
}
