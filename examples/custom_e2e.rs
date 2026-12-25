#[path = "support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, thread, time::Duration};
use support::{app, chord, click, clip, menu, point, quit, rect, right_click, saved, scale, type_text, wait, windows, work};
use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::SetForegroundWindow},
};

fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

struct Run {
    pid: u32,
    data: PathBuf,
    shots: PathBuf,
    fails: Vec<String>,
}

impl Run {
    fn check(&mut self, ok: bool, what: &str) {
        support::verdict(ok, what, &mut self.fails);
    }

    fn fence(&self, id: u64) -> Value {
        support::fence_cfg(&self.data, id)
    }

    fn hwnd(&self, id: u64) -> HWND {
        let f = self.fence(id);
        let (x, y) = (f["x"].as_i64().unwrap_or(0) as i32, f["y"].as_i64().unwrap_or(0) as i32);
        windows(self.pid, "RustDesktopIcons.Fence")
            .into_iter()
            .find(|h| (rect(*h).left - x).abs() < scale(40) && (rect(*h).top - y).abs() < scale(60))
            .unwrap_or_default()
    }

    fn order(&self, id: u64) -> Vec<String> {
        self.fence(id)["tabs"][0]["order"].as_array().map_or(vec![], |a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
    }
}

const CELL: i32 = 104;

fn cell(h: HWND, i: i32, top: i32) -> (i32, i32) {
    let r = rect(h);
    let cols = ((r.right - r.left - scale(14)) / scale(CELL)).max(1);
    (r.left + scale(56) + (i % cols) * scale(CELL), r.top + top + scale(36) + (i / cols) * scale(CELL))
}

fn empty(h: HWND) -> (i32, i32) {
    let r = rect(h);
    (r.right - scale(20), r.bottom - scale(20))
}

fn focus(h: HWND) {
    let _ = unsafe { SetForegroundWindow(h) };
    sleep(300);
}

fn copied() -> Vec<String> {
    clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    sleep(300);
    clip::names()
}

fn copies(name: &str) -> bool {
    clip::clear();
    chord(&[VK_CONTROL, VK_C]);
    wait(2, || clip::names() == [name])
}

fn shown(h: HWND) -> Vec<String> {
    focus(h);
    chord(&[VK_CONTROL, VK_A]);
    let mut n = copied();
    n.sort();
    n
}

fn setup(data: &std::path::Path) {
    let w = work();
    for (id, names) in [(1u64, vec!["a.txt", "b.txt", "c.txt"]), (2, vec!["w.txt", "x.txt", "y.txt", "z.txt"])] {
        let dir = data.join("fences").join(id.to_string());
        fs::create_dir_all(&dir).unwrap();
        names.iter().for_each(|n| fs::write(dir.join(n), "x").unwrap());
    }
    fs::create_dir_all(data.join("fences").join("1").join("Sub")).unwrap();
    let main = json!({"id": 1, "x": w.left + scale(60), "y": w.top + scale(200), "w": scale(340), "h": scale(260), "auto_height": false,
        "borderless": true, "custom": ["Borderless"], "tabs": [{"id": 1, "title": "Main"}]});
    let other = json!({"id": 2, "x": w.left + scale(460), "y": w.top + scale(200), "w": scale(440), "h": scale(300), "auto_height": false,
        "tabs": [{"id": 2, "title": "Other"}]});
    let cfg = json!({"lang": "en", "auto_update": false, "auto_sort": false, "version": env!("CARGO_PKG_VERSION"), "peek_key": null,
        "search_key": null, "type_filter": true, "short": {"on": true, "pins": [{"verb": "copy", "path": ["Pinned copy"]}]},
        "fences": [main, other]});
    fs::write(data.join("config.json"), serde_json::to_vec_pretty(&cfg).unwrap()).unwrap();
}

fn bar_outside(t: &mut Run, h: HWND) {
    let r = rect(h);
    let bar = scale(support::bar_h());
    point(((r.left + r.right) / 2, r.bottom - scale(30)));
    sleep(500);
    point(((r.left + r.right) / 2, r.top + 1));
    let grown = wait(3, || rect(h).top <= r.top - bar + 2);
    let now = rect(h);
    t.check(
        grown && now.bottom == r.bottom,
        &format!("No title area: resting on the top edge shows the bar above the fence ({r:?} -> {now:?})"),
    );
    let first = (r.left + scale(56), r.top + scale(36));
    support::glide(((r.left + r.right) / 2, r.top + 1), first);
    sleep(400);
    t.check(wait(3, || rect(h) == r), "the bar goes away once the mouse moves down to the icons");
    support::press(true);
    support::press(false);
    sleep(400);
    t.check(copies("a.txt"), "the first row is clickable right after the bar was shown");
    point(empty(h));
    sleep(200);
    point((r.left + scale(80), r.top + 1));
    sleep(80);
    point((r.left + scale(80), r.top + scale(60)));
    sleep(600);
    t.check(rect(h) == r, "crossing the edge quickly does not show the bar");
    glued(t, h);
}

fn glued(t: &mut Run, h: HWND) {
    let (r, w, bar) = (rect(h), work(), scale(support::bar_h()));
    point(((r.left + r.right) / 2, r.bottom - scale(30)));
    sleep(400);
    point(((r.left + r.right) / 2, r.top + 1));
    let shown = wait(3, || rect(h).top <= r.top - bar + 2);
    let grab = ((r.left + r.right) / 2, rect(h).top + bar / 2);
    support::drag(grab, (grab.0, grab.1 - (rect(h).top - w.top) - scale(4)));
    sleep(500);
    point(empty(h));
    sleep(300);
    point((w.right - scale(20), w.bottom - scale(20)));
    let flush = wait(3, || rect(h).top == w.top && rect(h).bottom - rect(h).top == r.bottom - r.top);
    let y = t.fence(1)["y"].as_i64();
    t.check(
        shown && flush && y == Some(w.top as i64),
        &format!("a fence without a title area dropped against the top edge stays there once its bar hides ({:?}, y {y:?})", rect(h)),
    );
    let back = rect(h);
    let x = (back.left + back.right) / 2;
    point((x, back.bottom - scale(30)));
    sleep(400);
    point((x, back.top + 1));
    sleep(700);
    support::drag((x, back.top + bar / 2), (x, r.top + bar / 2));
    sleep(500);
    point((w.right - scale(20), w.bottom - scale(20)));
    t.check(wait(3, || rect(h).top == r.top), "the fence moves back below by its body");
}

fn selection(t: &mut Run, main: HWND, other: HWND) {
    click(cell(main, 1, 0));
    sleep(300);
    t.check(copies("b.txt"), "an icon is selected by a click");
    click(empty(other));
    sleep(400);
    focus(main);
    t.check(copied().is_empty(), "a click in another fence clears the selection");
    click(cell(main, 3, 0));
    sleep(300);
    t.check(copies("Sub"), "a folder is selected by a click");
    chord(&[VK_CONTROL, VK_RETURN]);
    let opened = wait(5, || support::explorer("Sub").is_some());
    support::explorer("Sub").iter().for_each(|w| support::close(*w));
    sleep(500);
    focus(main);
    t.check(opened && copied().is_empty(), "opening an icon clears the selection");
    right_click(cell(main, 1, 0));
    let shown = menu::open();
    menu::close();
    sleep(300);
    click(empty(other));
    sleep(400);
    focus(main);
    t.check(shown && copied().is_empty(), "a right-clicked icon is no longer selected once another fence is clicked");
}

fn typing(t: &mut Run, h: HWND) {
    click(empty(h));
    sleep(300);
    type_text("w");
    sleep(500);
    let only = shown(h);
    t.check(only == ["w.txt"], &format!("search as you type: a letter filters the fence at once ({only:?})"));
    focus(h);
    chord(&[VK_ESCAPE]);
    sleep(400);
    t.check(shown(h).len() == 4, "Escape shows every icon again");
}

fn short(t: &mut Run, h: HWND) {
    right_click(cell(h, 0, 0));
    let open = menu::open();
    let entries: Vec<String> = menu::entries().iter().map(|e| e.replace('&', "")).collect();
    menu::close();
    let want = [
        "Open",
        "Open with…",
        "Pinned copy",
        "Open file location",
        "Cut",
        "Copy",
        "Rename",
        "Delete",
        "Change icon…",
        "Properties",
        "More options…",
    ];
    let has = |e: &str| entries.iter().any(|x| x.split('\t').next().unwrap_or("").trim() == e);
    t.check(open && want.iter().all(|e| has(e)) && entries.len() < 20, &format!("the short menu lists its entries only ({entries:?})"));
    right_click(cell(h, 0, 0));
    let picked = menu::open() && menu::pick(&["Pinned copy"]);
    sleep(500);
    t.check(picked && clip::names() == ["a.txt"], "a pinned Windows command runs from the short menu");
    right_click(cell(h, 1, 0));
    let more = menu::open() && menu::pick(&["More options…"]) && wait(3, || menu::entries().len() > 12);
    let hint = menu::entries().iter().any(|e| e.contains("pin it to the short menu"));
    t.check(more && hint, "More options… shows the full Windows menu with a pin hint");
    let props = ["Properties", "Propriétés"].into_iter().find(|p| menu::entries().iter().any(|e| e.replace('&', "") == *p));
    let pinned = props.is_some_and(menu::right_pick) && menu::pick(&["Pin to the short menu"]);
    menu::close();
    let saved_pin = wait(3, || saved(&t.data)["short"]["pins"].as_array().is_some_and(|a| a.len() == 2));
    t.check(pinned && saved_pin, "a right-click on a Windows entry pins it to the short menu");
    point(empty(h));
    sleep(300);
    pinned_icon(t, h);
    for _ in 0..3 {
        let d = windows(t.pid, "#32770");
        d.iter().for_each(|w| support::close(*w));
        sleep(300);
    }
}

const VERB: &str = r"HKCU\Software\Classes\*\shell\RdiE2EIcon";
const VERB_NAME: &str = "RDI icon verb";

fn pinned_icon(t: &mut Run, h: HWND) {
    use support::apps::reg;
    reg(&["add", VERB, "/v", "MUIVerb", "/d", VERB_NAME, "/f"]);
    reg(&["add", VERB, "/v", "Icon", "/d", r"%SystemRoot%\System32\shell32.dll,3", "/t", "REG_EXPAND_SZ", "/f"]);
    reg(&["add", &format!(r"{VERB}\command"), "/ve", "/d", "cmd /c exit", "/f"]);
    sleep(500);
    right_click(cell(h, 1, 0));
    let more = menu::open() && menu::pick(&["More options…"]) && wait(3, || menu::entries().len() > 12);
    let pinned = more && menu::right_pick(VERB_NAME) && menu::pick(&["Pin to the short menu"]);
    menu::close();
    sleep(500);
    right_click(cell(h, 1, 0));
    let icon = menu::open() && wait(2, || menu::iconed(VERB_NAME) == Some(true));
    t.check(pinned && icon, "a Windows entry pinned to the short menu keeps its icon");
    let faces = t.data.join("pins");
    let ran = fs::remove_dir_all(&faces).is_ok() && menu::pick(&[VERB_NAME]) && wait(5, || faces.is_dir());
    sleep(500);
    right_click(cell(h, 1, 0));
    let back = menu::open() && wait(2, || menu::iconed(VERB_NAME) == Some(true));
    menu::close();
    reg(&["delete", VERB, "/f"]);
    t.check(ran && back, &format!("a command pinned before its icon was kept gets it once it is used ({ran} {back})"));
}

fn listed() -> Vec<String> {
    let l = menu::level(1);
    if l.first().is_some_and(|f| f != "…") { l } else { vec![] }
}

fn slow_apps(t: &mut Run, h: HWND) {
    let started = std::time::Instant::now();
    right_click(cell(h, 0, 0));
    let open = menu::open();
    let ms = started.elapsed().as_millis();
    let hovered = open && menu::pick(&["Open with"]);
    let waiting = menu::level(1);
    let filled = wait(6, || listed().len() >= 2);
    let apps = listed();
    menu::close();
    t.check(
        hovered && ms < 1500 && filled,
        &format!("the icon menu opens at once while Windows looks for the apps ({ms} ms, {waiting:?} then {apps:?})"),
    );
    right_click(cell(h, 0, 0));
    let first = menu::open();
    menu::close();
    sleep(3500);
    right_click(cell(h, 0, 0));
    let again = menu::open();
    menu::close();
    t.check(first && again, "closing the menu before the apps arrive leaves nothing behind");
}

fn open_with(t: &mut Run, h: HWND, fake: &support::apps::Apps) {
    let _ = std::process::Command::new("taskkill").args(["/f", "/im", "explorer.exe"]).output();
    sleep(2000);
    right_click(cell(h, 0, 0));
    let open = menu::open();
    let entry = menu::entries().into_iter().find(|e| e.starts_with("Open with")).unwrap_or_default();
    let hovered = open && menu::pick(&[entry.as_str()]);
    let apps = wait(6, || listed().len() >= 2);
    let listed = listed();
    let choose = listed.last().is_some_and(|l| l.starts_with("Choose another app"));
    let launched = apps
        && choose
        && menu::pick(&[entry.as_str(), listed[0].as_str()])
        && wait(8, || fake.ran() || !support::apps::opened().is_empty());
    let dir = env::var("SHOTS").map(PathBuf::from).unwrap_or_else(|_| t.shots.clone());
    support::capture(&work(), &dir.join("open-with-no-explorer.bmp"));
    menu::close();
    support::apps::opened().iter().for_each(|w| support::close(*w));
    for im in ["OpenWith.exe", "notepad.exe"] {
        let _ = std::process::Command::new("taskkill").args(["/f", "/im", im]).output();
    }
    t.check(hovered && launched, &format!("without Explorer, Open with lists the apps ({listed:?}) and opens the file with the first one"));
    let _ = std::process::Command::new("explorer.exe").spawn();
    sleep(4000);
    support::explorer_restarted(t.pid);
}

fn icon_box(h: HWND, at: (i32, i32)) -> (i32, i32, i32, i32) {
    let r = rect(h);
    let (x, y) = (at.0 - r.left, at.1 - r.top);
    (x - scale(14), y - scale(14), x + scale(14), y + scale(14))
}

fn ok(pid: u32) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SendMessageW};
    let Some(d) = support::poll(4, || windows(pid, "#32770").into_iter().find(|w| unsafe { IsWindowVisible(*w) }.as_bool())) else {
        return false;
    };
    sleep(400);
    let list = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowExW(Some(d), None, windows::core::w!("ListBox"), None) };
    if let Ok(l) = list {
        unsafe {
            SendMessageW(l, windows::Win32::UI::WindowsAndMessaging::LB_SETCURSEL, Some(windows::Win32::Foundation::WPARAM(1)), None)
        };
    }
    sleep(300);
    support::push_button(d, 1)
}

