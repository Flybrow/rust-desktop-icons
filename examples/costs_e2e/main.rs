mod group;
mod keep;
mod retry;
#[path = "../support/mod.rs"]
mod support;

use serde_json::json;
use std::{env, fs, path::Path, thread, time::Duration};
use support::{
    app, chord, click, cover, fences, glide, menu, perf, point, poll, quit, rect, right_click, scale, wait, wheels, windows, work,
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::Input::KeyboardAndMouse::*,
};

pub const SETTINGS: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F10];

pub fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

pub fn s(h: HWND, v: i32) -> i32 {
    v * unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) } as i32 / 96
}

pub fn fence_at(pid: u32, (x, y): (i32, i32)) -> Option<HWND> {
    let w = work();
    windows(pid, "RustDesktopIcons.Fence")
        .into_iter()
        .find(|h| (rect(*h).left - (w.left + x)).abs() < 40 && (rect(*h).top - (w.top + y)).abs() < 40)
}

pub fn entry(h: HWND, i: i32) {
    let r = rect(h);
    click((r.left + s(h, 60), r.top + s(h, 56 + 12 + 40 * i + 20)));
    sleep(500);
}

fn bmp() -> Vec<u8> {
    let le = |v: u32| v.to_le_bytes();
    let mut b = b"BM".to_vec();
    [246, 0, 54, 40, 8, 8].iter().for_each(|v| b.extend(le(*v)));
    b.extend(1u16.to_le_bytes());
    b.extend(24u16.to_le_bytes());
    [0, 192, 2835, 2835, 0, 0].iter().for_each(|v| b.extend(le(*v)));
    b.extend((0..192u32).map(|i| (i * 37 % 256) as u8));
    b
}

pub struct Run {
    pub fails: Vec<String>,
}

impl Run {
    pub fn check(&mut self, ok: bool, what: &str) {
        support::verdict(ok, what, &mut self.fails);
    }
}

fn main() {
    support::animate();
    let w = work();
    let tag = std::process::id();
    let root = env::temp_dir().join(format!("rdi-costs-{tag}"));
    let data = root.join("RustDesktopIcons");
    let dir = |id: u64| data.join("fences").join(id.to_string());
    for id in 1..=9 {
        fs::create_dir_all(dir(id)).unwrap();
    }
    ["a.txt", "b.txt"].iter().for_each(|n| fs::write(dir(1).join(n), "x").unwrap());
    fs::create_dir_all(dir(2).join("Sub")).unwrap();
    fs::write(dir(2).join("Sub").join("in.txt"), "x").unwrap();
    fs::write(dir(2).join("go.bat"), "@exit").unwrap();
    (0..4).for_each(|i| fs::write(dir(3).join(format!("pic{i}.bmp")), bmp()).unwrap());
    [4, 9].iter().for_each(|id| (0..10).for_each(|i| fs::write(dir(*id).join(format!("roll{i}.txt")), "x").unwrap()));
    let share = root.join("share");
    fs::create_dir_all(&share).unwrap();
    fs::write(share.join("far.txt"), "x").unwrap();
    let unc = share.to_string_lossy().replacen("C:", r"\\localhost\C$", 1);
    let f = |id: u64, x: i32, y: i32, title: &str| json!({"id": id, "x": w.left + x, "y": w.top + y, "w": 300, "h": 200, "tabs": [{"id": id, "title": title}]});
    let mut roll = f(4, 20, 320, "Roll");
    (roll["rolled"], roll["tabs"]) = (json!(true), json!([{"id": 4, "title": "Roll"}, {"id": 9, "title": "Next"}]));
    let mut polled = f(5, 340, 320, "Polled");
    polled["tabs"] = json!([{"id": 5, "title": "Far", "portal": unc}, {"id": 6, "title": "Near"}]);
    let mut missing = f(7, 660, 320, "Missing");
    missing["tabs"] = json!([{"id": 7, "title": "Gone", "portal": format!(r"C:\rdi-gone-{tag}")}, {"id": 8, "title": "Near"}]);
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"),
        "settings_key": {"mods": 7, "vk": 121},
        "fences": [f(1, 20, 40, "Wheel"), f(2, 340, 40, "Other"), f(3, 660, 40, "Pics"), roll, polled, missing]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
    let mut t = Run { fails: vec![] };
    let only: Option<String> = env::args().skip_while(|a| a != "--only").nth(1);
    let wants = |name: &str| only.as_deref().is_none_or(|o| o == name);
    if wants("ui") {
        let mut child = app(&root, &[("RDI_PERF", "1"), ("RDI_SLOW_OPEN", "400")], &[]);
        let pid = child.id();
        t.check(wait(15, || fences(pid).len() == 6), "six fences shown");
        sleep(3000);
        let checks = ui(&mut t, pid, (&data, &dir(3)));
        quit(&mut child);
        sleep(800);
        checks(&mut t, &perf::log(&data));
    }
    if wants("keep") {
        keep::run(&mut t, tag, false);
    }
    if wants("group") {
        group::run(&mut t, tag);
    }
    if wants("stack") {
        keep::run(&mut t, tag + 1, true);
    }
    if wants("retry") {
        retry::run(&mut t, tag + 2);
    }
    let _ = fs::remove_dir_all(&root);
    if t.fails.is_empty() {
        println!("COSTS E2E OK");
    } else {
        println!("{} check(s) failed", t.fails.len());
        std::process::exit(1);
    }
}

