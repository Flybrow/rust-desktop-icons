use crate::win::wide;
use std::env;
use windows::{
    Win32::System::Registry::*,
    core::{PCWSTR, PWSTR},
};

const GAMES: &str = r"System\GameConfigStore\Children";
pub(super) const NEW_ARG: &str = "--new";
pub(super) const SETTINGS_ARG: &str = "--settings";
pub const ASKS: [&str; 3] = [NEW_ARG, "--portal", SETTINGS_ARG];
pub const UNINSTALL_ARG: &str = "--uninstall";
pub const RELAUNCH_ARG: &str = "--relaunch";

pub(super) fn exe() -> Option<String> {
    env::current_exe().ok().map(|e| e.display().to_string())
}

pub(super) fn reg_write(key: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> bool {
    let (k, n) = (wide(key), wide(name));
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), kind.0, Some(data.as_ptr().cast()), data.len() as u32)
    }
    .is_ok()
}

pub(super) fn reg_delete(key: &str, name: &str) -> bool {
    let (k, n) = (wide(key), wide(name));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())) }.is_ok()
}

fn reg_bytes_in(root: HKEY, key: &str, name: &str, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (k, n) = (wide(key), wide(name));
    let (k, n) = (PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()));
    let mut size = 0u32;
    unsafe { RegGetValueW(root, k, n, flags, None, None, Some(&mut size)) }.ok().ok()?;
    let mut buf = vec![0u8; size as usize];
    unsafe { RegGetValueW(root, k, n, flags, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
    buf.truncate(size as usize);
    Some(buf)
}

pub(super) fn reg_bytes(key: &str, name: &str, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    reg_bytes_in(HKEY_CURRENT_USER, key, name, flags)
}

pub fn machine() -> Option<String> {
    let b = reg_bytes_in(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Cryptography", "MachineGuid", RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY)?;
    crate::domain::text::utf16z(&b).map(|g| crate::domain::backup::machine_id(&g))
}

pub(super) fn build() -> u32 {
    let at = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let b = reg_bytes_in(HKEY_LOCAL_MACHINE, at, "CurrentBuildNumber", RRF_RT_REG_SZ);
    b.and_then(|b| crate::domain::text::utf16z(&b)).and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

pub(super) fn reg_dword(key: &str, name: &str) -> Option<u32> {
    reg_bytes(key, name, RRF_RT_REG_DWORD)?.try_into().ok().map(u32::from_le_bytes)
}

fn opened(root: HKEY, path: &str) -> Option<HKEY> {
    let (mut k, key) = (HKEY::default(), wide(path));
    unsafe { RegOpenKeyExW(root, PCWSTR(key.as_ptr()), None, KEY_READ, &mut k) }.is_ok().then_some(k)
}

pub(super) fn reg_class(name: &str) -> bool {
    opened(HKEY_CLASSES_ROOT, name).map(|k| unsafe { RegCloseKey(k) }).is_some()
}

fn subkeys(path: &str) -> Vec<String> {
    let Some(k) = opened(HKEY_CURRENT_USER, path) else { return vec![] };
    let mut names = vec![];
    for i in 0..4096 {
        let (mut buf, mut len) = ([0u16; 256], 256u32);
        if !unsafe { RegEnumKeyExW(k, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) }.is_ok() {
            break;
        }
        names.push(String::from_utf16_lossy(&buf[..len as usize]));
    }
    let _ = unsafe { RegCloseKey(k) };
    names
}

fn sub_values(path: &str, name: &str) -> Vec<String> {
    let read = |n: String| reg_bytes(&format!(r"{path}\{n}"), name, RRF_RT_REG_SZ);
    subkeys(path).into_iter().filter_map(read).filter_map(|b| crate::domain::text::utf16z(&b)).collect()
}

pub fn games() -> Vec<String> {
    sub_values(GAMES, "MatchedExeFullPath")
}

pub fn cloud_roots() -> Vec<std::path::PathBuf> {
    if cfg!(debug_assertions) {
        return env::var_os("RDI_CLOUD").map(std::path::PathBuf::from).into_iter().collect();
    }
    let vars = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].into_iter().filter_map(env::var_os).map(std::path::PathBuf::from);
    vars.chain(sub_values(r"Software\Microsoft\OneDrive\Accounts", "UserFolder").into_iter().map(Into::into)).collect()
}

pub fn light_theme() -> bool {
    light(reg_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme"))
}

fn light(value: Option<u32>) -> bool {
    value != Some(0)
}

pub(super) fn reg_set(key: &str, name: &str, value: &str) -> bool {
    let bytes: Vec<u8> = wide(value).iter().flat_map(|c| c.to_le_bytes()).collect();
    reg_write(key, name, REG_SZ, &bytes)
}

pub(super) fn reg_text(key: &str, name: &str) -> Option<String> {
    crate::domain::text::utf16z(&reg_bytes(key, name, RRF_RT_REG_SZ)?)
}

pub(super) fn reg_clear(key: &str) -> bool {
    let k = wide(key);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr())) }.is_ok()
}

#[cfg(test)]
#[test]
fn windows_is_light_until_the_dark_mode_was_chosen() {
    assert!(light(None) && light(Some(1)) && !light(Some(0)), "a new Windows account has no value and shows light apps");
}

#[cfg(test)]
#[test]
fn a_program_that_is_gone_has_no_class_left() {
    assert!(reg_class("Directory") && !reg_class("RustDesktopIcons.Gone"));
}

#[cfg(test)]
#[test]
fn a_registry_write_that_fails_says_so() {
    assert!(!reg_set(&format!(r"Software\{}", "x".repeat(300)), "v", "1"), "a key name over 255 characters is refused");
}