fn calm(h: HWND) {
    click(empty(h));
    point((work().right - scale(20), work().bottom - scale(20)));
    sleep(700);
}

fn icons(t: &mut Run, h: HWND) {
    let at = cell(h, 2, scale(support::bar_h()));
    calm(h);
    let before = support::dump::region(&t.shots, 2, icon_box(h, at));
    right_click(at);
    let picked = menu::open() && menu::pick(&["Change icon…"]);
    sleep(600);
    let dialog = ok(t.pid);
    let faced = wait(4, || saved(&t.data)["faces"].as_array().is_some_and(|f| f.len() == 1));
    let file = saved(&t.data)["faces"][0]["path"].as_str().unwrap_or("").to_lowercase();
    println!("      saved icon: {}", saved(&t.data)["faces"]);
    t.check(picked && dialog && faced && file.ends_with("y.txt"), &format!("Change icon… saves the picked icon ({file})"));
    calm(h);
    t.check(wait(4, || support::dump::region(&t.shots, 2, icon_box(h, at)) != before), "the fence draws the new icon");
    right_click(at);
    let restored = menu::open() && menu::pick(&["Restore the original icon"]);
    t.check(
        restored && wait(4, || saved(&t.data)["faces"].as_array().is_none_or(|f| f.is_empty())),
        "Restore the original icon removes it",
    );
    calm(h);
    t.check(wait(4, || support::dump::region(&t.shots, 2, icon_box(h, at)) == before), "and the original icon is drawn again");
}

