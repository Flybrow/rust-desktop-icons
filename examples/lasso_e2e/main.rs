#[path = "../support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::{fs, time::Instant};
use support::{
    chord, class, click, cover, desk, drag, drawn, fences, glide, hold, hop, menu, perf, point, poll, rect, right, right_drag, run::*,
    scale, settings, type_text, uncover, usage::share, wait, window, windows, work,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Gdi::{CreateRectRgn, SetWindowRgn},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows::core::BOOL;

const SCENES: [Scene; 12] = [
    ("empty", empty),
    ("around", around),
    ("kinds", kinds),
    ("gone", gone),
    ("nothing", nothing),
    ("left", left),
    ("menus", menus),
    ("swapped", swapped),
    ("asleep", asleep),
    ("cost", cost),
    ("option", option),
    ("explorer", explorer),
];
const PILL: &str = "RustDesktopIcons.Offer";
const SETTINGS: [VIRTUAL_KEY; 4] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_F10];

type Point = (i32, i32);

struct Desk {
    run: Run,
    pid: u32,
    names: Vec<String>,
}

fn place(x: i32, y: i32) -> Point {
    let w = work();
    (w.left + scale(x), w.top + scale(y))
}

fn shape() -> RECT {
    let ((left, top), (right, bottom)) = (place(460, 160), place(880, 460));
    RECT { left, top, right, bottom }
}

fn ends(r: RECT) -> (Point, Point) {
    ((r.left, r.top), (r.right, r.bottom))
}

