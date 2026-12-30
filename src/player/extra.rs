use super::hub::{Heard, WM_PLAYER};
use crate::{
    mail, store, tray,
    update::{self, Res},
    win::silent,
};
use std::{fs, path::PathBuf, thread};
use windows::Win32::Foundation::HWND;

pub const FOLDER: &str = "player";
const EXE: &str = "mpv.exe";
const FILES: [&str; 2] = ["vulkan-1.dll", EXE];

pub enum Fetch {
    At(u32),
    Done,
    Failed(String),
}

fn home() -> PathBuf {
    store::root().join(FOLDER)
}

pub fn exe() -> Option<PathBuf> {
    Some(home().join(EXE)).filter(|p| p.is_file())
}

fn unpack(zip: &[u8]) -> Res<()> {
    let (home, new) = (home(), home().join("new"));
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new)?;
    fs::write(new.join("mpv.zip"), zip)?;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
    let out = silent(tar).args(["-xf", "mpv.zip"]).args(FILES).current_dir(&new).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string().into());
    }
    for f in FILES {
        fs::rename(new.join(f), home.join(f))?;
    }
    Ok(fs::remove_dir_all(&new)?)
}

pub fn fetch() {
    let Some(tray) = tray::hwnd().map(|h| h.0 as isize) else { return };
    let tell = move |f: Fetch| _ = mail::post(HWND(tray as _), WM_PLAYER, Heard::Extra(f));
    thread::spawn(move || {
        let mut told = 0;
        let got = update::player(|done, total| {
            let now = update::permille(done, total) / 10;
            if std::mem::replace(&mut told, now) != now {
                tell(Fetch::At(now));
            }
            true
        });
        tell(match got.and_then(|zip| unpack(&zip)) {
            Ok(()) => Fetch::Done,
            Err(e) => Fetch::Failed(e.to_string()),
        });
    });
}
