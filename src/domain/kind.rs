use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Games,
    Apps,
    Images,
    Documents,
    Videos,
    Music,
    Archives,
    Folders,
    Other,
}

pub fn thumbable(ext: &str) -> bool {
    Kind::Images.exts().iter().chain(Kind::Videos.exts()).chain(&["pdf"]).any(|e| e.eq_ignore_ascii_case(ext))
}

impl Kind {
    pub const ALL: [Kind; 9] =
        [Kind::Games, Kind::Apps, Kind::Images, Kind::Documents, Kind::Videos, Kind::Music, Kind::Archives, Kind::Folders, Kind::Other];

    pub fn has(self, ext: &str) -> bool {
        self.exts().contains(&ext)
    }

    pub fn exts(self) -> &'static [&'static str] {
        match self {
            Kind::Apps => &[
                "exe",
                "lnk",
                "url",
                "appref-ms",
                "bat",
                "cmd",
                "msi",
                "website",
                "msix",
                "msixbundle",
                "appx",
                "appxbundle",
                "ps1",
                "vbs",
                "jar",
                "com",
                "scr",
                "reg",
            ],
            Kind::Images => &[
                "png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "svg", "ico", "tif", "tiff", "heic", "heif", "avif", "jxl", "raw",
                "dng", "cr2", "cr3", "nef", "arw", "orf", "rw2", "raf", "psd", "xcf", "kra", "ai", "eps", "emf", "wmf",
            ],
            Kind::Documents => &[
                "pdf", "doc", "docx", "docm", "dotx", "odt", "rtf", "txt", "md", "log", "xls", "xlsx", "xlsm", "xlsb", "xltx", "ods",
                "csv", "ppt", "pptx", "pptm", "pps", "ppsx", "odp", "odg", "one", "pages", "numbers", "wps", "wpd", "xps", "oxps", "epub",
                "mobi", "azw3", "djvu", "fb2", "cbz", "cbr", "tex", "json", "xml", "yaml", "yml", "html", "htm", "eml", "msg", "vcf",
                "ics",
            ],
            Kind::Videos => &[
                "mp4", "mkv", "avi", "mov", "wmv", "webm", "flv", "f4v", "m4v", "mpg", "mpeg", "m2ts", "mts", "3gp", "ogv", "vob", "rmvb",
                "divx", "asf",
            ],
            Kind::Music => &[
                "mp3", "wav", "flac", "aac", "ogg", "m4a", "m4b", "wma", "opus", "mid", "midi", "aif", "aiff", "alac", "ape", "wv", "mka",
                "amr", "dsf", "weba",
            ],
            Kind::Archives => &[
                "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "zst", "lz", "lzma", "lzh", "arj", "z", "iso", "img",
                "dmg", "vhd", "vhdx", "wim", "cab",
            ],
            Kind::Folders | Kind::Games | Kind::Other => &[],
        }
    }

    pub fn of(ext: Option<&str>, dir: bool) -> Option<Kind> {
        if dir {
            return Some(Kind::Folders);
        }
        let ext = ext?.to_ascii_lowercase();
        Kind::ALL.into_iter().find(|k| k.exts().contains(&ext.as_str()))
    }
}

const GAME_MARKERS: [&str; 26] = [
    "steam://",
    r"\steamapps\common\",
    "com.epicgames.launcher://",
    r"\epic games\",
    r"\riot games\",
    "uplay://",
    r"\ubisoft game launcher\games\",
    "battlenet://",
    r"\battle.net\",
    "goggalaxy://",
    r"\gog galaxy\games\",
    r"\gog games\",
    "origin2://",
    r"\ea games\",
    r"\xboxgames\",
    r"\rockstar games\",
    r"\minecraft launcher\",
    "link2ea://",
    "amazon-games://",
    "itch://",
    r"\itch\apps\",
    "playnite://",
    "heroic://",
    "/command=rungame",
    r"\games\",
    r"\jeux\",
];

pub fn is_game(target: &str) -> bool {
    let t = target.to_lowercase();
    GAME_MARKERS.iter().any(|m| t.contains(m))
}

fn plain(p: &str) -> String {
    p.trim().trim_matches('"').replace('/', "\\").to_lowercase()
}

fn folder(p: &str) -> Option<&str> {
    p.rsplit_once('\\').map(|(d, _)| d)
}