fn inside(r: &RECT, (x, y): Point) -> bool {
    (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
}

fn same(a: &RECT, b: &RECT) -> bool {
    [(a.left, b.left), (a.top, b.top), (a.right, b.right), (a.bottom, b.bottom)].iter().all(|(x, y)| (x - y).abs() <= 2)
}

impl Desk {
    fn new(tag: &str, n: usize, extra: Value) -> Desk {
        let names: Vec<String> = (1..=n).map(|i| format!("rdie2e-{tag}-{i}-{}.rdie2e", std::process::id())).collect();
        names.iter().for_each(|n| fs::write(desk::desktop().join(n), "x").unwrap());
        let one = fence(1, (1120, 480), (300, 200), json!([{"id": 1, "title": "F"}]), json!({}));
        let mut cfg = json!({"keep_on_desktop": true, "settings_key": {"mods": 7, "vk": 121}, "fences": [one]});
        cfg.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let mut run = Run::new(tag, cfg, &[], &[("RDI_REAL_DESKTOP", "1"), ("RDI_PERF", "1")]);
        let pid = run.start();
        desk::follow(pid);
        wait(8, || desk::spots(&names).len() == n);
        let at = |i: usize| place(520 + (i as i32 % 3) * 100, 200 + (i as i32 / 3) * 110);
        desk::put(&names.iter().enumerate().map(|(i, n)| (n.clone(), at(i))).collect::<Vec<_>>());
        sleep(800);
        Desk { run, pid, names }
    }

    fn pills(&self) -> Vec<HWND> {
        windows(self.pid, PILL).into_iter().filter(|h| drawn(*h)).collect()
    }

    fn draw(&self, (from, to): (Point, Point)) -> Option<HWND> {
        right_drag(from, to);
        poll(2, || self.pills().first().copied())
    }

    fn quiet(&self) -> bool {
        !wait(1, || !self.pills().is_empty())
    }

    fn made(&self) -> Value {
        let all = support::saved(&self.run.data)["fences"].as_array().cloned().unwrap_or_default();
        all.into_iter().find(|f| f["id"] != 1).unwrap_or_default()
    }

    fn end(mut self) {
        self.run.quit();
        self.names.iter().for_each(|n| _ = fs::remove_file(desk::desktop().join(n)));
    }
}

fn part(h: HWND, main: bool) -> Point {
    let r = rect(h);
    (if main { r.left + scale(40) } else { r.right - scale(17) }, (r.top + r.bottom) / 2)
}

fn undone(d: &Desk) -> bool {
    chord(&[VK_CONTROL, VK_Z]);
    wait(4, || fences(d.pid).len() == 1)
}

fn empty(f: &mut Fails) {
    let d = Desk::new("empty", 0, json!({}));
    let (r, (a, b)) = (shape(), ends(shape()));
    let pill = d.draw((a, b));
    let near = pill.map(rect).is_some_and(|p| (p.left - b.0).abs() < scale(220) && (p.top - b.1).abs() < scale(60));
    check(f, near, "a box drawn on the desktop offers to create a fence, next to the mouse");
    if let Some(h) = pill {
        point(part(h, true));
        sleep(700);
        let outline = d.pills().into_iter().filter(|w| *w != h).map(rect).next();
        check(f, outline.is_some_and(|o| same(&o, &r)), "resting on the button shows where the fence will be");
        click(part(h, true));
        let made = wait(3, || fences(d.pid).iter().any(|x| same(x, &r)));
        check(f, made && wait(2, || d.pills().is_empty()), "a click creates the fence where the box was drawn, with its size");
        check(f, undone(&d), "it has the keyboard: Ctrl+Z takes it away at once");
        d.draw((a, b)).into_iter().for_each(|h| click(part(h, true)));
        let asked = wait(3, || windows(d.pid, "Edit").len() == 1);
        type_text("Work");
        chord(&[VK_CONTROL, VK_Z]);
        sleep(600);
        check(f, asked && fences(d.pid).len() == 2, "once something is typed, Ctrl+Z only takes the letters back");
        type_text("Work");
        chord(&[VK_RETURN]);
        check(f, wait(4, || d.made()["tabs"][0]["title"] == "Work"), "the name of the new fence is typed at once");
        check(f, undone(&d) || undone(&d), "and undone with it");
    }
    let w = work();
    let whole = |p: RECT| p.left >= w.left && p.top >= w.top && p.right <= w.right && p.bottom <= w.bottom;
    let corner = d.draw((place(700, 300), (w.right - 2, w.bottom - 2)));
    check(f, corner.map(rect).is_some_and(whole), "drawn into the corner of the screen, the button stays whole on it");
    let up = d.draw((b, a)).map(rect);
    check(f, up.is_some_and(|p| p.bottom <= a.1), "a box drawn upwards shows the button above the mouse, out of the box");
    d.end();
}

fn around(f: &mut Fails) {
    let d = Desk::new("around", 3, json!({}));
    let at = desk::spots(&d.names);
    let of = |k: fn(&Point) -> i32| (at.iter().map(k).min().unwrap_or(0), at.iter().map(k).max().unwrap_or(0));
    let ((x0, x1), (y0, y1)) = (of(|p| p.0), of(|p| p.1));
    let r = RECT { left: x0 - scale(30), top: y0 - scale(24), right: x1 + scale(120), bottom: y1 + scale(110) };
    let (a, b) = ends(r);
    let pill = d.draw((b, a));
    check(f, at.len() == 3 && pill.is_some(), "a box around three icons offers to create a fence");
    pill.into_iter().for_each(|h| click(part(h, true)));
    let pins = || d.made()["tabs"][0]["pins"].as_array().map_or(0, Vec::len);
    let inside = wait(8, || pins() == 3 && desk::hidden(&d.names) == 3);
    check(f, inside, &format!("the icons inside the box go into the new fence ({} pinned, {} hidden)", pins(), desk::hidden(&d.names)));
    let new = fences(d.pid).into_iter().find(|n| (n.left - r.left).abs() <= 2 && (n.top - r.top).abs() <= 2);
    let holds = new.is_some_and(|n| n.right - n.left >= 3 * scale(90) && n.bottom - n.top >= scale(110));
    check(f, holds, &format!("the fence starts where the box does and shows its three icons ({new:?} for {r:?})"));
    let back = undone(&d) && wait(5, || desk::hidden(&d.names) == 0);
    check(f, back, "Ctrl+Z puts the icons back on the desktop");
    d.end();
}

fn kinds(f: &mut Fails) {
    let d = Desk::new("kinds", 1, json!({}));
    let r = shape();
    let pill = d.draw((ends(r).1, ends(r).0));
    pill.into_iter().for_each(|h| click(part(h, false)));
    let open = pill.is_some() && menu::open();
    let list: Vec<String> = menu::entries().into_iter().filter(|e| !e.is_empty()).collect();
    check(
        f,
        open && list.len() == 5 && !list.iter().any(|e| e.starts_with("Icons")),
        &format!("the arrow lists the five other kinds ({list:?})"),
    );
    let picked = open && menu::pick(&["Note"]);
    let note = wait(4, || fences(d.pid).iter().any(|x| same(x, &r)) && !d.made()["tabs"][0]["note"].is_null());
    check(f, picked && note, "the kind chosen there is created where the box was drawn");
    type_text("Hi");
    let text = wait(5, || d.made()["tabs"][0]["note"] == json!("Hi"));
    check(f, text, &format!("and what is typed at once goes into it ({})", d.made()["tabs"][0]["note"]));
    let aside = wait(5, || desk::spots(&d.names).first().is_some_and(|p| !inside(&r, *p)));
    check(f, aside, &format!("an icon left under it moves aside ({:?})", desk::spots(&d.names)));
    d.end();
}

fn gone(f: &mut Fails) {
    let d = Desk::new("gone", 0, json!({}));
    let ends = ends(shape());
    let shown = d.draw(ends).is_some();
    let t = Instant::now();
    let away = wait(9, || d.pills().is_empty());
    let s = t.elapsed().as_millis();
    check(f, shown && away && (3000..7000).contains(&s), &format!("left alone, the button goes away by itself ({s} ms)"));
    if let Some(h) = d.draw(ends) {
        point(part(h, true));
        sleep(6000);
        let kept = d.pills().contains(&h);
        point(place(300, 600));
        check(f, kept && wait(4, || d.pills().is_empty()), "it stays while the mouse is on it, and goes once the mouse left");
    }
    let shown = d.draw(ends).is_some();
    click(place(300, 600));
    check(f, shown && wait(1, || d.pills().is_empty()), "a click elsewhere on the desktop closes it");
    let shown = d.draw(ends).is_some();
    let (left, top) = place(200, 500);
    let other = window(RECT { left, top, right: left + scale(200), bottom: top + scale(120) }, WS_EX_TOPMOST, vec![]);
    let still = !d.pills().is_empty();
    click((left + scale(100), top + scale(60)));
    let (closed, fronted) = (wait(1, || d.pills().is_empty()), support::front() == other);
    check(
        f,
        shown && closed && fronted,
        &format!("a window that comes to the front closes it (still there before {still}, closed {closed}, in front {fronted})"),
    );
    uncover(other);
    d.end();
}

fn nothing(f: &mut Fails) {
    let d = Desk::new("nothing", 1, json!({}));
    let (a, b) = ends(shape());
    right_drag(place(700, 340), place(724, 366));
    check(f, d.quiet(), "a box too small to be a fence offers nothing");
    shut();
    point(a);
    sleep(150);
    right(true);
    glide(a, b);
    hold(VK_ESCAPE, true);
    hold(VK_ESCAPE, false);
    sleep(200);
    right(false);
    check(f, d.quiet() && released(), "nor a box given up with Escape");
    shut();
    if let Some(p) = desk::spots(&d.names).first().copied() {
        let from = (p.0 + scale(38), p.1 + scale(24));
        drag(from, (from.0 + scale(200), from.1 + scale(110)));
        let moved = wait(3, || desk::spots(&d.names).first().is_some_and(|q| *q != p));
        check(f, moved && d.quiet(), "nor an icon dragged to another place");
    }
    d.end();
}

unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
    if unsafe { IsWindowVisible(h) }.as_bool() {
        unsafe { &mut *(lp.0 as *mut Vec<HWND>) }.push(h);
    }
    true.into()
}

