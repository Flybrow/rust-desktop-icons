use super::*;
use support::perf;
use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::WS_EX_TOOLWINDOW};

const ALL: [&str; 12] = ["Hover", "Press", "Select", "Launch", "Arrive", "Reorder", "Roll", "Size", "Fade", "Tabs", "Menus", "Photos"];

fn tab(id: u64, title: &str) -> Value {
    json!({"id": id, "title": title, "sort": "Custom"})
}

fn config(on: &[&str]) -> Value {
    let still: Vec<&str> = ALL.into_iter().filter(|m| !on.contains(m)).collect();
    let mut tall = fence(2, (560, 160), (360, 240), json!([tab(2, "Few"), tab(3, "Many")]), json!({}));
    tall["auto_height"] = json!(true);
    let photo = |n: &str| json!({"File": std::env::temp_dir().join(n)});
    let show = json!({"id": 7, "title": "Trip", "media": {"from": [photo("rdi-red.jpg"), photo("rdi-blue.jpg")], "secs": 0}});
    json!({"still": still, "fences": [
        fence(1, (120, 160), (400, 240), json!([tab(1, "One"), tab(6, "Two")]), json!({})),
        tall,
        fence(4, (120, 520), (340, 240), json!([tab(4, "Rolled")]), json!({"rolled": true})),
        fence(5, (560, 560), (340, 240), json!([tab(5, "Ghost")]), json!({"chameleon": true, "custom": ["AutoHeight", "Chameleon"]})),
        fence(7, (960, 160), (320, 240), json!([show]), json!({"borderless": true, "custom": ["AutoHeight", "Borderless"]})),
    ]})
}

fn act(r: &Run, motion: &str) -> (HWND, (f64, f64)) {
    let (one, two) = (r.hwnd(1), r.hwnd(2));
    let half = |h: HWND, right: bool| {
        let (b, y) = (rect(h), title(h).1);
        (b.left + (b.right - b.left) * if right { 3 } else { 1 } / 4, y)
    };
    let (h, before): (HWND, Option<(i32, i32)>) = match motion {
        "Hover" | "Press" | "Select" | "Launch" | "Reorder" => (one, Some(icon(one, 0))),
        "Tabs" => (one, Some(half(one, false))),
        "Size" => (two, Some(half(two, false))),
        "Roll" => (r.hwnd(4), None),
        "Fade" => (r.hwnd(5), None),
        "Photos" => {
            let (h, b) = (r.hwnd(7), rect(r.hwnd(7)));
            (h, Some(((b.left + b.right) / 2, (b.top + b.bottom) / 2)))
        }
        _ => (one, None),
    };
    match before {
        Some(at) => point(at),
        None => away(),
    }
    sleep(900);
    let t0 = perf::now();
    match motion {
        "Hover" => point(icon(one, 1)),
        "Press" | "Select" => click(icon(one, 0)),
        "Launch" => (0..2).for_each(|_| {
            click(icon(one, 0));
            sleep(40);
        }),
        "Arrive" => fs::write(r.data.join("fences").join("1").join("new.txt"), "x").unwrap(),
        "Reorder" => support::drag(icon(one, 0), icon(one, 2)),
        "Tabs" => point(half(one, true)),
        "Size" => point(half(two, true)),
        "Roll" | "Fade" => point(title(h)),
        "Photos" => support::wheel(false),
        _ => {
            let b = rect(one);
            support::right_click((b.right - scale(20), b.bottom - scale(20)));
            sleep(700);
            menu::close();
        }
    }
    sleep(if motion == "Arrive" || motion == "Launch" { 3000 } else { 900 });
    (h, (t0, perf::now()))
}

pub fn clicks(f: &mut Fails) {
    support::animate();
    let mut r = Run::new("clicks", config(&ALL), &[("1/a.txt", "x"), ("1/b.txt", "x"), ("1/c.txt", "x")], &[("RDI_PERF", "1")]);
    r.start();
    let h = r.hwnd(1);
    let t0 = perf::now();
    for k in 0..30 {
        click(icon(h, k % 3));
        sleep(650);
    }
    let span = (t0, perf::now());
    r.quit();
    sleep(300);
    let log = perf::log(&r.data);
    let n = |what: &str| perf::count(&log, what, None, span);
    let (held, dragged) = (n("press.held"), n("drag.enter"));
    check(f, held == 30 && dragged == 0, &format!("30 clicks are 30 clicks, never a drag ({held} presses, {dragged} drags)"));
}

