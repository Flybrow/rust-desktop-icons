use super::{
    support::{self, chord, click, clip, double_click, fences, front, perf, quit, scale, wait, work},
    window::{center, close, open},
};
use serde_json::json;
use std::{env, fs, thread, time::Duration};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_BACK, VK_C, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::*;

fn shown() -> Vec<String> {
    clip::clear();
    chord(&[VK_CONTROL, VK_A]);
    chord(&[VK_CONTROL, VK_C]);
    thread::sleep(Duration::from_millis(300));
    clip::names()
}

pub fn run(check: &mut impl FnMut(bool, &str)) {
    let w = work();
    let root = env::temp_dir().join(format!("rdi-lone-{}", std::process::id()));
    let data = root.join("RustDesktopIcons");
    fs::create_dir_all(data.join("fences").join("1").join("Inside").join("Deeper")).unwrap();
    let (x, y, fw, fh) = (w.left + scale(120), w.top + scale(120), scale(360), scale(240));
    let fence = json!({"id": 1, "x": x, "y": y, "w": fw, "h": fh, "auto_height": false, "tabs": [{"id": 1, "title": "Z"}]});
    let cfg = json!({"auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "fences": [fence]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut app = support::app(&root, &[("RDI_PERF", "1")], &[]);
    let pid = app.id();
    check(wait(10, || fences(pid).len() == 1), "a lone fence is shown");
    thread::sleep(Duration::from_millis(800));
    let held = support::windows(pid, "RustDesktopIcons.Fence").first().copied().unwrap_or_default();
    let desk = unsafe { GetWindow(held, GW_OWNER) }.unwrap_or_default();
    let icon = (x + scale(60), y + scale(70));
    let beside = RECT { left: x + fw + scale(40), top: y, right: w.right - scale(40), bottom: y + fh };
    for k in 1..=3 {
        let g = open(WS_OVERLAPPEDWINDOW | WS_VISIBLE, beside, SW_SHOWNORMAL);
        click(center(beside));
        let away = wait(3, || front() == g);
        thread::sleep(Duration::from_millis(400));
        let from = perf::now();
        double_click(icon);
        let took = wait(3, || front() == held);
        let forgotten = unsafe { GetLastActivePopup(desk) } == desk;
        thread::sleep(Duration::from_millis(900));
        let extra = perf::count(&perf::log(&data), "owner.forget", None, (from, perf::now()));
        check(away && took && forgotten, &format!("lone fence, click #{k}: it takes the keyboard and the desktop does not remember it"));
        check(extra == 0, &format!("lone fence, click #{k}: nothing more to do afterwards ({extra})"));
        let names = shown();
        check(names == ["Deeper"], &format!("lone fence, double click #{k} from another program opens the folder ({names:?})"));
        chord(&[VK_BACK]);
        thread::sleep(Duration::from_millis(600));
        close(g);
    }
    quit(&mut app);
    let _ = fs::remove_dir_all(&root);
}