fn tops() -> Vec<HWND> {
    let mut all: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all
}

fn menu_of_windows(before: &[HWND]) -> bool {
    let menu = |h: &HWND| !before.contains(h) && ["#32768", "Microsoft.UI.Content.PopupWindowSiteBridge"].contains(&class(*h).as_str());
    wait(3, || tops().iter().any(menu))
}

fn shut() {
    chord(&[VK_ESCAPE]);
    chord(&[VK_ESCAPE]);
    sleep(400);
}

fn released() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().all(|k| unsafe { GetAsyncKeyState(k.0 as i32) } >= 0)
}

fn all_around(d: &Desk) -> (Point, Point) {
    let at = desk::spots(&d.names);
    let of = |k: fn(&Point) -> i32| (at.iter().map(k).min().unwrap_or(0), at.iter().map(k).max().unwrap_or(0));
    let ((x0, x1), (y0, y1)) = (of(|p| p.0), of(|p| p.1));
    ((x1 + scale(120), y1 + scale(110)), (x0 - scale(30), y0 - scale(24)))
}

fn left(f: &mut Fails) {
    let d = Desk::new("left", 3, json!({}));
    let (a, b) = all_around(&d);
    drag(a, b);
    let n = desk::picked();
    check(f, n == 3 && d.quiet(), &format!("the left button only selects the icons, as Windows does ({n} selected)"));
    click(place(300, 600));
    sleep(600);
    let shown = d.draw((a, b)).is_some();
    let n = desk::picked();
    check(f, shown && n == 3 && released(), &format!("the right one selects them too, and offers a fence ({n} selected)"));
    let before = tops();
    check(f, shown && !menu_of_windows(&before), "without the menu of Windows");
    click(place(300, 600));
    sleep(600);
    drag(a, b);
    check(f, d.quiet(), "a box drawn with the left button after that offers nothing either");
    d.end();
}

