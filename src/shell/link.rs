use crate::{domain::system::Sys, store, win::wide_path};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ},
        UI::Shell::{IShellLinkW, SHGetNameFromIDList, SIGDN_DESKTOPABSOLUTEPARSING, ShellLink},
    },
    core::*,
};

pub fn link_target(p: &Path) -> Option<String> {
    link_info(p).map(|(t, _)| t)
}

pub fn link_info(p: &Path) -> Option<(String, Option<String>)> {
    let ext = p.extension()?.to_ascii_lowercase();
    if ext == "url" {
        return address(&std::fs::read(p).ok()?).map(|u| (u, None));
    }
    let (path, args, _) = shortcut(p)?;
    Some((format!("{path} {args}"), Some(path)))
}

fn address(file: &[u8]) -> Option<String> {
    let text = match file {
        [0xFF, 0xFE, wide @ ..] => {
            String::from_utf16_lossy(&wide.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect::<Vec<_>>())
        }
        _ => String::from_utf8_lossy(file).into_owned(),
    };
    let found = text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case("url"));
    found.map(|(_, u)| u.trim().to_string())
}

pub fn located(p: &Path) -> PathBuf {
    let target = shortcut(p).map(|(t, _, _)| t);
    target.filter(|t| reachable(super::remote(t), || Path::new(t).exists())).map_or_else(|| p.to_path_buf(), PathBuf::from)
}

fn reachable(remote: bool, exists: impl FnOnce() -> bool) -> bool {
    remote || exists()
}

fn browsable(args: &str, attrs: u32, remote: bool, is_dir: impl FnOnce() -> bool) -> bool {
    let dir = attrs & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    args.trim().is_empty() && (attrs == 0 || dir) && if remote { dir } else { is_dir() }
}

pub fn folder_target(p: &Path) -> Option<PathBuf> {
    let (path, args, attrs) = shortcut(p)?;
    let d = PathBuf::from(&path);
    browsable(&args, attrs, super::remote(&path), || d.is_dir()).then_some(d)
}

fn is(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

pub fn holds_files(p: &Path) -> bool {
    p.is_dir() || is(p, "zip") || folder_target(p).is_some()
}

fn program(p: &Path) -> bool {
    ["exe", "com", "bat", "cmd"].iter().any(|e| is(p, e))
}

pub fn launches(p: &Path) -> bool {
    program(p) || shortcut(p).is_some_and(|(t, _, _)| t.is_empty() || !super::remote(&t) && program(Path::new(&t)))
}

pub fn document(p: &Path) -> bool {
    let ext = p.extension().and_then(OsStr::to_str);
    let dir = if super::remote(&p.to_string_lossy()) { ext.is_none() } else { p.is_dir() };
    crate::domain::kind::document(ext, dir)
}

pub fn bring_all(targets: &[PathBuf], dir: &Path) -> (Vec<PathBuf>, Vec<String>) {
    let (mut made, mut errors) = (vec![], vec![]);
    for p in targets {
        match bring_into(p, dir) {
            Ok(to) => made.push(to),
            Err(e) => errors.push(format!("{} ({e})", store::name(p))),
        }
    }
    (made, errors)
}

fn twin(a: &Path, b: &Path) -> bool {
    let target = link_target(a).filter(|t| link_target(b).as_ref() == Some(t));
    target.is_some_and(|t| !t.trim().is_empty() || std::fs::read(a).ok().is_some_and(|x| std::fs::read(b).is_ok_and(|y| x == y)))
}

fn loaded(p: &Path) -> Option<IShellLinkW> {
    if !is(p, "lnk") {
        return None;
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide_path(p).as_ptr()), STGM_READ).ok()?;
        Some(link)
    }
}

pub fn to_the_bin(p: &Path) -> bool {
    let named = |link: IShellLinkW| unsafe {
        let id = link.GetIDList().ok()?;
        let name = SHGetNameFromIDList(id, SIGDN_DESKTOPABSOLUTEPARSING);
        CoTaskMemFree(Some(id as _));
        let name = name.ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as _));
        text
    };
    loaded(p).and_then(named).is_some_and(|n| Sys::of(Path::new(&n)) == Some(Sys::RecycleBin))
}

fn shortcut(p: &Path) -> Option<(String, String, u32)> {
    let text = |buf: &[u16]| String::from_utf16_lossy(crate::win::until_nul(buf));
    let link = loaded(p)?;
    unsafe {
        let (mut path, mut found) = ([0u16; 1024], windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW::default());
        link.GetPath(&mut path, &mut found, 0).ok()?;
        let mut args = [0u16; 1024];
        let _ = link.GetArguments(&mut args);
        Some((text(&path), text(&args), found.dwFileAttributes))
    }
}

fn existing(dir: &Path, name: &OsStr, same: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    store::candidates(dir, name).take_while(|p| p.exists()).find(|p| same(p))
}

pub fn bring_into(target: &Path, dir: &Path) -> Result<PathBuf> {
    if store::passing(target) { Ok(store::copy_into(target, dir)?) } else { link_into(target, dir) }
}

