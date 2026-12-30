use super::reg::{exe, reg_class, reg_clear, reg_delete, reg_set, reg_text, reg_write};
use crate::domain::{Kind, media::PICTURES};
use windows::Win32::System::Registry::REG_DWORD;

pub const SHOW_ARG: &str = "--show";
pub(super) const CLASSES: &str = r"Software\Classes";
pub const MEDIA_VERB: &str = "RustDesktopIcons.Media";
pub(super) const OWN: &str = r"Software\RustDesktopIcons";
const TOASTS: &str = r"Software\Microsoft\Windows\CurrentVersion\ApplicationAssociationToasts";
const CHOICES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";
const LISTS: [&str; 2] = ["m3u8", "m3u"];

fn kinds() -> impl Iterator<Item = &'static str> {
    PICTURES.iter().chain(Kind::Videos.exts()).chain(&LISTS).copied()
}

fn verb(of: &str) -> String {
    format!(r"{CLASSES}\{of}\shell\{MEDIA_VERB}")
}

fn typed(ext: &str) -> String {
    verb(&format!(r"SystemFileAssociations\.{ext}"))
}

fn app(exe: &str) -> String {
    let name = exe.rsplit('\\').next().unwrap_or(exe);
    format!(r"{CLASSES}\Applications\{name}")
}

fn chosen(ext: &str) -> bool {
    reg_text(&format!(r"{CHOICES}\.{ext}\UserChoice"), "ProgId").is_some_and(|id| reg_class(&id))
}

fn offered(label: &str, exe: &str, shown: bool) -> bool {
    let run = format!("\"{exe}\" {SHOW_ARG} \"%1\"");
    let put = |key: String| {
        if !shown {
            reg_clear(&key);
            return true;
        }
        let set = [
            reg_set(&key, "MUIVerb", label),
            reg_set(&key, "Icon", &format!("\"{exe}\",0")),
            reg_set(&key, "MultiSelectModel", "Player"),
            reg_set(&format!(r"{key}\command"), "", &run),
        ];
        set.iter().all(|s| *s)
    };
    let mut ok = put(verb("InternetShortcut"));
    ok &= kinds().filter(|e| !put(typed(e))).count() == 0;
    if !crate::win::windows_11() {
        return ok;
    }
    let app = app(exe);
    ok &= reg_set(&app, "FriendlyAppName", "Rust Desktop Icons") && reg_set(&format!(r"{app}\shell\open\command"), "", &run);
    let own = format!(r"{CLASSES}\{MEDIA_VERB}");
    ok &= reg_set(&own, "", label) && reg_set(&format!(r"{own}\shell\open\command"), "", &run);
    ok &= reg_set(&format!(r"{own}\DefaultIcon"), "", &format!("\"{exe}\",0"));
    ok &= kinds().filter(|e| !reg_set(&format!(r"{app}\SupportedTypes"), &format!(".{e}"), "")).count() == 0;
    kinds().filter(|e| chosen(e)).fold(ok, |ok, e| {
        let quiet = reg_write(TOASTS, &format!("{MEDIA_VERB}_.{e}"), REG_DWORD, &0u32.to_le_bytes());
        reg_set(&format!(r"{CLASSES}\.{e}\OpenWithProgids"), MEDIA_VERB, "") && quiet && ok
    })
}

pub fn offer(label: &str, shown: bool) -> bool {
    let Some(exe) = exe() else { return false };
    let mark = format!("{label}|{exe}|{}|{shown}", env!("CARGO_PKG_VERSION"));
    if reg_text(OWN, "MediaMenu").as_deref() == Some(&mark) {
        return true;
    }
    offered(label, &exe, shown) && reg_set(OWN, "MediaMenu", &mark)
}

pub fn withdraw() {
    if cfg!(debug_assertions) {
        return;
    }
    let keys = [verb("InternetShortcut"), format!(r"{CLASSES}\{MEDIA_VERB}")];
    keys.into_iter().chain(kinds().map(typed)).chain(exe().map(|e| app(&e))).for_each(|k| _ = reg_clear(&k));
    for e in kinds() {
        reg_delete(&format!(r"{CLASSES}\.{e}\OpenWithProgids"), MEDIA_VERB);
        reg_delete(TOASTS, &format!("{MEDIA_VERB}_.{e}"));
    }
    reg_delete(OWN, "MediaMenu");
    super::desk_menu::withdraw_new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_file_gets_one_entry() {
        let all: Vec<&str> = kinds().collect();
        let set: std::collections::HashSet<&&str> = all.iter().collect();
        assert!(set.len() == all.len() && all.len() > 30 && all.iter().all(|e| e.bytes().all(|b| b.is_ascii_alphanumeric())));
        assert!(all.contains(&"jpg") && all.contains(&"mkv") && all.contains(&"m3u8"));
        assert_eq!(typed("jpg"), r"Software\Classes\SystemFileAssociations\.jpg\shell\RustDesktopIcons.Media");
        assert_eq!(app(r"C:\Apps\Rust Desktop Icons\rust-desktop-icons.exe"), r"Software\Classes\Applications\rust-desktop-icons.exe");
    }
}
