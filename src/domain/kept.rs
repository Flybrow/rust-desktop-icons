#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kept {
    last: isize,
    program: isize,
}

#[derive(Clone, Copy)]
pub enum Front {
    Ours(isize),
    Program(isize),
    Desktop,
}

impl Kept {
    pub const fn by(last: isize) -> Self {
        Kept { last, program: 0 }
    }

    pub fn passed(self, to: Front, shown: impl Fn(isize) -> bool) -> (Self, Option<isize>) {
        match to {
            Front::Ours(last) => (Kept::by(last), None),
            Front::Program(program) => (Kept { program, ..self }, None),
            Front::Desktop => {
                let closed = self.program != 0 && !shown(self.program);
                (Kept::by(0), Some(self.last).filter(|h| closed && shown(*h)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Front::*, *};

    const FENCE: isize = 1;
    const PLAYER: isize = 2;
    const MAIL: isize = 3;
    const TASKBAR: Front = Program(4);
    const NOTE: isize = 5;

    fn back(steps: &[Front], gone: &[isize]) -> Option<isize> {
        let (mut kept, mut to) = (Kept::by(0), None);
        for s in [Ours(FENCE)].iter().chain(steps) {
            (kept, to) = kept.passed(*s, |h| h != 0 && !gone.contains(&h));
        }
        to
    }

    #[test]
    fn a_program_that_closes_gives_the_keyboard_back_to_the_fence_it_was_opened_from() {
        assert_eq!(back(&[Program(PLAYER), Desktop], &[PLAYER]), Some(FENCE));
        assert_eq!(back(&[Program(MAIL), Program(PLAYER), Desktop], &[PLAYER]), Some(FENCE), "the last one in front counts");
        assert_eq!(back(&[Program(PLAYER), Desktop, Desktop], &[PLAYER]), None, "given back once");
        assert_eq!(back(&[Ours(NOTE), Program(PLAYER), Desktop], &[PLAYER]), Some(NOTE), "the last fence used gets it");
    }

    #[test]
    fn the_desktop_keeps_the_keyboard_it_was_given() {
        assert_eq!(back(&[Program(PLAYER), Desktop], &[]), None, "a click on the desktop or Win+D: the program is still there");
        assert_eq!(back(&[Program(PLAYER), Desktop, Program(MAIL), Desktop], &[MAIL]), None, "the desktop was used since the fence");
        assert_eq!(back(&[Program(PLAYER), Ours(FENCE), Desktop], &[PLAYER]), None, "it closed while the fence had the keyboard again");
        assert_eq!(back(&[Program(PLAYER), Desktop], &[PLAYER, FENCE]), None, "a hidden fence gets nothing");
        assert_eq!(back(&[Program(PLAYER), TASKBAR, Desktop], &[PLAYER]), None, "closed from the taskbar, then a click on the desktop");
    }
}