pub fn known(exe: &str, games: &[String]) -> bool {
    let exe = plain(exe);
    let shared = |d: &str| {
        let parts: Vec<&str> = d.split('\\').collect();
        let cloud = parts.get(3).is_some_and(|p| p.starts_with("onedrive"));
        parts.len() < 3 || parts[1] == "windows" || parts[1] == "users" && parts.len() <= if cloud { 5 } else { 4 }
    };
    let dir = folder(&exe).filter(|d| !shared(d));
    games.iter().map(|g| plain(g)).any(|g| {
        let at = folder(&g);
        g == exe || dir.is_some_and(|d| at == Some(d) || at.and_then(folder) == Some(d))
    })
}

pub fn candidates(ext: Option<&str>, dir: bool, game: bool, via: Option<Kind>) -> Vec<Kind> {
    let game = game && via.is_none_or(|v| v == Kind::Apps);
    let mut out: Vec<Kind> = [game.then_some(Kind::Games), via, Kind::of(ext, dir)].into_iter().flatten().collect();
    out.dedup();
    out
}

pub fn document(ext: Option<&str>, dir: bool) -> bool {
    !dir && Kind::of(ext, false) != Some(Kind::Apps)
}

pub fn ignored(name: &str, hidden: bool, own: &str) -> bool {
    let lower = name.to_lowercase();
    hidden || lower == "desktop.ini" || lower == own.to_lowercase() || transient(lower.rsplit_once('.').map(|(_, e)| e))
}

