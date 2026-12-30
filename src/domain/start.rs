use super::{lasso::Point, screens::Rect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    At(Point),
    In(Rect),
}

impl From<Point> for Place {
    fn from(p: Point) -> Self {
        Place::At(p)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    Icons,
    Folder,
    Note,
    Photos,
    Slides,
    Live,
}

impl Start {
    pub const ALL: [Start; 6] = [Start::Icons, Start::Folder, Start::Note, Start::Photos, Start::Slides, Start::Live];
    pub const MEDIA: [Start; 3] = [Start::Photos, Start::Slides, Start::Live];

    pub fn word(self) -> &'static str {
        match self {
            Start::Icons => "icons",
            Start::Folder => "folder",
            Start::Note => "note",
            Start::Photos => "photos",
            Start::Slides => "slideshow",
            Start::Live => "live",
        }
    }

    pub fn named(word: &str) -> Option<Start> {
        Start::ALL.into_iter().find(|s| s.word() == word)
    }

    pub fn parted(self) -> bool {
        self == Start::MEDIA[0]
    }

    pub fn at(n: usize) -> Option<Start> {
        Start::ALL.get(n).copied()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Nothing,
    Settings,
    Choose,
    Make(Start),
}

impl Ask {
    pub fn read<'a>(args: impl IntoIterator<Item = &'a str>, [new, portal, settings]: [&str; 3]) -> Ask {
        let mut args = args.into_iter().skip_while(|a| ![new, portal, settings].contains(a));
        match (args.next(), args.next()) {
            (None, _) => Ask::Nothing,
            (Some(a), _) if a == settings => Ask::Settings,
            (Some(a), _) if a == portal => Ask::Make(Start::Folder),
            (_, Some("ask")) => Ask::Choose,
            (_, word) => Ask::Make(word.and_then(Start::named).unwrap_or(Start::Icons)),
        }
    }

    pub fn code(self) -> usize {
        match self {
            Ask::Nothing | Ask::Settings => 0,
            Ask::Make(s) => 1 + Start::ALL.iter().position(|x| *x == s).unwrap_or(0),
            Ask::Choose => 1 + Start::ALL.len(),
        }
    }

    pub fn from_code(n: usize) -> Ask {
        match n.checked_sub(1) {
            None => Ask::Settings,
            Some(i) if i == Start::ALL.len() => Ask::Choose,
            Some(i) => Start::at(i).map_or(Ask::Settings, Ask::Make),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Ask {
        Ask::read(line.split(' '), ["--new", "--portal", "--settings"])
    }

    #[test]
    fn a_shortcut_or_a_windows_menu_says_what_to_make() {
        assert_eq!((read("rdi.exe"), read("rdi.exe --relaunch 0")), (Ask::Nothing, Ask::Nothing));
        assert_eq!(read("rdi.exe --settings"), Ask::Settings);
        assert_eq!((read("rdi.exe --new"), read("rdi.exe --portal")), (Ask::Make(Start::Icons), Ask::Make(Start::Folder)), "as in 1.6");
        for s in Start::ALL {
            assert_eq!(read(&format!("rdi.exe --new {}", s.word())), Ask::Make(s));
        }
        assert_eq!(read(r"rdi.exe --new ask C:\Desktop\New"), Ask::Choose);
        assert_eq!(read("rdi.exe --new hologram"), Ask::Make(Start::Icons), "a word of a newer version still makes a fence");
    }

    #[test]
    fn the_running_program_reads_the_same_demand() {
        let all = [Ask::Settings, Ask::Choose].into_iter().chain(Start::ALL.map(Ask::Make));
        for a in all {
            assert_eq!(Ask::from_code(a.code()), a);
        }
        assert_eq!((Ask::from_code(1), Ask::from_code(2)), (Ask::Make(Start::Icons), Ask::Make(Start::Folder)), "sent by 1.6 too");
        assert_eq!(
            (Ask::from_code(99), Ask::from_code(Ask::Nothing.code())),
            (Ask::Settings, Ask::Settings),
            "started twice: the settings"
        );
    }

    #[test]
    fn photos_open_the_second_half_of_the_list() {
        assert_eq!(Start::ALL.into_iter().filter(|s| s.parted()).collect::<Vec<_>>(), [Start::Photos]);
        assert_eq!(Start::ALL[3..], Start::MEDIA);
    }
}