fn spot(t: &Run, h: HWND, i: i32, bar: i32) -> Vec<u32> {
    let (r, (x, y), s) = (rect(h), cell(h, i, bar), scale(24));
    support::dump::region(&t.shots, 2, (x - r.left - s, y - r.top - s, x - r.left + s, y - r.top + s))
}

fn live_icons(t: &mut Run, h: HWND, bar: i32) {
    let names = |t: &Run| t.order(2).into_iter().filter(|n| !n.starts_with('|')).collect::<Vec<_>>();
    let at = |t: &Run, n: &str| t.order(2).iter().position(|o| o == n);
    let (o, first) = (t.order(2), spot(t, h, 0, bar));
    let Some(last) = o.iter().rposition(|n| !n.starts_with('|')) else { return t.check(false, "an icon to drag") };
    let name = o[last].clone();
    point(cell(h, last as i32, bar));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(cell(h, last as i32, bar), cell(h, 0, bar));
    sleep(500);
    t.check(spot(t, h, 0, bar) != first && t.order(2) == o, "a dragged icon takes its new place while the button is still down");
    chord(&[VK_ESCAPE]);
    support::press(false);
    sleep(800);
    t.check(t.order(2) == o, "Escape cancels the move");
    let before = names(t);
    support::drag(cell(h, last as i32, bar), cell(h, 0, bar));
    let moved = wait(3, || at(t, &name) == Some(0));
    t.check(moved && names(t).len() == before.len(), &format!("dropping an icon on the first cell puts it first ({:?})", t.order(2)));
}

