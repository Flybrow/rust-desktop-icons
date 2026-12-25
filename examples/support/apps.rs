use std::{fs, path::PathBuf, process::Command};
use windows::Win32::Foundation::HWND;

const CLASSES: &str = r"HKCU\Software\Classes";
const LIST: &str = r"HKCU\Software\Classes\.txt\OpenWithProgids";

pub fn reg(args: &[&str]) {
    let _ = Command::new("reg").args(args).output();
}

pub struct Apps {
    mark: PathBuf,
}

pub fn opened() -> Vec<HWND> {
    let mut all = super::titled("a.txt");
    all.extend(super::titled("a - ").into_iter().filter(|h| super::title(*h).starts_with("a - ")));
    all
}

fn id(i: usize) -> String {
    format!("RdiE2E.App{i}")
}

impl Apps {
    pub fn new() -> Apps {
        let mark = std::env::temp_dir().join(format!("rdi-e2e-app-{}.ran", std::process::id()));
        let _ = fs::remove_file(&mark);
        let to = mark.display();
        let commands = [
            format!(r#"cmd.exe /c type nul > "{to}""#),
            format!(r#"conhost.exe cmd.exe /c type nul > "{to}""#),
            format!(r#"powershell.exe -NoProfile -Command [IO.File]::WriteAllText('{to}','')"#),
        ];
        for (i, c) in commands.iter().enumerate().filter(|_| !super::windows_10()) {
            reg(&["add", &format!(r"{CLASSES}\{}\shell\open\command", id(i)), "/ve", "/d", c, "/f"]);
            reg(&["add", LIST, "/v", &id(i), "/d", "", "/f"]);
        }
        Apps { mark }
    }

    pub fn ran(&self) -> bool {
        self.mark.exists()
    }
}

impl Drop for Apps {
    fn drop(&mut self) {
        for i in 0..3 {
            reg(&["delete", LIST, "/v", &id(i), "/f"]);
            reg(&["delete", &format!(r"{CLASSES}\{}", id(i)), "/f"]);
        }
        let _ = fs::remove_file(&self.mark);
    }
}