pub fn link_into(target: &Path, dir: &Path) -> Result<PathBuf> {
    let ext = target.extension().map(|e| e.to_ascii_lowercase());
    if ext.as_ref().is_some_and(|e| e == "lnk" || e == "url") {
        let name = target.file_name().unwrap_or_default();
        if let Some(dst) = existing(dir, name, |p| twin(target, p)) {
            return Ok(dst);
        }
        let dst = store::put_new(dir, name, |d| store::copy_new(target, d))?;
        crate::undo::created(&dst);
        return Ok(dst);
    }
    let name = match target.file_name() {
        Some(n) => format!("{}.lnk", n.to_string_lossy()),
        None => format!("{}.lnk", crate::domain::names::titled(&String::from_utf16_lossy(&super::info(target).1), "Drive")),
    };
    if let Some(dst) = existing(dir, name.as_ref(), |p| shortcut(p).is_some_and(|(t, _, _)| super::same_path(Path::new(&t), target))) {
        return Ok(dst);
    }
    let tmp = store::unique(dir, store::STAGED.as_ref());
    let saved = unsafe {
        CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER).and_then(|link| {
            link.SetPath(PCWSTR(wide_path(target).as_ptr()))?;
            if let Some(parent) = target.parent() {
                link.SetWorkingDirectory(PCWSTR(wide_path(parent).as_ptr()))?;
            }
            link.cast::<IPersistFile>()?.Save(PCWSTR(wide_path(&tmp).as_ptr()), true)
        })
    };
    let dst = saved.map_err(Into::into).and_then(|_| store::put_new(dir, name.as_ref(), |d| store::rename_new(&tmp, d)));
    let dst = dst.inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    crate::undo::created(&dst);
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::same_path;
    use std::fs;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    #[test]
    fn links_and_copies_shortcuts() {
        let d = std::env::temp_dir().join(format!("rdi-test-lnk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let target = d.join("app.txt");
        fs::write(&target, "x").unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let out = d.join("out");
        fs::create_dir_all(&out).unwrap();
        let lnk = link_into(&target, &out).unwrap();
        assert_eq!(lnk, out.join("app.txt.lnk"));
        assert!(fs::metadata(&lnk).unwrap().len() > 0);
        assert_eq!(link_into(&target, &out).unwrap(), lnk);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
        fs::create_dir_all(d.join("other")).unwrap();
        let twin = d.join("other").join("app.txt");
        fs::write(&twin, "y").unwrap();
        let second = link_into(&twin, &out).unwrap();
        assert_eq!(
            (second.clone(), link_into(&twin, &out).unwrap(), link_into(&target, &out).unwrap()),
            (out.join("app.txt (2).lnk"), second.clone(), lnk.clone())
        );
        let copies = d.join("copies");
        fs::create_dir_all(&copies).unwrap();
        let copied = link_into(&lnk, &copies).unwrap();
        assert_eq!((copied.clone(), link_into(&lnk, &copies).unwrap()), (copies.join("app.txt.lnk"), copies.join("app.txt.lnk")));
        let alt = d.join("alt").join("app.txt.lnk");
        fs::create_dir_all(d.join("alt")).unwrap();
        fs::copy(&second, &alt).unwrap();
        assert_eq!(link_into(&alt, &copies).unwrap(), copies.join("app.txt (2).lnk"));
        assert_eq!((fs::read_dir(&out).unwrap().count(), fs::read_dir(&copies).unwrap().count()), (2, 2));
        assert!(same_path(&out, Path::new(&out.to_string_lossy().to_uppercase())));
        assert!(target.exists());
        assert_eq!(folder_target(&lnk), None);
        let dir = d.join("folder");
        fs::create_dir_all(&dir).unwrap();
        let to_dir = link_into(&dir, &out).unwrap();
        assert!(folder_target(&to_dir).is_some_and(|t| same_path(&t, &dir)));
        assert_eq!(folder_target(&dir), None);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(folder_target(&to_dir), None);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_drive_dropped_on_a_fence_becomes_a_shortcut_with_its_name() {
        let d = std::env::temp_dir().join(format!("rdi-test-drive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let lnk = link_into(Path::new("C:\\"), &d).unwrap();
        let name = lnk.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with(".lnk") && name.len() > 4 && name.contains('C'), "{name}");
        assert!(shortcut(&lnk).is_some_and(|(t, _, _)| same_path(Path::new(&t), Path::new("C:\\"))));
        assert_eq!(link_into(Path::new("C:\\"), &d).unwrap(), lnk, "dropping it twice keeps one");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_address_of_a_web_shortcut_is_read_whatever_its_encoding() {
        assert_eq!(address(b"[InternetShortcut]\r\nURL=https://a.b/c=d\r\n").as_deref(), Some("https://a.b/c=d"));
        assert_eq!(
            address(b"[InternetShortcut]\r\nIconFile=C:\\Users\\Ren\xe9\\i.ico\r\nUrl=steam://rungameid/1").as_deref(),
            Some("steam://rungameid/1")
        );
        let wide: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain("[InternetShortcut]\r\nURL=x://y".encode_utf16().flat_map(|c| c.to_le_bytes())).collect();
        assert_eq!(address(&wide).as_deref(), Some("x://y"));
        assert_eq!((address(b"BASEURL=http://no"), address(b"")), (None, None));
    }

    #[test]
    fn only_folders_and_archives_take_what_is_dropped_on_them() {
        let d = std::env::temp_dir().join(format!("rdi-test-holds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (sub, links) = (d.join("sub"), d.join("links"));
        [&sub, &links].iter().for_each(|p| fs::create_dir_all(p).unwrap());
        for n in ["app.exe", "run.cmd", "note.txt", "pack.zip"] {
            fs::write(d.join(n), "x").unwrap();
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let (to_app, to_sub) = (link_into(&d.join("app.exe"), &links).unwrap(), link_into(&sub, &links).unwrap());
        assert!(holds_files(&sub) && holds_files(&to_sub) && holds_files(&d.join("pack.zip")));
        let programs = [d.join("app.exe"), d.join("run.cmd"), d.join("note.txt"), to_app];
        assert!(!programs.iter().any(|p| holds_files(p)), "a file dropped on a program goes into the fence, it never starts it");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_shortcuts_without_a_path_are_the_same_only_byte_for_byte() {
        let d = std::env::temp_dir().join(format!("rdi-test-twin-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (a, b, out) = (d.join("a"), d.join("b"), d.join("out"));
        [&a, &b, &out].iter().for_each(|p| fs::create_dir_all(p).unwrap());
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for (dir, text) in [(&a, w!("one")), (&b, w!("two"))] {
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetDescription(text).unwrap();
                link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide_path(&dir.join("App.lnk")).as_ptr()), true).unwrap();
            }
        }
        let first = link_into(&a.join("App.lnk"), &out).unwrap();
        assert_eq!(link_into(&a.join("App.lnk"), &out).unwrap(), first, "dropping it twice keeps one");
        assert_eq!(link_into(&b.join("App.lnk"), &out).unwrap(), out.join("App (2).lnk"), "another app of the same name is added");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_network_shortcut_is_never_checked_on_the_ui_thread() {
        let offline = || -> bool { panic!("the share was touched and the app froze") };
        assert!(browsable("", 0x10, true, offline), "a folder recorded in the shortcut opens inside the fence");
        assert!(!browsable("", 0, true, offline) && !browsable("", 0x20, true, offline));
        assert!(browsable("", 0, false, || true) && !browsable("-x", 0x10, false, || true));
        assert!(reachable(true, offline), "Open file location trusts a network target instead of waiting for the share");
        assert!(reachable(false, || true) && !reachable(false, || false));
    }

    #[test]
    fn a_program_takes_documents_and_never_another_program() {
        let d = std::env::temp_dir().join(format!("rdi-test-launch-{}", std::process::id()));
        fs::create_dir_all(d.join("out")).unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let link = |name: &str| {
            fs::write(d.join(name), "x").unwrap();
            link_into(&d.join(name), &d.join("out")).unwrap()
        };
        let (tool, text) = (link("tool.exe"), link("note.txt"));
        let folder = link_into(&d.join("out"), &d).unwrap();
        assert!([&tool, &d.join("tool.exe"), &d.join("a.CMD")].iter().all(|p| launches(p)));
        assert!([&text, &d.join("note.txt"), &folder, &d.join("out")].iter().all(|p| !launches(p)));
        assert!(document(&d.join("note.txt")) && ![tool, d.join("tool.exe"), d.join("out")].iter().any(|p| document(p)));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_shortcut_to_the_recycle_bin_is_known() {
        let d = std::env::temp_dir().join(format!("rdi-test-bin-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let of = |s: Sys| unsafe {
            let (link, mut id): (IShellLinkW, _) =
                (CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap(), std::ptr::null_mut());
            let name = HSTRING::from(format!("::{}", s.clsid()));
            windows::Win32::UI::Shell::SHParseDisplayName(&name, None, &mut id, 0, None).unwrap();
            link.SetIDList(id).unwrap();
            CoTaskMemFree(Some(id as _));
            let p = d.join(format!("{s:?}.lnk"));
            link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide_path(&p).as_ptr()), true).unwrap();
            p
        };
        fs::write(d.join("a.exe"), "x").unwrap();
        let tool = link_into(&d.join("a.exe"), &d).unwrap();
        assert!(to_the_bin(&of(Sys::RecycleBin)) && !to_the_bin(&of(Sys::ThisPc)) && !to_the_bin(&tool) && !to_the_bin(&d.join("a.exe")));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_shortcut_with_arguments_points_to_its_program() {
        let d = std::env::temp_dir().join(format!("rdi-test-args-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let (exe, lnk) = (d.join("game.exe"), d.join("Game.lnk"));
        fs::write(&exe, "x").unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(PCWSTR(wide_path(&exe).as_ptr())).unwrap();
            link.SetArguments(w!("--profile 2")).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide_path(&lnk).as_ptr()), true).unwrap();
        }
        assert!(same_path(&located(&lnk), &exe), "Open file location shows the program, not the shortcut");
        assert!(same_path(&located(&exe), &exe));
        fs::remove_dir_all(d).unwrap();
    }
}