pub fn taps(f: &mut Fails) {
    let single = json!({"click": "Single", "custom": ["Click"]});
    let mut one = fence(1, (120, 160), (400, 240), json!([tab(1, "Taps")]), single);
    one["click"] = json!("Single");
    let ran = "@echo x>>\"%~dp0..\\..\\ran.log\"";
    let mut r = Run::new("taps", json!({"fences": [one]}), &[("1/a.cmd", ran)], &[("RDI_PERF", "1")]);
    r.start();
    let ran = || fs::read_to_string(r.data.join("ran.log")).map_or(0, |t| t.lines().count());
    let (left, top) = (scale(700), scale(200));
    let other = support::window(RECT { left, top, right: left + scale(300), bottom: top + scale(200) }, WS_EX_TOOLWINDOW, vec![]);
    let free = support::free_desktop_spot(&[rect(r.hwnd(1)), rect(other)]);
    let mut results = vec![];
    for (what, spot) in [("the desktop", free), ("another program", None)] {
        let t0 = perf::now();
        let taps = [(true, 0), (false, 0), (true, 250), (false, 60)].map(|(still, held)| {
            match spot {
                Some(p) => click(p),
                None => focus(other),
            }
            sleep(400);
            let (at, before) = (icon(r.hwnd(1), 0), ran());
            point(at);
            sleep(if still { 900 } else { 60 });
            press(true);
            if held > 0 {
                sleep(held);
            }
            press(false);
            let opened = wait(6, || ran() > before);
            sleep(500);
            opened
        });
        results.push((what, taps, (t0, perf::now())));
    }
    support::uncover(other);
    r.quit();
    sleep(300);
    let log = perf::log(&r.data);
    for (what, taps, span) in results {
        let drags = perf::count(&log, "drag.enter", None, span);
        let ok = taps.iter().all(|o| *o) && drags == 0;
        check(f, ok, &format!("a quick tap on an icon opens it while {what} is in front ({taps:?}, {drags} drags)"));
    }
}

fn seen(motion: &str, on: &[&str]) -> (usize, usize) {
    seen_with(motion, config(on))
}

fn seen_with(motion: &str, cfg: Value) -> (usize, usize) {
    let few = [("1/a.cmd", "@exit"), ("1/b.txt", "x"), ("1/c.txt", "x"), ("6/z.txt", "x"), ("2/a.txt", "x")];
    let many: Vec<String> = (0..10).map(|i| format!("3/m{i}.txt")).collect();
    let more = [("4/r.txt", "x"), ("5/g.txt", "x")];
    let files: Vec<(&str, &str)> = few.into_iter().chain(many.iter().map(|p| (p.as_str(), "x"))).chain(more).collect();
    let mut r = Run::new("motion", cfg, &files, &[("RDI_PERF", "1")]);
    away();
    r.start();
    sleep(800);
    let (h, span) = act(&r, motion);
    r.quit();
    sleep(300);
    let log = perf::log(&r.data);
    let count = |what: &str| perf::count(&log, what, (motion != "Menus").then_some(h.0 as isize), span);
    match motion {
        "Menus" => (count("menu"), count("menu")),
        "Roll" | "Size" | "Fade" => (count("frame"), count("frame")),
        _ => (count(&format!("fx.{}", motion.to_lowercase())), count("frame")),
    }
}

pub fn still_windows(f: &mut Fails) {
    support::windows_moves(false);
    let mut chosen = config(&ALL);
    chosen["lively"] = json!(["Hover"]);
    let (hover, asked) = (seen("Hover", &ALL).0, seen_with("Hover", chosen).0);
    let roll = seen("Roll", &ALL).0;
    support::animate();
    let ok = hover == 0 && asked >= 1 && roll >= 5;
    check(
        f,
        ok,
        &format!("Windows without animations stills ours, unless turned on here (hover {hover}, asked for {asked}, roll {roll} frames)"),
    );
}

pub fn switches(f: &mut Fails) {
    support::animate();
    for (name, color) in [("rdi-red.jpg", 0xC8_2828), ("rdi-blue.jpg", 0x28_46C8)] {
        support::film::photo(&std::env::temp_dir().join(name), (320, 240), color).unwrap();
    }
    for m in ALL {
        let (alone, drawn) = (0..3).map(|_| seen(m, &[m])).find(|s| s.1 > 0).unwrap_or_default();
        let (off, _) = seen(m, &ALL.into_iter().filter(|x| *x != m).collect::<Vec<_>>());
        let (none, still) = seen(m, &[]);
        let ok = match m {
            "Menus" => alone > off && alone > none,
            "Roll" | "Size" | "Fade" => alone >= 5 && off * 2 < alone && none <= 3,
            _ => alone >= 1 && drawn >= 1 && off == 0 && none == 0 && still == 0,
        };
        check(
            f,
            ok,
            &format!(
                "the {m} animation has its own switch (alone: {alone}, {drawn} frames; only it off: {off}; all off: {none}, {still} frames)"
            ),
        );
    }
}
