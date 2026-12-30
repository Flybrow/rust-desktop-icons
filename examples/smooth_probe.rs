mod support;

use serde_json::json;
use std::{cell::Cell, collections::BTreeMap, env, fs, thread, time::Duration};
use support::{
    app, perf,
    perf::now,
    quit, rect, scale, shortcut,
    shown::{self, areas, pace, pct},
    uncover, wait, window, windows, work,
};
use windows::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM},
    System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
        ProcessStatus::EmptyWorkingSet,
        Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA},
    },
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::*,
    },
};

const SIZE: (i32, i32) = (864, 857);
const BAR: i32 = 34;
const SLOW_MS: f64 = 13.;
const PROGRAMS: [&str; 13] =
    ["notepad", "cmd", "mmc", "msinfo32", "regedt32", "taskmgr", "charmap", "cleanmgr", "control", "dxdiag", "mspaint", "calc", "write"];

fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

fn put(lid: HWND, on: bool) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if on { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    let _ = unsafe { SetWindowPos(lid, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
}

fn forget_memory(pid: u32) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, false, pid) {
            let _ = EmptyWorkingSet(p);
            let _ = CloseHandle(p);
        }
    }
}

fn busy(ms: u64) {
    let n = thread::available_parallelism().map_or(4, |n| n.get());
    let until = now() + ms as f64;
    (0..n + 2).for_each(|_| _ = thread::spawn(move || while now() < until {}));
}

fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}

