use super::{
    offer::{CLASSES, OWN},
    reg::{NEW_ARG, SETTINGS_ARG, exe, reg_clear, reg_delete, reg_set, reg_text, reg_write},
};
use crate::domain::start::Start;
use windows::Win32::{
    System::Registry::REG_DWORD,
    UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify},
};

const NAME: &str = "Rust Desktop Icons";
const DESK: &str = r"DesktopBackground\Shell\RustDesktopIcons";
const KIND: &str = "RustDesktopIcons.New";
const MARK: &str = "DeskMenu";
const LINE_ABOVE: u32 = 0x20;
const FIRST_ICON: usize = 101;

pub struct Labels {
    pub kinds: [(Start, &'static str); 6],
    pub settings: &'static str,
    pub new: &'static str,
}

struct Entry {
    key: String,
    label: &'static str,
    run: String,
    parted: bool,
}

fn entries(l: &Labels) -> Vec<Entry> {
    let place = |i: usize, name: &str| format!(r"{CLASSES}\{DESK}\shell\{}{name}", i + 1);
    let kinds = l.kinds.iter().enumerate().map(|(i, &(s, label))| Entry {
        key: place(i, s.word()),
        label,
        run: format!("{NEW_ARG} {}", s.word()),
        parted: s.parted(),
    });
    let settings = Entry { key: place(l.kinds.len(), "settings"), label: l.settings, run: SETTINGS_ARG.into(), parted: true };
    kinds.chain([settings]).collect()
}

fn lines(l: &Labels, exe: &str) -> Vec<(String, &'static str, String)> {
    let (desk, kind, new_file) = (format!(r"{CLASSES}\{DESK}"), format!(r"{CLASSES}\{KIND}"), format!(r"{CLASSES}\.rdizone\ShellNew"));
    let mut out = vec![
        (desk.clone(), "MUIVerb", NAME.into()),
        (desk.clone(), "Icon", format!("\"{exe}\",0")),
        (desk, "SubCommands", String::new()),
        (format!(r"{CLASSES}\.rdizone"), "", KIND.into()),
        (kind.clone(), "", l.new.into()),
        (format!(r"{kind}\DefaultIcon"), "", format!("\"{exe}\",0")),
        (new_file.clone(), "Command", format!("\"{exe}\" {NEW_ARG} ask")),
        (new_file, "IconPath", format!("{exe},0")),
    ];
    for (i, e) in entries(l).into_iter().enumerate() {
        out.push((e.key.clone(), "MUIVerb", e.label.into()));
        out.push((e.key.clone(), "Icon", format!("\"{exe}\",-{}", FIRST_ICON + i)));
        out.push((format!(r"{}\command", e.key), "", format!("\"{exe}\" {}", e.run)));
    }
    out
}

fn refresh() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn erase() {
    for key in [DESK, r"DesktopBackground\Shell\RustDesktopIcons.Portal", ".rdizone", KIND] {
        reg_clear(&format!(r"{CLASSES}\{key}"));
    }
}

fn written(l: &Labels, exe: &str) -> bool {
    let line = |e: &Entry| reg_write(&e.key, "CommandFlags", REG_DWORD, &LINE_ABOVE.to_le_bytes());
    let texts = lines(l, exe).iter().filter(|(k, n, v)| !reg_set(k, n, v)).count();
    texts + entries(l).iter().filter(|e| e.parted && !line(e)).count() == 0
}

pub fn offer_new(l: &Labels, shown: bool) -> bool {
    let Some(exe) = exe() else { return false };
    let words: Vec<&str> = l.kinds.iter().map(|k| k.1).chain([l.settings, l.new]).collect();
    let mark = if shown { format!("{}|{exe}|{}", words.join("|"), env!("CARGO_PKG_VERSION")) } else { "hidden".into() };
    if reg_text(OWN, MARK).as_deref() == Some(&mark) {
        return true;
    }
    erase();
    let done = !shown || written(l, &exe);
    refresh();
    done && reg_set(OWN, MARK, &mark)
}

pub(super) fn withdraw_new() {
    erase();
    reg_delete(OWN, MARK);
    refresh();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::start::Ask;

    #[test]
    fn windows_menus_ask_for_each_kind_of_fence() {
        let exe = r"C:\Users\Ann Lee\Programs\Rust Desktop Icons\rust-desktop-icons.exe";
        let all = lines(&Labels { kinds: Start::ALL.map(|s| (s, "Label")), settings: "Settings", new: "New" }, exe);
        let runs: Vec<&(String, &str, String)> = all.iter().filter(|(k, n, _)| k.ends_with("command") || *n == "Command").collect();
        let asks = runs.iter().map(|(_, _, run)| {
            let words = run.strip_prefix(&format!("\"{exe}\" ")).expect("a path with spaces is quoted");
            Ask::read(words.split(' '), super::super::ASKS)
        });
        let wanted = [Ask::Choose].into_iter().chain(Start::ALL.map(Ask::Make)).chain([Ask::Settings]);
        assert_eq!(asks.collect::<Vec<_>>(), wanted.collect::<Vec<_>>());
        let shown: Vec<&String> = all.iter().filter(|(k, n, _)| k.contains(r"\shell\") && *n == "MUIVerb").map(|l| &l.0).collect();
        assert!(shown.is_sorted() && shown.len() == Start::ALL.len() + 1, "Windows sorts them by the name of their key: {shown:?}");
        let icons: std::collections::HashSet<&String> =
            all.iter().filter(|(k, n, _)| k.contains(r"\shell\") && *n == "Icon").map(|l| &l.2).collect();
        assert_eq!(icons.len(), Start::ALL.len() + 1);
        assert!(all.iter().all(|(k, _, _)| k.starts_with(CLASSES)));
        let drawn = format!("{:?}", Start::ALL.map(Start::word).into_iter().chain(["settings"]).collect::<Vec<_>>());
        assert!(include_str!("../../build.rs").contains(&drawn), "the icons of the exe follow the same order");
    }
}