type Checks = Box<dyn FnOnce(&mut Run, &[perf::Line])>;

fn drawn(log: &[perf::Line], h: HWND, span: (f64, f64)) -> usize {
    ["render", "touch"].iter().map(|k| perf::count(log, k, Some(h.0 as isize), span)).sum()
}

fn effects(other: HWND, roll: HWND) -> Checks {
    let r = rect(other);
    let cell = |i: i32| (r.left + s(other, 56 + 96 * i), r.top + s(other, 56));
    let twice = |at| {
        point(at);
        sleep(500);
        click(at);
        sleep(40);
        click(at);
    };
    let t0 = perf::now();
    twice(cell(0));
    sleep(3000);
    let launch = (t0, perf::now());
    twice(cell(1));
    sleep(1500);
    let t0 = perf::now();
    sleep(1000);
    let inside = (t0, perf::now());
    chord(&[VK_BACK]);
    sleep(800);
    let r = rect(roll);
    let x = |k: i32| r.left + s(roll, 40) + (r.right - r.left - s(roll, 80)) * (k % 8) / 7;
    point((r.right + s(roll, 200), r.top + s(roll, 15)));
    sleep(1200);
    let t0 = perf::now();
    point((x(0), r.top + s(roll, 15)));
    for k in 0..40 {
        point((x(k), r.top + s(roll, 20 + (2 * k).min(60))));
        sleep(12);
    }
    let unroll = (t0, perf::now());
    point((r.right + s(roll, 200), r.top + s(roll, 15)));
    sleep(1000);
    Box::new(move |t, log| {
        let n = |what: &str, h: HWND, span| perf::count(log, what, Some(h.0 as isize), span);
        let opened = log.iter().filter(|l| l.2 == "opened" && (launch.0..=launch.1).contains(&l.0)).map(|l| l.0).next_back();
        let halo = opened.map_or(0, |at| drawn(log, other, (at, at + 450.)));
        t.check(halo >= 5, &format!("the halo of an opened file plays once Windows has opened it ({halo} renders after)"));
        let frames = n("frame", other, inside);
        t.check(frames == 0, &format!("the animation clock stops after a folder opens in the fence ({frames} frames in 1 s)"));
        let (cached, missed) = (n("tick.cached", roll, unroll), n("tick.miss", roll, unroll));
        t.check(
            cached >= 5 && missed <= 2,
            &format!("moving over icons while a fence unrolls draws no frame again ({cached} cached, {missed} drawn)"),
        );
        let sized = n("sheet.size", roll, unroll);
        t.check(sized == 1, &format!("its window takes its open size once, even with another tab pointed at on the way ({sized} times)"));
    })
}

