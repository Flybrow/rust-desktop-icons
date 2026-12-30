use crate::{
    domain::{Config, names, note::Doc},
    i18n::{self, T},
    report,
    shell::{self, hide::Desk},
    store,
    win::msgbox,
};
use std::path::{Path, PathBuf};
use windows::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK},
};

pub fn run() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    shell::set_autostart(false);
    shell::withdraw();
    crate::visibility::recover();
    let (cfg, damaged) = store::load();
    crate::app::desk_icons::restore_all(&cfg);
    if cfg.desk_flags.is_some() {
        match Desk::open() {
            Some(d) => {
                d.sync(&[], None, &[]);
                cfg.desk_flags.iter().for_each(|f| d.set_flags(*f));
            }
            None => report::log("uninstall: cannot reach the desktop view to show hidden icons"),
        }
    }
    let (fences, desk) = (store::root().join("fences"), shell::desktop());
    store::drop_parts(&store::tab_dirs().unwrap_or_default());
    let (mut errors, mut back) = (vec![], vec![]);
    match (store::tab_dirs(), desk.as_ref()) {
        (Err(e), _) => errors.push(format!("{} ({e})", fences.display())),
        (Ok(dirs), _) if dirs.is_empty() => {}
        (Ok(dirs), Some(desk)) => dirs.iter().map(|d| store::evacuate(d, desk)).for_each(|(moved, e)| {
            back.extend(moved.into_iter().map(|m| m.1));
            errors.extend(e);
        }),
        (Ok(_), None) => errors.push(fences.display().to_string()),
    }
    if let Ok(exe) = std::env::current_exe() {
        drop_own_links(&back, &exe);
    }
    if errors.is_empty() {
        errors.extend(left(&store::tab_dirs().unwrap_or_default()));
    }
    errors.extend(save_notes(&cfg, desk.as_deref()));
    errors.extend(unread(damaged, store::set_aside()));
    if errors.is_empty() {
        return store::remove_app_files();
    }
    let lang = i18n::resolve(cfg.lang.as_deref(), shell::locale());
    let text = i18n::get(lang, T::ErrDelete).replace("{}", &errors.iter().take(10).cloned().collect::<Vec<_>>().join("\n"));
    report::log(&text);
    msgbox(None, &text, MB_OK | MB_ICONWARNING, i18n::rtl(lang));
}

fn unread(d: Option<store::Damage>, aside: Vec<PathBuf>) -> Vec<String> {
    let held = d.and_then(|d| if let store::Damage::Held(p) = d { Some(p) } else { None });
    aside.into_iter().chain(held).map(|p| p.display().to_string()).collect()
}

fn save_notes(cfg: &Config, desk: Option<&Path>) -> Vec<String> {
    let notes = cfg.fences.iter().flat_map(|f| &f.tabs).filter_map(|t| Some((t, Doc::parse(t.note.as_ref()?))));
    let save = |(t, d): (&crate::domain::Tab, Doc)| {
        let name = format!("{}.txt", names::titled(&t.title, "Note"));
        let write = |p: &Path| std::io::Write::write_all(&mut std::fs::File::create_new(p)?, d.exported().as_bytes());
        let saved = desk.ok_or(std::io::ErrorKind::NotFound.into()).and_then(|d| store::put_new(d, name.as_ref(), write));
        saved.err().map(|e| format!("{name} ({e})"))
    };
    notes.filter(|(_, d)| !d.is_empty()).filter_map(save).collect()
}

fn drop_own_links(files: &[PathBuf], exe: &Path) {
    let ours = |p: &&PathBuf| shell::link_info(p).and_then(|(_, t)| t).is_some_and(|t| shell::same_path(Path::new(&t), exe));
    files.iter().filter(ours).for_each(|p| _ = std::fs::remove_file(p));
}

fn left(dirs: &[PathBuf]) -> Vec<String> {
    let empty = |d: &PathBuf| std::fs::read_dir(d).is_ok_and(|mut e| e.next().is_none());
    dirs.iter().filter(|d| !empty(d)).map(|d| d.display().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rdi-uninstall-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn notes_are_left_on_the_desktop_as_text_files() {
        let d = tmp("notes");
        let tab = |id, title: &str, text: &str| crate::domain::Tab { note: Some(text.into()), ..crate::domain::Tab::note(id, title) };
        let mut f = crate::domain::Fence::new(1, "Files", (0, 0, 300, 200), Default::default());
        f.tabs.extend([
            tab(2, "To do: home", "# List\n- **milk**\n[x] rent"),
            tab(3, "Empty", ""),
            tab(4, "to do home", "b"),
            tab(5, "NUL", "c"),
        ]);
        let cfg = Config { fences: vec![f], ..Config::default() };
        assert!(save_notes(&cfg, Some(&d)).is_empty());
        let mut names: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|e| store::name(&e.path())).collect();
        names.sort();
        assert_eq!(names, ["Note.txt", "To do home.txt", "to do home (2).txt"]);
        assert_eq!(fs::read_to_string(d.join("To do home.txt")).unwrap(), "List\r\n- milk\r\n[x] rent");
        assert_eq!(save_notes(&cfg, Some(&d.join("missing"))).len(), 3, "a note that cannot be saved keeps the data folder");
        assert_eq!(save_notes(&cfg, None).len(), 3, "nor is it written elsewhere when the Desktop is out of reach");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_settings_file_nobody_could_read_is_not_deleted() {
        let bad = PathBuf::from("config.json.bad-1");
        assert_eq!(unread(None, vec![bad.clone()]), ["config.json.bad-1"], "even set aside long ago, it may hold notes");
        assert_eq!(unread(Some(store::Damage::SetAside(bad.clone())), vec![bad]).len(), 1);
        assert_eq!(unread(Some(store::Damage::Held("config.json".into())), vec![]), ["config.json"]);
        assert!(unread(None, vec![]).is_empty());
    }

    #[test]
    fn a_shortcut_to_the_app_does_not_outlive_it() {
        let d = tmp("links");
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let (exe, other, desk) = (d.join("rust-desktop-icons.exe"), d.join("other.exe"), d.join("desk"));
        [&exe, &other].iter().for_each(|p| fs::write(p, "x").unwrap());
        fs::create_dir_all(&desk).unwrap();
        let (own, kept) = (shell::link_into(&exe, &desk).unwrap(), shell::link_into(&other, &desk).unwrap());
        drop_own_links(&[own.clone(), kept.clone(), d.join("note.txt")], &exe);
        assert!(!own.exists() && kept.exists() && exe.exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_empty_folder_that_cannot_be_deleted_is_not_a_failure() {
        let d = tmp("left");
        let (empty, full) = (d.join("1"), d.join("2"));
        [&empty, &full].iter().for_each(|p| fs::create_dir_all(p).unwrap());
        fs::write(full.join("a.txt"), "x").unwrap();
        assert!(left(std::slice::from_ref(&empty)).is_empty(), "no warning without a file to name");
        assert_eq!(left(&[empty, full.clone()]), [full.display().to_string()]);
        fs::remove_dir_all(d).unwrap();
    }
}