fn main() {
    let [raw, marks] = ["--raw", "--marks"].map(|k| env::args().any(|a| a == k));
    let quiet = last_input();
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    let area = work();
    let (w, h, bar) = (scale(SIZE.0), scale(SIZE.1), scale(BAR));
    let mut real = POINT::default();
    let _ = unsafe { GetCursorPos(&mut real) };
    let x = if real.x < (area.left + area.right) / 2 { area.right - w - scale(8) } else { area.left + scale(8) };
    let y = area.top + scale(60);
    let at = (x + w / 2, y + bar / 2);
    let mouse = format!("{},{}", at.0, at.1);
    let root = env::temp_dir().join(format!("rdi-smooth-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    let system = format!(r"{}\System32", env::var("SystemRoot").unwrap());
    for (id, n) in [(1, 12), (2, 10), (3, 13)] {
        let dir = data.join("fences").join(id.to_string());
        fs::create_dir_all(&dir).unwrap();
        for p in &PROGRAMS[..n] {
            shortcut(format!(r"{system}\{p}.exe").as_ref(), &dir.join(format!("{p} {id}.lnk")));
        }
    }
    let tab = |id: u64, view: &str| json!({"id": id, "title": format!("Tab {id}"), "view": view, "sort": "Custom"});
    let fence = json!({"id": 1, "x": x, "y": y, "w": w, "h": h, "rolled": true, "auto_height": false, "custom": ["AutoHeight"], "tab": 1,
        "tabs": [tab(1, "Icons"), tab(2, "Icons"), tab(3, "Details")]});
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "keep_on_desktop": false, "cloud_asked": true,
        "version": env!("CARGO_PKG_VERSION"), "peek_key": null, "search_key": null, "hide_tray": true, "fences": [fence]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let over = RECT { left: at.0 - 12, top: at.1 - 12, right: at.0 + 12, bottom: at.1 + 12 };
    let lid = window(over, WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, vec![]);
    let mut child = app(&root, &[("RDI_PERF", "1"), ("RDI_TOP", "1"), ("RDI_MOUSE", &mouse)], &[]);
    let pid = child.id();
    let find = || windows(pid, "RustDesktopIcons.Fence").first().copied();
    let up = wait(10, || find().is_some());
    sleep(1500);
    put(lid, true);
    let one = find().unwrap_or_default();
    let shut = rect(one);
    println!("fence {up} at {:?}, {w} x {h} once open", (shut.left, shut.top, shut.right, shut.bottom));
    let screen = shown::watch(at);
    sleep(300);
    let (mut runs, mut shuts) = (vec![], vec![]);
    let send = |m: u32, wp: usize, (x, y): (i32, i32)| {
        let _ = unsafe { PostMessageW(Some(one), m, WPARAM(wp), LPARAM((y as isize) << 16 | x as isize & 0xFFFF)) };
    };
    let over = |tab: i32| send(WM_NCMOUSEMOVE, HTCAPTION as usize, (shut.left + w * (2 * tab + 1) / 6, shut.top + bar / 2));
    let last = Cell::new(1);
    let mut open = |name: &str, tab: i32, before: &dyn Fn(), after: &dyn Fn()| {
        if last_input() != quiet {
            return;
        }
        let (left, full) = (now(), rect(one));
        put(lid, true);
        wait(3, || rect(one).bottom - rect(one).top == bar);
        sleep(500);
        shuts.push((left, now(), full));
        before();
        let t = now();
        put(lid, false);
        over(tab);
        after();
        sleep(750);
        runs.push((name.to_string(), t, now(), rect(one)));
    };
    let same = || last.get();
    let other = || {
        last.set((last.get() + 1) % 3);
        last.get()
    };
    let nothing = || {};
    let down = || {
        for i in 0..40 {
            send(WM_MOUSEMOVE, 0, (w / 2 + i * 3, bar + i * h / 80));
            sleep(8);
        }
    };
    let along = || {
        sleep(500);
        for i in 0..60 {
            send(WM_MOUSEMOVE, 0, (w / 10 + i * 7 % (w * 4 / 5), bar + scale(60) + i / 20 * scale(110)));
            sleep(16);
        }
    };
    let load = || {
        busy(900);
        sleep(100);
    };
    open("first", same(), &nothing, &nothing);
    (0..3).for_each(|_| open("same tab", same(), &nothing, &nothing));
    (0..4).for_each(|_| open("other tab", other(), &nothing, &nothing));
    (0..3).for_each(|_| open("over the icons", other(), &nothing, &down));
    (0..2).for_each(|_| open("icons pointed at", other(), &nothing, &along));
    (0..2).for_each(|_| open("memory taken back", same(), &|| forget_memory(pid), &nothing));
    (0..3).for_each(|_| open("busy PC", other(), &load, &nothing));
    put(lid, true);
    sleep(700);
    uncover(lid);
    let seen = screen.end();
    quit(&mut child);
    sleep(300);
    let lines = perf::log(&data);
    let period = lines.iter().find(|l| l.2 == "period").map_or(16.667, |l| l.3);
    match &seen {
        Ok(s) => println!("{} frames shown by Windows, period {period:.2} ms", s.len()),
        Err(e) => println!("the screen cannot be watched: {e}"),
    }
    if last_input() != quiet {
        println!("somebody uses this computer: stopped, the last lines are not reliable");
    }
    let seen = seen.as_deref().unwrap_or(&[]);
    for (name, t0, t1, full) in &runs {
        let of = |k: &str| lines.iter().filter(|l| l.0 >= *t0 && l.0 <= *t1 && l.2 == k).map(|l| l.3).collect::<Vec<f64>>();
        let (draws, shows, misses) = (of("tick.draw"), of("tick.present"), of("tick.miss").len());
        let sum = |k: &str| (of(k).len(), of(k).iter().sum::<f64>());
        let (parts, bars, whole) = (sum("touch"), sum("tick.touch"), sum("render"));
        let frames = areas(seen, full, (*t0, *t1));
        let opening: Vec<(f64, i32)> = frames.iter().map(|(t, r)| (*t, r.1)).collect();
        println!(
            "{name:18} {} | ticks {:2} misses {misses:2} draw avg {:5.1} max {:5.1} show avg {:4.1} max {:4.1} bar {}x{:.1} part {}x{:.1} render {}x{:.1}",
            pace(&opening, (*t0, period), (bar, full.bottom - full.top), |h| 1. - (1. - h).cbrt()),
            shows.len(),
            draws.iter().sum::<f64>() / draws.len().max(1) as f64,
            draws.iter().fold(0., |a, b| b.max(a)),
            shows.iter().sum::<f64>() / shows.len().max(1) as f64,
            shows.iter().fold(0., |a, b| b.max(a)),
            bars.0,
            bars.1 / bars.0.max(1) as f64,
            parts.0,
            parts.1 / parts.0.max(1) as f64,
            whole.0,
            whole.1 / whole.0.max(1) as f64,
        );
        let slow = |l: &&perf::Line| l.0 >= *t0 && l.0 <= *t1 && l.2.starts_with("turn.") && l.3 >= SLOW_MS;
        let slow: Vec<String> = lines.iter().filter(slow).map(|l| format!("{} {:.0} ms", &l.2[5..], l.3)).collect();
        if !slow.is_empty() {
            println!("    messages that took more than {SLOW_MS} ms: {}", slow.join(", "));
        }
        if marks {
            let at = |k: &str| lines.iter().find(|l| l.0 >= *t0 && l.2 == k).map_or(0., |l| l.0 - t0);
            println!("    first: start {:.1}, frame {:.1}, sent {:.1} ms", at("start"), at("frame"), at("tick.present"));
            let mut all = BTreeMap::<&str, Vec<f64>>::new();
            lines.iter().filter(|l| l.0 >= *t0 && l.0 <= *t1).for_each(|l| all.entry(&l.2).or_default().push(l.3));
            for (k, v) in all {
                println!("    {k:16} {:3} x {:6.2} ms, max {:6.2}", v.len(), v.iter().sum::<f64>() / v.len() as f64, pct(v, 1.));
            }
        }
        if raw {
            println!("    {:?}", opening.iter().map(|(t, h)| ((t - t0).round(), *h)).collect::<Vec<_>>());
        }
    }
    for (t0, t1, full) in shuts.iter().filter(|s| s.2.bottom - s.2.top > bar) {
        let left: Vec<(f64, i32)> = areas(seen, full, (*t0, *t1)).iter().map(|(t, r)| (*t, r.0)).collect();
        println!("closing            {}", pace(&left, (*t0, period), (bar, full.bottom - full.top), shown::rolled));
    }
    let _ = fs::remove_dir_all(&root);
}