fn menus(f: &mut Fails) {
    let d = Desk::new("menus", 1, json!({}));
    let click_right = |p: Point| {
        point(p);
        sleep(200);
        let before = tops();
        right(true);
        right(false);
        let shown = menu_of_windows(&before);
        shut();
        shown
    };
    let shown = (0..3).filter(|_| click_right(place(700, 420))).count();
    check(
        f,
        shown == 3 && released() && d.quiet(),
        &format!("a right click on the desktop still opens the menu of Windows ({shown} of 3)"),
    );
    let before = tops();
    right_drag(place(700, 420), place(712, 430));
    check(f, menu_of_windows(&before) && d.quiet(), "so does one whose mouse slipped a little");
    shut();
    let before = tops();
    hold(VK_SHIFT, true);
    sleep(100);
    point(place(700, 420));
    right(true);
    right(false);
    sleep(200);
    hold(VK_SHIFT, false);
    let old = wait(3, || tops().iter().any(|h| !before.contains(h) && class(*h) == "#32768"));
    shut();
    check(f, old && released() && d.quiet(), "with Shift held, it opens the full menu of Windows, as before");
    let icon = || desk::spots(&d.names).first().map(|p| (p.0 + scale(38), p.1 + scale(24)));
    check(f, icon().is_some_and(click_right), "and one on an icon");
    if let Some(from) = icon() {
        let before = tops();
        right_drag(from, (from.0 + scale(200), from.1 + scale(140)));
        check(f, menu_of_windows(&before) && d.quiet(), "an icon dragged with the right button asks what to do with it, as before");
        shut();
    }
    d.end();
}

