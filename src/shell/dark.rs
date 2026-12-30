use std::cell::Cell;
use windows::Win32::{
    Foundation::{HANDLE, LPARAM},
    System::{
        Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification},
        SystemServices::GUID_CONSOLE_DISPLAY_STATE,
    },
    UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE,
};

thread_local! {
    static HEARD: Cell<bool> = const { Cell::new(false) };
    static DARK: Cell<bool> = const { Cell::new(false) };
}

pub fn watch() {
    let tests = cfg!(debug_assertions) && std::env::var_os("RDI_TOP").is_some();
    if tests || HEARD.replace(true) {
        return;
    }
    if let Some(tray) = crate::tray::hwnd() {
        let _ = unsafe { RegisterPowerSettingNotification(HANDLE(tray.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) };
    }
}

pub fn dark() -> bool {
    DARK.get()
}

pub fn turned(lp: LPARAM) -> bool {
    let to = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
    let off = to.PowerSetting == GUID_CONSOLE_DISPLAY_STATE && to.Data[0] == 0;
    DARK.replace(off) != off
}
