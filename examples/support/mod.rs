#![allow(dead_code, unused_imports)]
mod appbar;
pub mod apps;
pub mod camera;
pub mod clip;
mod cover;
pub mod desk;
pub mod dump;
pub mod engine;
pub mod film;
mod grab;
mod input;
pub mod link;
pub mod menu;
pub mod perf;
pub mod run;
pub mod settings;
pub mod shown;
pub mod source;
mod tray;
pub mod usage;

pub use appbar::reserve;
pub use cover::{cover, lift, sheet, uncover, window};
pub use grab::{brightness, capture, grab, painted};
pub use input::{
    chord, click, ctrl_wheel, cursor, double_click, drag, drag_with, fling, glide, hold, hop, point, press, right, right_click, right_drag,
    right_flick, show_desktop, type_text, wheel, wheel_by, wheels,
};
pub use link::shortcut;
pub use tray::{WM_TRAY, explorer_restarted, taskbar_while_opening, tray, tray_icon, trays};

use std::{
    fs,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

pub fn aware() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let _ =
            windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });
}

pub fn bar_h() -> i32 {
    if std::env::var_os("RDI_GLASS").is_some() { 40 } else { 34 }
}

pub fn scale(v: i32) -> i32 {
    aware();
    v * unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }.max(96) as i32 / 96
}

pub fn exe() -> std::path::PathBuf {
    std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().join("rust-desktop-icons.exe")
}

pub fn app(root: &Path, env: &[(&str, &str)], args: &[&str]) -> Child {
    aware();
    ROOT.with(|r| *r.borrow_mut() = Some(root.to_path_buf()));
    let mut c = Command::new(exe());
    c.args(args).env("LOCALAPPDATA", root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for (k, v) in env {
        c.env(k, v);
    }
    c.spawn().expect("build the app first: cargo build")
}

pub fn waited(secs: u64, mut f: impl FnMut() -> bool) -> Option<u128> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if f() {
            return Some(t.elapsed().as_millis());
        }
        thread::sleep(Duration::from_millis(10));
    }
    None
}

pub fn wait(secs: u64, f: impl FnMut() -> bool) -> bool {
    waited(secs, f).is_some()
}

pub fn poll<T>(secs: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let mut out = None;
    waited(secs, || {
        out = f();
        out.is_some()
    });
    out
}

pub fn animate() {
    windows_moves(true);
}

pub fn windows_moves(on: bool) {
    let on = Some(on as usize as _);
    unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, on, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).unwrap() };
}

pub fn work() -> RECT {
    aware();
    let mut r = RECT::default();
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).unwrap() };
    r
}

pub fn front() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn class(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
    let (pid, name, all, out) = unsafe { &mut *(lp.0 as *mut (u32, &str, bool, Vec<HWND>)) };
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    if (*pid == 0 || p == *pid) && class(h) == *name && (*all || unsafe { IsWindowVisible(h) }.as_bool()) {
        out.push(h);
    }
    true.into()
}

fn find(pid: u32, name: &str, all: bool) -> Vec<HWND> {
    let mut st = (pid, name, all, Vec::<HWND>::new());
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut st as *mut _ as isize)) };
    st.3
}

pub fn windows(pid: u32, name: &str) -> Vec<HWND> {
    find(pid, name, false)
}

pub fn windows_all(pid: u32, name: &str) -> Vec<HWND> {
    find(pid, name, true)
}

