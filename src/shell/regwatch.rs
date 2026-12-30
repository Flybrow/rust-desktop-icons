use crate::{tray, win::wide};
use std::{sync::Arc, thread};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, LPARAM, WAIT_OBJECT_0, WPARAM},
        System::{
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW,
            },
            Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects},
        },
        UI::WindowsAndMessaging::PostMessageW,
    },
    core::PCWSTR,
};

struct Event(HANDLE);

unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn event() -> Option<Event> {
    unsafe { CreateEventW(None, false, false, None) }.ok().map(Event)
}

pub struct Watcher(Arc<Event>);

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.0.0) };
    }
}

fn open(path: &str) -> Option<HKEY> {
    let (p, mut k) = (wide(path), HKEY::default());
    unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), None, KEY_NOTIFY, &mut k) }.is_ok().then_some(k)
}

fn close(keys: Vec<HKEY>) {
    for k in keys {
        let _ = unsafe { RegCloseKey(k) };
    }
}

fn arm(key: HKEY, event: &Event) -> bool {
    unsafe { RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, Some(event.0), true) }.is_ok()
}

fn tell(message: u32, alive: bool) {
    if let Some(t) = tray::hwnd() {
        let _ = unsafe { PostMessageW(Some(t), message, WPARAM(usize::from(!alive)), LPARAM(0)) };
    }
}

pub fn watch(paths: &[String], message: u32) -> Option<Watcher> {
    let keys: Vec<HKEY> = paths.iter().filter_map(|k| open(k)).collect();
    let (stop, events) = (event().map(Arc::new), keys.iter().map_while(|_| event()).collect::<Vec<Event>>());
    let Some(stop) = stop.filter(|_| !keys.is_empty() && events.len() == keys.len()) else {
        close(keys);
        return None;
    };
    let raw_keys: Vec<isize> = keys.iter().map(|k| k.0 as isize).collect();
    let mine = stop.clone();
    thread::spawn(move || {
        let keys: Vec<HKEY> = raw_keys.into_iter().map(|k| HKEY(k as _)).collect();
        let all: Vec<HANDLE> = events.iter().map(|e| e.0).chain([mine.0]).collect();
        let mut armed = keys.iter().zip(&events).all(|(k, e)| arm(*k, e));
        let alive = loop {
            if !armed {
                break false;
            }
            match unsafe { WaitForMultipleObjects(&all, false, INFINITE) }.0.wrapping_sub(WAIT_OBJECT_0.0) as usize {
                i if i < events.len() => {
                    armed = arm(keys[i], &events[i]);
                    tell(message, true);
                }
                i if i == events.len() => break true,
                _ => break false,
            }
        };
        close(keys);
        if !alive {
            tell(message, false);
        }
    });
    Some(Watcher(stop))
}
