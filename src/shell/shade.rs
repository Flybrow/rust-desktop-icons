use windows::{
    Win32::{
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW},
        },
    },
    core::{PCSTR, w},
};

const SINCE: u32 = 17763;
const SET_MODE: usize = 135;
const FLUSH: usize = 136;
const SYSTEM: i32 = 0;
const DARK: i32 = 2;

type Entry = unsafe extern "system" fn() -> isize;

fn contrasted() -> bool {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut c = HIGHCONTRASTW { cbSize: size, ..Default::default() };
    let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, Some((&raw mut c).cast()), none) }.is_ok()
        && c.dwFlags.contains(HCF_HIGHCONTRASTON)
}

fn mode(dark: bool, contrasted: bool) -> i32 {
    if dark && !contrasted { DARK } else { SYSTEM }
}

pub fn dark_menus(dark: bool) {
    if super::reg::build() < SINCE {
        return;
    }
    unsafe {
        let Ok(dll) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let entry = |n: usize| GetProcAddress(dll, PCSTR(n as *const u8));
        let (Some(set), Some(flush)) = (entry(SET_MODE), entry(FLUSH)) else { return };
        std::mem::transmute::<Entry, unsafe extern "system" fn(i32) -> i32>(set)(mode(dark, contrasted()));
        std::mem::transmute::<Entry, unsafe extern "system" fn()>(flush)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_of_windows_are_dark_with_our_dark_theme_only() {
        assert_eq!((mode(true, false), mode(false, false)), (DARK, SYSTEM));
        assert_eq!(mode(true, true), SYSTEM, "a contrast theme keeps its own colors");
        assert!(super::super::reg::build() > 10_000);
    }
}