pub fn quit(app: &mut Child) {
    for h in trays(app.id()) {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    for _ in 0..50 {
        if app.try_wait().ok().flatten().is_some() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = app.kill();
    let _ = app.wait();
}

pub fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    let corner = |name| {
        let both = unsafe { GetPropW(h, name) }.0 as i64;
        (r.left + both as i32, r.top + (both >> 32) as i32)
    };
    let ((left, top), (right, bottom)) = (corner(windows::core::w!("RDI_FROM")), corner(windows::core::w!("RDI_TO")));
    if (right, bottom) == (r.left, r.top) { r } else { RECT { left, top, right, bottom } }
}

pub fn drawn(h: HWND) -> bool {
    !unsafe { GetPropW(h, windows::core::w!("RDI_DRAWN")) }.is_invalid()
}

pub fn fences(pid: u32) -> Vec<RECT> {
    let release = !windows_all(pid, "RustDesktopIcons.Tray").is_empty();
    windows(pid, "RustDesktopIcons.Fence").into_iter().filter(|h| drawn(*h) || release).map(rect).collect()
}

pub fn windows_10() -> bool {
    let key = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let out = Command::new("reg").args(["query", key, "/v", "CurrentBuild"]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    text.split_whitespace().last().and_then(|b| b.parse::<u32>().ok()).is_some_and(|b| b < 22000)
}

pub fn on_desktop((x, y): (i32, i32)) -> bool {
    let root = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
    matches!(class(root).as_str(), "Progman" | "WorkerW")
}

pub fn free_desktop_spot(avoid: &[RECT]) -> Option<(i32, i32)> {
    let icons: Vec<(i32, i32)> = desk::positions().into_iter().map(|(_, p)| desk::screen(p)).collect();
    let w = work();
    let inside = |r: &RECT, (x, y): (i32, i32)| x > r.left - 150 && x < r.right + 150 && y > r.top - 150 && y < r.bottom + 150;
    let on_icon = |p: &(i32, i32)| icons.iter().any(|q| (q.0 - 20..q.0 + 130).contains(&p.0) && (q.1 - 20..q.1 + 130).contains(&p.1));
    let free = |p: &(i32, i32)| !avoid.iter().any(|r| inside(r, *p)) && on_desktop(*p);
    let spots: Vec<(i32, i32)> = (0..40)
        .flat_map(|i| {
            (0..40).map(move |j| (w.left + 60 + i * (w.right - w.left - 120) / 39, w.top + 60 + j * (w.bottom - w.top - 120) / 39))
        })
        .collect();
    spots.iter().find(|p| !on_icon(p) && free(p)).or_else(|| spots.iter().find(|p| free(p))).copied()
}

pub fn titled(part: &str) -> Vec<HWND> {
    let mut st = (0u32, "", true, Vec::<HWND>::new());
    let _ = unsafe { EnumWindows(Some(every), LPARAM(&mut st as *mut _ as isize)) };
    st.3.into_iter().filter(|h| unsafe { IsWindowVisible(*h) }.as_bool() && title(*h).contains(part)).collect()
}

unsafe extern "system" fn every(h: HWND, lp: LPARAM) -> BOOL {
    let (_, _, _, out) = unsafe { &mut *(lp.0 as *mut (u32, &str, bool, Vec<HWND>)) };
    out.push(h);
    true.into()
}

pub fn title(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

pub fn explorer(name: &str) -> Option<HWND> {
    let ours = |t: String| {
        [" - ", " : ", " — "].iter().fold(t.as_str(), |t, sep| t.split(sep).next().unwrap_or(t)).rsplit('\\').next() == Some(name)
    };
    windows(0, "CabinetWClass").into_iter().find(|h| ours(title(*h)))
}

pub fn close(h: HWND) {
    let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

pub fn saved(data: &Path) -> serde_json::Value {
    fs::read(data.join("config.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn fence_cfg(data: &Path, id: u64) -> serde_json::Value {
    saved(data)["fences"].as_array().and_then(|a| a.iter().find(|f| f["id"] == id).cloned()).unwrap_or_default()
}

pub const MESSAGE: &str = "RustDesktopIcons.Message";

pub fn dialogs(pid: u32) -> Vec<HWND> {
    [windows(pid, MESSAGE), windows(pid, "#32770")].concat()
}

pub fn answer(pid: u32, keys: &[windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY]) -> bool {
    let shown = wait(3, || !dialogs(pid).is_empty());
    if let Some(d) = dialogs(pid).first() {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(*d) };
        thread::sleep(Duration::from_millis(200));
        chord(keys);
    }
    shown
}

pub fn push_button(dialog: HWND, id: i32) -> bool {
    let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id) }) else { return false };
    unsafe { PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0)) }.is_ok()
}

pub fn dialog_items() -> Vec<((i32, i32, i32, i32), String)> {
    let text = data_root().and_then(|d| fs::read_to_string(d.join("message.items")).ok()).unwrap_or_default();
    let item = |l: &str| {
        let p: Vec<&str> = l.splitn(5, '\t').collect();
        let n = |i: usize| p.get(i)?.parse::<i32>().ok();
        Some(((n(0)?, n(1)?, n(2)?, n(3)?), p.get(4)?.to_string()))
    };
    text.lines().filter_map(item).collect()
}

pub fn dialog_text(pid: u32) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextW};
    wait(3, || !dialogs(pid).is_empty());
    if !windows(pid, MESSAGE).is_empty() {
        let text = data_root().and_then(|d| fs::read_to_string(d.join("message.txt")).ok()).unwrap_or_default();
        return text.rsplit_once('\n').map_or(text.clone(), |(t, _)| t.to_string());
    }
    let Some(&d) = windows(pid, "#32770").first() else { return String::new() };
    let mut out = String::new();
    let mut child = None;
    while let Ok(c) = unsafe { FindWindowExW(Some(d), child, windows::core::w!("Static"), None) } {
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(c, &mut buf) } as usize;
        out.push_str(&String::from_utf16_lossy(&buf[..n]));
        child = Some(c);
    }
    out
}

thread_local! {
    static SHOT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static ROOT: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub fn data_root() -> Option<std::path::PathBuf> {
    ROOT.with(|r| r.borrow().clone()).map(|r| r.join("RustDesktopIcons"))
}

pub fn verdict(ok: bool, what: &str, fails: &mut Vec<String>) {
    println!("[{}] {what}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        fails.push(what.to_string());
        let logs = ROOT.with(|r| r.borrow().clone()).map(|r| r.join("RustDesktopIcons"));
        for f in ["errors.log", "crash.log"] {
            let text = logs.as_ref().and_then(|d| fs::read_to_string(d.join(f)).ok()).unwrap_or_default();
            for line in text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev() {
                println!("      {f}: {line}");
            }
        }
    }
    SHOT.with(|n| n.set(n.get() + 1));
    if let Ok(dir) = std::env::var("SHOTS") {
        let exe = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_default();
        let slug: String = what.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(60).collect();
        let screen = unsafe {
            RECT {
                left: GetSystemMetrics(SM_XVIRTUALSCREEN),
                top: GetSystemMetrics(SM_YVIRTUALSCREEN),
                right: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN),
                bottom: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        };
        let _ = fs::create_dir_all(&dir);
        let (n, verdict) = (SHOT.with(|n| n.get()), if ok { "PASS" } else { "FAIL" });
        capture(&screen, &Path::new(&dir).join(format!("{exe}-{n:03}-{verdict}-{slug}.bmp")));
    }
}
