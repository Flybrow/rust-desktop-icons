use crate::domain::{
    Kind, Sort,
    columns::{Col, Mode},
    grid::Align,
    hotkey::Slot,
    icons::{LabelSize, Spacing},
    media::border::Border,
    motions::Motion,
    press::Click,
    privacy::Reveal,
    short::Entry,
    start::Start,
    theme::Theme,
};

mod keys;

pub use keys::T;

mod table;

use table::S;

const N: usize = 417;

pub const LANGS: [(&str, &str); 25] = [
    ("en", "English"),
    ("zh", "中文"),
    ("hi", "हिन्दी"),
    ("es", "Español"),
    ("fr", "Français"),
    ("ar", "العربية"),
    ("bn", "বাংলা"),
    ("pt", "Português"),
    ("ru", "Русский"),
    ("ur", "اردو"),
    ("id", "Bahasa Indonesia"),
    ("de", "Deutsch"),
    ("ja", "日本語"),
    ("sw", "Kiswahili"),
    ("mr", "मराठी"),
    ("te", "తెలుగు"),
    ("tr", "Türkçe"),
    ("ta", "தமிழ்"),
    ("vi", "Tiếng Việt"),
    ("ko", "한국어"),
    ("it", "Italiano"),
    ("th", "ไทย"),
    ("pl", "Polski"),
    ("uk", "Українська"),
    ("fa", "فارسی"),
];

pub fn slot(s: Slot) -> T {
    match s {
        Slot::Peek => T::PeekKey,
        Slot::Search => T::Search,
        Slot::HideAll => T::HideAllKey,
        Slot::NewFence => T::NewFence,
        Slot::Settings => T::Settings,
    }
}

pub fn kind(k: Kind) -> T {
    match k {
        Kind::Games => T::KGames,
        Kind::Apps => T::KApps,
        Kind::Images => T::KImages,
        Kind::Documents => T::KDocuments,
        Kind::Videos => T::KVideos,
        Kind::Music => T::KMusic,
        Kind::Archives => T::KArchives,
        Kind::Folders => T::KFolders,
        Kind::Other => T::KOther,
    }
}

pub fn align(a: Align) -> T {
    match a {
        Align::Left => T::AlignLeft,
        Align::Center => T::AlignCenter,
        Align::Right => T::AlignRight,
    }
}

pub fn label_size(s: LabelSize) -> T {
    match s {
        LabelSize::Small => T::SizeSmall,
        LabelSize::Normal => T::SizeNormal,
        LabelSize::Large => T::SizeLarge,
    }
}

pub fn spacing(s: Spacing) -> T {
    match s {
        Spacing::Compact => T::SpacingCompact,
        Spacing::Normal => T::SizeNormal,
        Spacing::Wide => T::SpacingWide,
    }
}

pub fn style(glass: bool) -> T {
    if glass { T::StyleGlass } else { T::StyleDefault }
}

pub fn click(c: Click) -> T {
    match c {
        Click::System => T::ClickSystem,
        Click::Double => T::ClickDouble,
        Click::Single => T::ClickSingle,
    }
}

pub fn entry(e: Entry) -> T {
    match e {
        Entry::Open => T::Open,
        Entry::OpenWith => T::OpenWith,
        Entry::Show => T::OpenInMedia,
        Entry::Location => T::OpenLocation,
        Entry::Cut => T::Cut,
        Entry::Copy => T::Copy,
        Entry::Rename => T::Rename,
        Entry::Delete => T::Delete,
        Entry::MoveTo => T::MoveTo,
        Entry::Icon => T::ChangeIcon,
        Entry::Insert => T::Insert,
        Entry::Properties => T::Properties,
    }
}

pub fn theme(t: Theme) -> T {
    match t {
        Theme::Dark => T::ThemeDark,
        Theme::Light => T::ThemeLight,
        Theme::Auto => T::Auto,
    }
}

pub fn reveal(r: Reveal) -> T {
    match r {
        Reveal::Hover => T::RevealHover,
        Reveal::Desktop => T::RevealDesktop,
        Reveal::Never => T::RevealNever,
    }
}