fn swapped(f: &mut Fails) {
    let d = Desk::new("swapped", 0, json!({}));
    let (a, b) = ends(shape());
    let _ = unsafe { SwapMouseButton(true) };
    sleep(500);
    drag(a, b);
    let shown = wait(2, || !d.pills().is_empty());
    let up = released();
    let _ = unsafe { SwapMouseButton(false) };
    check(f, shown && up, "with the buttons of the mouse swapped, the other one draws the fence");
    click(place(300, 600));
    d.end();
}

fn whole() -> HWND {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let over = cover(RECT { left: 0, top: 0, right: m(SM_CXSCREEN), bottom: m(SM_CYSCREEN) });
    unsafe { _ = SetForegroundWindow(over) };
    over
}

fn cost(f: &mut Fails) {
    let mut n = 0;
    let mut stir = || {
        let t = Instant::now();
        while t.elapsed().as_secs() < 5 {
            hop(&[place(500 + n % 300, 200 + n % 200)], 1);
            n += 1;
        }
    };
    let d = Desk::new("costoff", 0, json!({"lasso": false}));
    sleep(2000);
    let off = share(d.pid, &mut stir);
    d.end();
    let d = Desk::new("cost", 0, json!({}));
    sleep(2000);
    let seen = share(d.pid, &mut stir);
    let over = whole();
    sleep(3000);
    let hidden = share(d.pid, &mut stir);
    uncover(over);
    check(
        f,
        seen < 5. && hidden < 1.,
        &format!(
            "following the mouse costs next to nothing ({seen:.2} % of one core for {} moves a second, {off:.2} % with the option off, {hidden:.2} % without the desktop)",
            n / 15
        ),
    );
    d.end();
}

fn asleep(f: &mut Fails) {
    let d = Desk::new("asleep", 0, json!({}));
    sleep(1500);
    for half in [false, true] {
        let over = whole();
        if half {
            let w = work();
            let _ = unsafe { SetWindowRgn(over, Some(CreateRectRgn(0, 0, w.right / 2, w.bottom)), true) };
        }
        sleep(3000);
        uncover(over);
        sleep(3000);
    }
    check(f, d.draw(ends(shape())).is_some(), "once a window that hid the whole desktop is gone, a box offers a fence");
    let data = d.run.data.clone();
    d.end();
    let lines = perf::log(&data);
    let marks: Vec<&str> = lines.iter().filter(|l| l.1 == 2 && l.2.starts_with("mouse.")).map(|l| l.2.as_str()).collect();
    check(
        f,
        marks == ["mouse.on", "mouse.off", "mouse.on", "mouse.off", "mouse.on"],
        &format!("the mouse is only watched while the desktop is seen and no program fills a screen ({marks:?})"),
    );
    let looks: Vec<f64> = lines.iter().filter(|l| l.2 == "lasso.bare").map(|l| l.3).collect();
    check(f, !looks.is_empty() && looks.iter().all(|ms| *ms < 100.), &format!("what is under the mouse is known at once ({looks:.0?} ms)"));
}

fn option(f: &mut Fails) {
    let d = Desk::new("option", 0, json!({"lasso": false}));
    let ends = ends(shape());
    let before = tops();
    right_drag(ends.0, ends.1);
    check(f, d.quiet() && menu_of_windows(&before), "turned off in the settings, a box offers nothing and Windows shows its menu");
    shut();
    chord(&SETTINGS);
    let set = settings::set(d.pid, &d.run.data, ("Desktop", "Create a fence by drawing a box"), None);
    let on = support::saved(&d.run.data)["lasso"] == true;
    check(f, set && on && d.draw(ends).is_some(), "turned on again, it offers a fence at once");
    d.end();
}

fn explorer(f: &mut Fails) {
    let d = Desk::new("explorer", 0, json!({}));
    desk::stop_explorer();
    let up = desk::explorer_back();
    sleep(4000);
    let mut shown = None;
    for _ in 0..3 {
        shown = shown.or_else(|| d.draw(ends(shape())));
    }
    check(f, up && shown.is_some(), "it still works after Explorer restarted");
    d.end();
}

fn main() {
    scenes("LASSO", &SCENES);
}
