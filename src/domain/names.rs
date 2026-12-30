use super::codes::hex;
use sha2::{Digest, Sha256};

pub fn brief(text: &str) -> String {
    hex(&Sha256::digest(text.to_lowercase())[..8])
}

pub fn is_brief(name: &str) -> bool {
    name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn file_safe(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).collect()
}

pub fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| ('1'..='9').contains(&c))
}

pub fn titled(title: &str, fallback: &str) -> String {
    let name = file_safe(title);
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() || reserved(name) { fallback.into() } else { name.into() }
}

pub fn network(path: &str) -> bool {
    let path = path.replace('/', "\\");
    let Some(rest) = path.strip_prefix(r"\\").or_else(|| path.strip_prefix(r"\?").filter(|p| p.starts_with(r"?\"))) else { return false };
    let device = rest.strip_prefix(r"?\").or_else(|| rest.strip_prefix(r".\"));
    device.is_none_or(|d| d.as_bytes().get(1) != Some(&b':'))
}

pub fn same_root(a: &std::path::Path, b: &std::path::Path) -> bool {
    let root = |p: &std::path::Path| match p.components().next() {
        Some(std::path::Component::Prefix(x)) => x.as_os_str().to_string_lossy().replace('/', "\\").to_lowercase(),
        _ => String::new(),
    };
    root(a) == root(b)
}

pub fn renamed(file: &str, shown: &str, input: &str) -> Option<String> {
    let input = file_safe(input.trim());
    let input = input.trim_end_matches(['.', ' ']);
    if input.is_empty() {
        return None;
    }
    let hidden = file.rsplit_once('.').filter(|_| file != shown).map(|(_, e)| e);
    let name = match hidden {
        Some(ext) if !input.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) => format!("{input}.{ext}"),
        _ => input.to_string(),
    };
    (name != file).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renaming() {
        assert_eq!(renamed("Jeu.lnk", "Jeu", "Super jeu").as_deref(), Some("Super jeu.lnk"));
        assert_eq!(renamed("Jeu.lnk", "Jeu", "Super.lnk").as_deref(), Some("Super.lnk"));
        assert_eq!(renamed("notes.txt", "notes.txt", "todo.md").as_deref(), Some("todo.md"));
        assert_eq!(renamed("a.txt", "a.txt", "  a.txt "), None);
        assert_eq!(renamed("a.txt", "a.txt", "b/c:d?.txt ").as_deref(), Some("bcd.txt"));
        assert_eq!(renamed("a.txt", "a.txt", "   "), None);
        assert_eq!(renamed("Dossier", "Dossier", "Projets").as_deref(), Some("Projets"));
    }

    #[test]
    fn two_folders_share_a_root_only_on_the_same_drive_or_share() {
        let same = |a: &str, b: &str| same_root(a.as_ref(), b.as_ref());
        assert!(same(r"C:\Users\a\Desktop", r"c:\x") && same(r"\\nas\home\a", "//NAS/home/b"));
        assert!(!same(r"C:\x", r"D:\Desktop") && !same(r"C:\x", r"\\nas\home\Desktop") && !same(r"\\nas\a\x", r"\\nas\b\x"));
    }

    #[test]
    fn a_path_on_a_server_is_known_by_its_form() {
        let remote = [
            r"\\nas\share",
            "//nas/share",
            r"/\nas\x",
            r"\\?\UNC\nas\x",
            r"\\.\UNC\nas\x",
            r"\\?\GLOBALROOT\Device\Mup\nas\x",
            r"\??\UNC\nas\x",
        ];
        assert!(remote.iter().all(|p| network(p)));
        assert!([r"C:\a", r"\\?\C:\a", r"\??\C:\a", r"\\.\c:\a", r"\a", "", "a//b"].iter().all(|p| !network(p)));
    }

    #[test]
    fn windows_device_names_are_reserved() {
        assert!(["con", "NUL.txt", "Com1", "lpt9.log", "aux .md", "prn"].iter().all(|n| reserved(n)));
        assert!(["console", "com0", "com10", "nul2.txt", "Contrat.pdf", "LPT", ""].iter().all(|n| !reserved(n)));
    }
}