pub fn motion(m: Motion) -> (T, T) {
    match m {
        Motion::Press => (T::MPress, T::DMPress),
        Motion::Launch => (T::MLaunch, T::DMLaunch),
        Motion::Hover => (T::MHover, T::DMHover),
        Motion::Select => (T::MSelect, T::DMSelect),
        Motion::Arrive => (T::MArrive, T::DMArrive),
        Motion::Reorder => (T::MReorder, T::DMReorder),
        Motion::Roll => (T::MRoll, T::DMRoll),
        Motion::Size => (T::MSize, T::DMSize),
        Motion::Tabs => (T::MTabs, T::DMTabs),
        Motion::Fade => (T::MFade, T::DMFade),
        Motion::Menus => (T::MMenus, T::DMMenus),
        Motion::Photos => (T::MediaList, T::DMPhotos),
        Motion::Live => (T::MLive, T::DMLive),
    }
}

pub fn start(s: Start) -> (T, T) {
    match s {
        Start::Icons => (T::StartIcons, T::DStartIcons),
        Start::Folder => (T::StartFolder, T::DStartFolder),
        Start::Note => (T::Note, T::DStartNote),
        Start::Photos => (T::StartPhotos, T::DStartPhotos),
        Start::Slides => (T::StartSlides, T::DStartSlides),
        Start::Live => (T::StartLive, T::DStartLive),
    }
}

pub fn border(b: Border) -> T {
    match b {
        Border::None | Border::Grip => T::None,
        Border::Oak => T::FrameOak,
        Border::Walnut => T::FrameWalnut,
        Border::White => T::FrameWhite,
        Border::Black => T::FrameBlack,
        Border::Glass => T::FrameGlass,
        Border::Mat => T::FrameMat,
        Border::Instant => T::FrameInstant,
    }
}

pub fn mode(m: Mode) -> T {
    match m {
        Mode::Icons => T::ModeIcons,
        Mode::List => T::ModeList,
        Mode::Details => T::ModeDetails,
        Mode::Tiles => T::ModeTiles,
        Mode::Content => T::ModeContent,
    }
}

pub fn column(c: Col) -> T {
    sort(c.sort())
}

pub fn sort(s: Sort) -> T {
    match s {
        Sort::Name => T::SortName,
        Sort::Type => T::SortType,
        Sort::Date => T::SortDate,
        Sort::Size => T::SortSize,
        Sort::Custom => T::SortCustom,
        Sort::Created => T::SortCreated,
    }
}

pub fn get(lang: usize, key: T) -> &'static str {
    S.get(lang).unwrap_or(&S[0])[key as usize]
}

pub fn index(code: &str) -> Option<usize> {
    LANGS.iter().position(|(c, _)| code.eq_ignore_ascii_case(c))
}

pub fn resolve(pref: Option<&str>, system: &str) -> usize {
    pref.and_then(index).or_else(|| index(system.split(['-', '_']).next()?)).unwrap_or(0)
}

pub fn rtl(lang: usize) -> bool {
    matches!(LANGS.get(lang).map(|l| l.0), Some("ar" | "ur" | "fa"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_tables() {
        assert!(S.iter().flatten().all(|s| !s.trim().is_empty()));
        assert_eq!(T::DMLive as usize, N - 1);
    }

    #[test]
    fn translations_keep_placeholders_and_line_breaks() {
        let marks = |s: &str| ["{}", "\n", "\t", "{new}", "{cur}"].map(|m| s.matches(m).count());
        for (lang, row) in S.iter().enumerate() {
            for (k, s) in row.iter().enumerate() {
                assert_eq!(marks(s), marks(S[0][k]), "{} key {k}: {s:?}", LANGS[lang].0);
                assert_eq!(s.trim(), *s, "{} key {k}: {s:?}", LANGS[lang].0);
            }
        }
    }

    #[test]
    fn resolution() {
        assert_eq!(resolve(None, "fr-FR"), 4);
        assert_eq!(resolve(Some("ja"), "fr-FR"), 12);
        assert_eq!(resolve(Some("xx"), "zh_CN"), 1);
        assert_eq!(resolve(None, ""), 0);
        assert!(rtl(5) && !rtl(0));
        assert_eq!(get(4, T::Quit), "Quitter");
    }

    #[test]
    fn unknown_languages_fall_back_to_english() {
        assert_eq!(get(999, T::Recovered), get(0, T::Recovered));
        assert_ne!(get(999, T::Recovered), get(S.len() - 1, T::Recovered));
        assert!(!rtl(999) && rtl(index("fa").unwrap()));
    }
}