pub fn transient(ext: Option<&str>) -> bool {
    ext.is_some_and(|e| ["crdownload", "part", "partial", "tmp", "download", "opdownload"].iter().any(|t| e.eq_ignore_ascii_case(t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games() {
        assert!(is_game("steam://rungameid/252950"));
        assert!(is_game(r"D:\SteamLibrary\steamapps\common\Wreckfest\Wreckfest.exe"));
        assert!(is_game(r"C:\Program Files\Epic Games\Fortnite\Fortnite.exe"));
        assert!(is_game("com.epicgames.launcher://apps/Sugar?action=launch"));
        assert!(!is_game(r"C:\Program Files\Mozilla Firefox\firefox.exe"));
        assert_eq!(
            (candidates(Some("url"), false, true, None), candidates(Some("lnk"), false, false, Some(Kind::Apps))),
            (vec![Kind::Games, Kind::Apps], vec![Kind::Apps])
        );
        assert_eq!(Kind::of(Some("exe"), false), Some(Kind::Apps));
    }

    #[test]
    fn other_stores_and_game_folders() {
        assert!(is_game("link2ea://launchgame/Origin.OFR.50.0001?platform=steam") && is_game("amazon-games://play/amzn1.adg"));
        assert!(is_game(r"C:\Program Files (x86)\GOG Galaxy\GalaxyClient.exe /command=runGame /gameId=1207658924"));
        assert!(is_game(r"C:\Games\LeafyCorner\LeafyCorner.exe") && is_game(r"D:\Jeux\Celeste\Celeste.exe"));
        assert!(is_game("playnite://playnite/start/1") && is_game(r"C:\Users\me\AppData\Roaming\itch\apps\x\x.exe"));
        assert!(!is_game(r"C:\Users\me\Documents\My Games\notes.txt") && !is_game(r"C:\Program Files\Microsoft Games\x.exe"));
    }

    #[test]
    fn a_game_run_from_a_shared_folder_does_not_make_its_neighbors_games() {
        let games = [r"C:\Users\Me\Downloads\Celeste\Celeste.exe", r"C:\Users\Me\Desktop\demo.exe"].map(String::from);
        assert!(known(r"C:\Users\Me\Downloads\Celeste\Launcher.exe", &games));
        assert!(!known(r"C:\Users\Me\Downloads\rufus.exe", &games), "Downloads is the folder of everything");
        assert!(!known(r"C:\Users\Me\Desktop\tool.exe", &games) && known(r"C:\Users\Me\Desktop\demo.exe", &games));
        assert!(!known(r"C:\Users\Me\setup.exe", &games) && !known(r"C:\Windows\notepad.exe", &[r"C:\Windows\solitaire.exe".into()]));
    }

    #[test]
    fn a_desktop_synced_by_onedrive_is_a_shared_folder_too() {
        let games = [r"C:\Users\Me\OneDrive\Desktop\demo.exe", r"C:\Users\Me\OneDrive - Work\Bureau\Celeste\Celeste.exe"].map(String::from);
        assert!(!known(r"C:\Users\Me\OneDrive\Desktop\tool.exe", &games) && known(r"C:\Users\Me\OneDrive\Desktop\demo.exe", &games));
        assert!(!known(r"C:\Users\Me\OneDrive - Work\Bureau\tool.exe", &games));
        assert!(known(r"C:\Users\Me\OneDrive - Work\Bureau\Celeste\Launcher.exe", &games));
    }

    #[test]
    fn a_program_dropped_on_a_program_is_never_its_document() {
        assert!(["txt", "docx", "png", "unknown"].iter().all(|e| document(Some(e), false)) && document(None, false));
        assert!(!["exe", "LNK", "url", "cmd", "msi"].iter().any(|e| document(Some(e), false)));
        assert!(!document(None, true) && !document(Some("txt"), true), "a folder goes into the fence");
    }

    #[test]
    fn games_windows_already_knows() {
        let games = [r"C:\Games\SSS 2037\game.exe", r"C:\Program Files (x86)\Papaya Play\BlackShot\BlackShot\System\blackshot.exe"]
            .map(String::from);
        assert!(known(r"c:/games/sss 2037/game.exe", &games) && known(r"C:\Games\SSS 2037\launcher.exe", &games));
        assert!(known(r"C:\Program Files (x86)\Papaya Play\BlackShot\BlackShot\Patcher.exe", &games));
        assert!(!known(r"C:\Program Files (x86)\Papaya Play\Launcher.exe", &games), "two levels up is a launcher");
        let rooted = [r"C:\Games\x.exe".to_string(), r"C:\Tools\Pad\bin\pad.exe".to_string()];
        assert!(known(r"C:\Games\x.exe", &rooted) && !known(r"C:\Games\y.exe", &rooted) && !known(r"C:\Tools\other.exe", &rooted));
        assert!(!known("", &games) && !known(r"C:\Games\SSS 2037\game.exe", &[]));
        let system = [r"C:\Windows\System32\GameBarPresenceWriter.exe".to_string()];
        assert!(!known(r"C:\Windows\System32\notepad.exe", &system) && known(r"c:\windows\system32\gamebarpresencewriter.exe", &system));
    }

    #[test]
    fn kinds() {
        assert_eq!(Kind::of(Some("PNG"), false), Some(Kind::Images));
        assert_eq!(Kind::of(Some("lnk"), false), Some(Kind::Apps));
        assert_eq!(Kind::of(Some("docx"), false), Some(Kind::Documents));
        assert_eq!(Kind::of(None, true), Some(Kind::Folders));
        assert_eq!(Kind::of(Some("xyz"), false), None);
        assert_eq!(Kind::of(None, false), None);
        let of = |e| Kind::of(Some(e), false);
        let found = ["jfif", "CR3", "m2ts", "flac", "vhdx", "msix", "xlsm"].map(of);
        let (i, v, m, a, x, d) = (Kind::Images, Kind::Videos, Kind::Music, Kind::Archives, Kind::Apps, Kind::Documents);
        assert_eq!(found, [i, i, v, m, a, x, d].map(Some));
        assert_eq!((of("ts"), of("key")), (None, None), "TypeScript sources and key files are not videos or slides");
        assert_eq!(candidates(Some("lnk"), false, false, Some(Kind::Documents)), vec![Kind::Documents, Kind::Apps]);
        assert_eq!(
            candidates(Some("lnk"), false, true, Some(Kind::Folders)),
            vec![Kind::Folders, Kind::Apps],
            "a folder in Games is not a game"
        );
        assert_eq!(candidates(Some("lnk"), false, true, Some(Kind::Documents)), vec![Kind::Documents, Kind::Apps], "nor is a guide.pdf");
        assert_eq!(candidates(Some("lnk"), false, true, Some(Kind::Apps)), vec![Kind::Games, Kind::Apps]);
        assert!(thumbable("JPG") && thumbable("mp4") && thumbable("pdf") && !thumbable("docx") && !thumbable("exe"));
        assert!(transient(Some("CRDOWNLOAD")) && !transient(Some("zip")) && !transient(None));
        let own = "Rust Desktop Icons.lnk";
        assert!(ignored("Desktop.ini", false, own) && ignored("rust desktop icons.LNK", false, own) && ignored("a.part", false, own));
        assert!(ignored("photo.jpg", true, own) && !ignored("photo.jpg", false, own) && !ignored("README", false, own));
    }
}