fn ui(t: &mut Run, pid: u32, (data, pics): (&Path, &Path)) -> Checks {
    let (wheel, other, pic, roll) = (fence_at(pid, (20, 40)), fence_at(pid, (340, 40)), fence_at(pid, (660, 40)), fence_at(pid, (20, 320)));
    let (Some(wheel), Some(other), Some(pic), Some(roll)) = (wheel, other, pic, roll) else {
        t.check(false, "every fence is found");
        return Box::new(|_, _| {});
    };
    let (far, gone) = (fence_at(pid, (340, 320)).unwrap_or_default(), fence_at(pid, (660, 320)).unwrap_or_default());
    let idle = (perf::now(), 0.);
    let r = rect(wheel);
    point(((r.left + r.right) / 2, (r.top + r.bottom) / 2 + scale(20)));
    sleep(1000);
    let t0 = perf::now();
    wheels(false, 6);
    sleep(4000);
    let at_bound = (t0, perf::now());

    let t0 = perf::now();
    fs::write(pics.join("new.txt"), "x").unwrap();
    sleep(3000);
    let reload = (t0, perf::now());

    let r = rect(roll);
    let before = r.bottom - r.top;
    glide((r.right + scale(200), r.top + scale(15)), ((r.left + r.right) / 2, r.top + scale(15)));
    let opened = wait(3, || rect(roll).bottom - rect(roll).top > before + scale(40));
    let o = rect(roll);
    let blocker =
        cover(RECT { left: o.left - scale(20), top: o.top - scale(20), right: o.right + scale(20), bottom: o.bottom + scale(20) });
    let rolled = wait(3, || rect(roll).bottom - rect(roll).top <= before + scale(4));
    support::uncover(blocker);
    point((r.right + scale(400), r.bottom + scale(200)));
    sleep(800);

    let mut custom = (0., 0.);
    let r = rect(wheel);
    right_click((r.right - scale(20), r.bottom - scale(20)));
    let window = (menu::open() && menu::pick(&["Customize…"]))
        .then(|| poll(3, || windows(pid, "RustDesktopIcons.Settings").first().copied()))
        .flatten();
    if let Some(h) = window {
        sleep(800);
        entry(h, 5);
        custom.0 = perf::now();
        support::settings::row(h, data, "Lock icons", false);
        sleep(1500);
        custom.1 = perf::now();
        chord(&[VK_ESCAPE]);
        sleep(500);
    }

    let o = rect(other);
    support::right_click((o.right - s(other, 20), o.top + s(other, 10)));
    let menu_open = support::menu::open() && support::wait(2, || support::menu::plain().len() >= 5);
    sleep(400);
    let hovered = perf::now();
    for r in support::menu::plain().into_iter().take(5) {
        point(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
        sleep(250);
    }
    let hovered = (hovered, perf::now());
    support::menu::close();
    let r = rect(pic);
    let icon = (r.left + s(pic, 56), r.top + s(pic, 56));
    point(icon);
    sleep(600);
    let clicked = perf::now();
    support::click(icon);
    sleep(700);
    let pressed = (clicked, perf::now());
    sleep(1300);
    let after = (pressed.1, perf::now());
    let fade = perf::now();
    support::right_click((o.right - s(other, 20), o.top + s(other, 10)));
    let faded = support::menu::open();
    sleep(400);
    let fade = (fade, perf::now());
    support::menu::close();
    let fx = effects(other, roll);
    let mut leave = (0., 0.);
    let mut swept = (0., 0.);
    chord(&SETTINGS);
    let settings = poll(3, || windows(pid, "RustDesktopIcons.Settings").first().copied());
    if let Some(h) = settings {
        sleep(800);
        entry(h, 3);
        let r = rect(h);
        point((r.left + s(h, support::settings::SIDE + 150), r.top + s(h, 56 + 20)));
        sleep(2500);
        swept.0 = perf::now();
        for k in 0..8 {
            point((r.left + s(h, support::settings::SIDE + 150), r.top + s(h, 56 + 70 + 52 * k)));
            sleep(250);
        }
        swept.1 = perf::now();
        point((r.left + s(h, support::settings::SIDE + 150), r.top + s(h, 56 + 20)));
        sleep(1500);
        leave.0 = perf::now();
        point((r.right + scale(300), r.top + s(h, 30)));
        sleep(2500);
        leave.1 = perf::now();
        chord(&[VK_ESCAPE]);
    }
    sleep(32_000);
    let idle = (idle.0, perf::now());
    Box::new(move |t: &mut Run, log: &[perf::Line]| {
        let n = |what: &str, h: HWND, span| perf::count(log, what, Some(h.0 as isize), span);
        let fence_renders = drawn(log, wheel, at_bound);
        t.check(fence_renders == 0, &format!("wheeling a fence that cannot scroll draws nothing ({fence_renders} renders for 6 notches)"));
        let thumbs = perf::count(log, "thumb", None, reload);
        t.check(thumbs <= 1, &format!("a new file in a fence of pictures makes no thumbnail again ({thumbs} made, 4 pictures)"));
        t.check(opened && rolled, &format!("a window over an opened rolled fence rolls it up (opened {opened}, rolled {rolled})"));
        if window.is_some() {
            let others = drawn(log, other, custom) + drawn(log, pic, custom);
            t.check(others == 0, &format!("Customize… of one fence redraws no other fence ({others} renders)"));
        } else {
            t.check(false, "Customize… opens");
        }
        let (moved, rest) = (drawn(log, pic, pressed), drawn(log, pic, after));
        t.check(
            (3..=60).contains(&moved) && rest == 0,
            &format!("a click on an icon animates a few frames, then the fence stops drawing ({moved} renders, then {rest})"),
        );
        fx(t, log);
        let frames = perf::count(log, "menu", None, fade);
        t.check(faded && frames >= 2, &format!("a menu fades in over several frames ({frames} renders)"));
        let (lit, texts) = (perf::count(log, "menu", None, hovered), perf::count(log, "menu.text", None, hovered));
        t.check(
            menu_open && lit >= 3 && texts == 0,
            &format!("hovering 5 menu entries redraws the highlight, not the text ({lit} renders, {texts} text passes)"),
        );
        if let Some(h) = settings {
            let (lit, texts, sizes) =
                (n("settings", h, swept), perf::count(log, "settings.text", None, swept), perf::count(log, "measure", None, swept));
            t.check(
                lit >= 2 && texts == 0 && sizes == 0,
                &format!("hovering 8 settings rows redraws the highlight only ({lit} renders, {texts} text passes, {sizes} measures)"),
            );
            let left = n("settings", h, leave);
            t.check(left == 0, &format!("leaving the settings window with nothing highlighted draws nothing ({left} renders)"));
        } else {
            t.check(false, "the settings open");
        }
        let wide =
            |h: HWND| log.iter().filter(|l| l.2 == "load" && l.1 == h.0 as isize && (idle.0..=idle.1).contains(&l.0) && l.3 >= 2.).count();
        let (polls, retries) = (wide(far), wide(gone));
        let ticks = n("load", far, idle) + n("load", gone, idle);
        t.check(
            ticks >= 3 && polls == 0 && retries == 0,
            &format!("polls and retries reload only their own tab ({ticks} loads, {polls} polls and {retries} retries of every tab)"),
        );
    })
}