fn gaps(t: &mut Run, h: HWND) {
    let bar = scale(support::bar_h());
    right_click(cell(h, 1, bar));
    let picked = menu::open() && menu::pick(&["Insert", "Empty space"]);
    t.check(picked && wait(3, || t.order(2).iter().any(|n| n == "|space|1")), "Insert > Empty space adds a gap before the icon");
    t.check(t.fence(2)["tabs"][0]["sort"] == "Custom", "inserting a gap switches the tab to its own order");
    sleep(800);
    click(cell(h, 1, bar));
    sleep(300);
    t.check(copied().is_empty(), "the gap takes the icon's place: clicking there selects no file");
    click(cell(h, 2, bar));
    sleep(300);
    t.check(copies("x.txt"), "the icon moved one cell further");
    right_click(cell(h, 0, bar));
    let line = menu::open() && menu::pick(&["Insert", "Separator"]);
    t.check(line && wait(3, || t.order(2).first().is_some_and(|n| n == "|line|2")), "Insert > Separator adds a separator");
    sleep(800);
    let (first, before) = (spot(t, h, 0, bar), t.order(2));
    point(cell(h, 0, bar));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(cell(h, 0, bar), cell(h, 4, bar));
    sleep(400);
    t.check(spot(t, h, 0, bar) != first && t.order(2) == before, "a dragged separator moves while the button is still down");
    support::press(false);
    sleep(800);
    let o = t.order(2);
    let at = o.iter().position(|n| n == "|line|2");
    t.check(at == Some(4), &format!("a separator dropped on a cell takes its place ({o:?})"));
    point(cell(h, 4, bar));
    sleep(150);
    support::press(true);
    sleep(150);
    support::glide(cell(h, 4, bar), cell(h, 1, bar));
    sleep(300);
    let _ = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(h, windows::Win32::UI::WindowsAndMessaging::WM_CANCELMODE, None, None)
    };
    support::press(false);
    sleep(800);
    let kept = t.order(2);
    t.check(kept == o, &format!("a drag cut short by another window (Alt+Tab, a message) changes nothing ({kept:?})"));
    let r = rect(h);
    let away = ((r.left + r.right) / 2, r.top - scale(60));
    point(away);
    sleep(600);
    let here = spot(t, h, 4, bar);
    support::drag(cell(h, 4, bar), away);
    sleep(800);
    t.check(t.order(2) == o && spot(t, h, 4, bar) == here, "a separator dropped outside the fence slides back to its place");
    click(cell(h, 1, bar));
    sleep(300);
    chord(&[VK_DELETE]);
    t.check(wait(3, || !t.order(2).iter().any(|n| n == "|space|1")), "Delete removes a selected gap");
    let left: Vec<String> = t.order(2).into_iter().filter(|n| n.starts_with('|')).collect();
    let at = (0..6).find(|i| {
        click(cell(h, *i, bar));
        sleep(200);
        copied().is_empty()
    });
    if let Some(i) = at {
        right_click(cell(h, i, bar));
        let removed = menu::open() && menu::pick(&["Remove"]);
        t.check(removed && wait(3, || t.order(2).iter().all(|n| !n.starts_with('|'))), &format!("a gap's menu removes it ({left:?})"));
    } else {
        t.check(false, "the separator is found again");
    }
    t.check(fs::read_dir(t.data.join("fences").join("2")).map_or(0, |d| d.count()) == 4, "gaps never touch the files");
    live_icons(t, h, bar);
}

