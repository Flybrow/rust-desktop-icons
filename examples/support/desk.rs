use std::{path::PathBuf, process::Command};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const MASK: u32 = (FWF_AUTOARRANGE.0 | FWF_SNAPTOGRID.0) as u32;

pub fn desktop() -> PathBuf {
    unsafe { PathBuf::from(SHGetKnownFolderPath(&FOLDERID_Desktop, KNOWN_FOLDER_FLAG(0), None).unwrap().to_string().unwrap()) }
}

pub fn view() -> Result<IFolderView2> {
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut hwnd = 0;
        let disp =
            windows.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = disp.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()?.cast()
    }
}

fn each(mut f: impl FnMut(&IFolderView2, String, *mut ITEMIDLIST)) {
    let Ok(v) = view() else { return };
    unsafe {
        let (Ok(folder), Ok(list)) = (v.GetFolder::<IShellFolder>(), v.Items::<IEnumIDList>(SVGIO_ALLVIEW)) else { return };
        loop {
            let mut pidl: [*mut ITEMIDLIST; 1] = [std::ptr::null_mut()];
            if list.Next(&mut pidl, None).0 != 0 {
                break;
            }
            let mut sr = STRRET::default();
            let mut s = PWSTR::null();
            if folder.GetDisplayNameOf(pidl[0], SHGDN_FORPARSING, &mut sr).is_ok() && StrRetToStrW(&mut sr, Some(pidl[0]), &mut s).is_ok() {
                f(&v, s.to_string().unwrap_or_default(), pidl[0]);
                CoTaskMemFree(Some(s.0 as _));
            }
            CoTaskMemFree(Some(pidl[0] as _));
        }
    }
}

pub fn positions() -> Vec<(String, POINT)> {
    let mut out = vec![];
    each(|v, name, id| out.push((name, unsafe { v.GetItemPosition(id) }.unwrap_or_default())));
    out
}

pub fn put(spots: &[(String, (i32, i32))]) {
    each(|v, name, id| {
        if let Some((_, (x, y))) = spots.iter().find(|(n, _)| named(&name, n)) {
            let mut p = POINT { x: *x, y: *y };
            unsafe {
                let _ = ScreenToClient(listview(), &mut p);
                let _ = v.SelectAndPositionItems(1, &(id as *const _), Some(&p), SVSI_POSITIONITEM.0 as u32);
            }
        }
    });
}

pub fn spots(names: &[String]) -> Vec<(i32, i32)> {
    let shown = positions();
    names.iter().filter_map(|n| shown.iter().find(|(p, _)| named(p, n)).map(|(_, pt)| screen(*pt))).collect()
}

pub fn stop_explorer() {
    let _ = Command::new("taskkill").args(["/f", "/im", "explorer.exe"]).output();
}

pub fn explorer_back() -> bool {
    let up = || super::wait(20, || !listview().is_invalid());
    if up() {
        return true;
    }
    let _ = Command::new("explorer.exe").spawn();
    up()
}

pub fn listview() -> HWND {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).unwrap_or_default();
        let mut view = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None).ok();
        let mut worker = None;
        while view.is_none() {
            worker = FindWindowExW(None, worker, w!("WorkerW"), None).ok();
            if worker.is_none() {
                break;
            }
            view = FindWindowExW(worker, None, w!("SHELLDLL_DefView"), None).ok();
        }
        FindWindowExW(view, None, w!("SysListView32"), None).unwrap_or_default()
    }
}

pub fn screen(pt: POINT) -> (i32, i32) {
    let mut p = pt;
    let _ = unsafe { ClientToScreen(listview(), &mut p) };
    (p.x, p.y)
}

pub fn flags() -> u32 {
    view().and_then(|v| unsafe { v.GetCurrentFolderFlags() }).unwrap_or(0) & MASK
}

static APP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn cover() -> Option<RECT> {
    let pid = APP.load(std::sync::atomic::Ordering::Relaxed);
    super::windows(pid, "RustDesktopIcons.Cover").first().copied().map(super::rect)
}

pub fn stacked(pt: POINT) -> bool {
    let (x, y) = screen(pt);
    cover().is_some_and(|r| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
}

pub fn picked() -> i32 {
    view().and_then(|v| unsafe { v.ItemCount(SVGIO_SELECTION) }).unwrap_or(-1)
}

fn named(p: &str, n: &str) -> bool {
    p.to_lowercase().ends_with(&format!("\\{}", n.to_lowercase()))
}

pub fn removed(names: &[String]) -> usize {
    let shown = positions();
    names.iter().filter(|n| desktop().join(n).exists() && !shown.iter().any(|(p, _)| named(p, n))).count()
}

pub fn hidden(names: &[String]) -> usize {
    let stacked = positions().iter().filter(|(p, pt)| stacked(*pt) && names.iter().any(|n| named(p, n))).count();
    stacked + removed(names)
}

pub fn follow(pid: u32) {
    APP.store(pid, std::sync::atomic::Ordering::Relaxed);
}
