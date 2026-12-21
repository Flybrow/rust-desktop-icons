mod support;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Child,
    thread,
    time::Duration,
};
use support::poll;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
use windows::core::w;

fn dialog(pid: u32) -> Option<HWND> {
    support::windows(pid, "RustDesktopIcons.Dialog").into_iter().next()
}

fn button(r: &RECT, k: i32) -> (i32, i32) {
    (r.right - 82 * k / 96, r.bottom - 45 * k / 96)
}

fn click(p: (i32, i32)) {
    let saved = support::cursor();
    support::drag(p, p);
    support::point(saved);
}

fn start(root: &Path, fake: bool) -> Child {
    support::app(root, if fake { &[("RDI_FAKE_VERSION", "0.0.1"), ("RDI_PERF", "1")] } else { &[("RDI_PERF", "1")] }, &[])
}

fn slow(root: &Path) -> Child {
    support::app(root, &[("RDI_FAKE_VERSION", "0.0.1"), ("RDI_SLOW_DOWNLOAD", "100")], &[])
}

fn stop(mut app: Child) {
    if let Ok(t) = unsafe { FindWindowW(w!("RustDesktopIcons.Tray.dev"), None) } {
        let _ = unsafe { PostMessageW(Some(t), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    thread::sleep(Duration::from_secs(1));
    let _ = app.kill();
    let _ = app.wait();
}

fn main() {
    let shots: Option<PathBuf> = env::args().skip_while(|a| a != "--shots").nth(1).map(PathBuf::from);
    let shot = |r: &RECT, name: &str| {
        if let Some(d) = &shots {
            support::capture(r, &d.join(format!("{name}.bmp")));
        }
    };
    let k = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as i32;
    let root = env::temp_dir().join(format!("rdi-update-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(&data).unwrap();
    let mut fails = vec![];
    let mut check = |ok: bool, what: &str| {
        support::verdict(ok, what, &mut fails);
    };

    fs::write(data.join("config.json"), r#"{"auto_update": false, "auto_sort": false, "version": "0.0.1"}"#).unwrap();
    let app = start(&root, false);
    let pid = app.id();
    let news = poll(10, || dialog(pid));
    check(news.is_some(), "what's new popup shows after an update");
    if let Some(h) = news {
        thread::sleep(Duration::from_millis(500));
        if let (Ok(from), Ok(to)) = (env::var("RDI_DUMP"), env::var("KEEP_DUMPS")) {
            let _ = std::fs::copy(std::path::Path::new(&from).join("dialog.bin"), std::path::Path::new(&to).join("whatsnew.bin"));
        }
        let r = support::rect(h);
        shot(&r, "whatsnew");
        let (bx, by) = button(&r, k);
        let (_, _, px) =
            support::grab(&RECT { left: bx - 30 * k / 96, top: by - 7 * k / 96, right: bx + 30 * k / 96, bottom: by + 7 * k / 96 });
        let light = px.chunks(4).filter(|c| c[0] > 200 && c[1] > 200 && c[2] > 200).count();
        check(light > 10, &format!("its OK button shows its label ({light} light pixels)"));
        let soft = px.chunks(4).filter(|c| (25..70).contains(&c[2]) && (105..150).contains(&c[1]) && (195..245).contains(&c[0])).count();
        check(soft > 20, &format!("its OK button wears the accent of the soft theme ({soft} pixels)"));
        click(button(&r, k));
        check(poll(5, || dialog(pid).is_none().then_some(())).is_some(), "its OK button closes it");
    }
    stop(app);

    let cfg = fs::read_to_string(data.join("config.json")).unwrap().replace("\"auto_update\": false", "\"auto_update\": true");
    fs::write(data.join("config.json"), cfg).unwrap();
    let app = start(&root, true);
    let pid = app.id();
    let offer = poll(40, || dialog(pid));
    check(offer.is_some(), "automatic check offers the newer release in a popup");
    if let Some(h) = offer {
        thread::sleep(Duration::from_millis(500));
        let r = support::rect(h);
        shot(&r, "available");
        click(button(&r, k));
        let mid = poll(30, || {
            let r = support::rect(h);
            (r.bottom - r.top != 0).then_some(r)
        });
        thread::sleep(Duration::from_millis(400));
        if let Some(r) = mid {
            shot(&support::rect(h), "progress");
            let _ = r;
        }
        let log = data.join("errors.log");
        let done = poll(90, || fs::read_to_string(&log).ok().filter(|l| l.contains("debug build: not installing")));
        check(done.is_some(), "Install downloads and verifies the release, then starts installing");
        thread::sleep(Duration::from_millis(500));
        check(dialog(pid).is_some(), "the popup stays open with the installing progress");
        shot(&support::rect(h), "installing");
        let t0 = support::perf::now();
        thread::sleep(Duration::from_millis(2000));
        let span = (t0, support::perf::now());
        stop(app);
        let full = support::perf::count(&support::perf::log(&data), "dialog", Some(h.0 as isize), span);
        check(full <= 2, &format!("the installing animation does not redraw the whole popup ({full} full renders in 2 s)"));
    } else {
        stop(app);
    }

    let log = data.join("errors.log");
    let _ = fs::remove_file(&log);
    let app = slow(&root);
    let pid = app.id();
    if let Some(h) = poll(40, || dialog(pid)) {
        thread::sleep(Duration::from_millis(500));
        click(button(&support::rect(h), k));
        thread::sleep(Duration::from_millis(300));
        support::close(h);
        let ended =
            poll(90, || fs::read_to_string(&log).ok().filter(|l| l.contains("update download cancelled") || l.contains("not installing")));
        check(
            ended.is_some_and(|l| l.contains("update download cancelled") && !l.contains("not installing")),
            "closing the popup (Alt+F4) during the download cancels the install",
        );
        check(!support::wait(5, || dialog(pid).is_some()), "a cancelled download shows no failure notice");
    } else {
        check(false, "the offer shows again for the cancel check");
    }
    stop(app);
    let _ = fs::remove_dir_all(&root);
    if fails.is_empty() {
        println!("UPDATE E2E OK");
    } else {
        println!("UPDATE E2E FAILED: {}", fails.join("; "));
        std::process::exit(1);
    }
}