fn main() {
    let root = env::temp_dir().join(format!("rdi-custom-{}", std::process::id()));
    let (data, shots) = (root.join("RustDesktopIcons"), root.join("dumps"));
    fs::create_dir_all(&shots).unwrap();
    setup(&data);
    let mut child = app(&root, &[("RDI_TOP", "1"), ("RDI_SLOW_APPS", "2500"), ("RDI_DUMP", shots.to_str().unwrap())], &[]);
    let mut t = Run { pid: child.id(), data, shots, fails: vec![] };
    t.check(wait(10, || support::fences(t.pid).len() == 2), "two fences shown");
    sleep(1200);
    let (main, other) = (t.hwnd(1), t.hwnd(2));
    if main.is_invalid() || other.is_invalid() {
        t.check(false, "fences found");
    } else {
        bar_outside(&mut t, main);
        selection(&mut t, main, other);
        typing(&mut t, other);
        short(&mut t, main);
        icons(&mut t, other);
        gaps(&mut t, other);
        let fake = support::apps::Apps::new();
        slow_apps(&mut t, main);
        open_with(&mut t, main, &fake);
    }
    quit(&mut child);
    let _ = fs::remove_dir_all(&root);
    if t.fails.is_empty() {
        println!("CUSTOM E2E OK");
    } else {
        println!("{} check(s) failed", t.fails.len());
        std::process::exit(1);
    }
}
