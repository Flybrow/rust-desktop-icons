use super::*;

const FILM: &str = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";

fn pane(r: &Run, h: HWND) -> Option<RECT> {
    let b = rect(h);
    let inside = |p: &RECT| p.left >= b.left - 2 && p.right <= b.right + 2 && p.top >= b.top - 2 && p.bottom <= b.bottom + 2;
    windows(0, PANE).into_iter().map(rect).find(inside).filter(|_| r.pid() != 0)
}

fn key(h: HWND, i: i32) {
    let (b, bar) = (rect(h), scale(support::bar_h()));
    let (y, end) = (b.top + bar / 2, (b.left + b.right) / 2);
    glide((b.left + scale(80), y), (end - bar * i + bar / 2, y));
    sleep(250);
    support::press(true);
    support::press(false);
    sleep(900);
}

pub fn page(f: &mut Fails) {
    if !online("www.youtube.com") {
        return;
    }
    let tabs = json!([media(1, "Bunny", json!([link(FILM)]), quiet()), {"id": 2, "title": "Files"}]);
    let one = |id: u64, title: &str| json!([media(id, title, json!([link(FILM)]), quiet())]);
    let fences = json!([
        fence(1, (120, 120), (480, 304), tabs, bare()),
        fence(3, (120, 560), (180, 150), one(3, "Small"), bare()),
        fence(4, (860, 120), (480, 304), one(4, "Second"), bare())
    ]);
    let browsed = std::env::temp_dir().join("rdi-browsed.txt");
    let mut r = start("page", fences, &[("RDI_BROWSE", &browsed.to_string_lossy())]);
    let h = r.hwnd(1);
    check(f, wait(40, || pane(&r, h).is_some()), "a YouTube video is shown");
    let other = r.hwnd(4);
    sleep(2500);
    check(f, pane(&r, other).is_none(), "a second one waits for a click");
    let named = || support::class(support::front());
    let desk = unsafe { FindWindowW(windows::core::w!("Progman"), None) }.unwrap_or_default();
    let last = || support::class(unsafe { GetLastActivePopup(desk) });
    let t = std::time::Instant::now();
    click(center(h));
    let taken = wait(4, || named() == PANE).then(|| t.elapsed().as_millis());
    sleep(300);
    let forgot = wait(3, || last() != PANE).then(|| t.elapsed().as_millis());
    support::show_desktop();
    let shown = wait(3, || matches!(named().as_str(), "Progman" | "WorkerW"));
    let said = format!("the keyboard taken after {taken:?} ms, the player forgotten after {forgot:?} ms, now {}", named());
    check(f, shown, &format!("Win+D shows the desktop after a click in the player ({said})"));
    support::show_desktop();
    sleep(700);
    let (b, gap) = (rect(h), scale(40));
    let aside = support::cover(RECT { left: b.right + gap, top: b.bottom + gap, right: b.right + gap * 5, bottom: b.bottom + gap * 3 });
    click(center(aside));
    let front = || support::front() == aside;
    let before = wait(3, front);
    click(center(h));
    sleep(700);
    check(f, before && front(), &format!("a click in the player leaves the keyboard to the program in front (now {})", named()));
    support::uncover(aside);
    let body = |h: HWND| {
        let (b, grip) = (rect(h), scale(5));
        RECT { left: b.left + grip, top: b.top + scale(support::bar_h()) + grip, right: b.right - grip, bottom: b.bottom - grip }
    };
    check(f, pane(&r, h).is_some_and(|p| same(p, body(h))), "under the title of its fence, never over it");
    let home = rect(h);
    support::drag((home.left + scale(60), home.top + scale(15)), (home.left + scale(160), home.top + scale(65)));
    let near = |a: RECT, b: RECT| (a.left - b.left).abs() < 3 && (a.top - b.top).abs() < 3;
    check(f, !near(rect(h), home) && wait(3, || pane(&r, h).is_some_and(|p| same(p, body(h)))), "it follows its fence");
    let b = rect(h);
    stretch(h, (100, 60));
    check(f, rect(h).right > b.right + scale(50) && wait(3, || pane(&r, h).is_some_and(|p| same(p, body(h)))), "and its size");
    let home = rect(h);
    let part = |k: i32| (home.left + (home.right - home.left) * k / 4, home.top + scale(15));
    click(part(3));
    check(f, wait(4, || pane(&r, h).is_none()), "another tab hides it");
    click(part(1));
    check(f, wait(30, || pane(&r, h).is_some()), "its own tab brings it back");
    key(h, 2);
    check(f, wait(3, || topmost(h)), "the pin of the title detaches it");
    check(f, wait(3, || pane(&r, h).is_some_and(|p| same(p, body(h)))), "the video goes with it");
    key(h, 2);
    let screen = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let whole = |h: HWND| (rect(h).right - rect(h).left, height(rect(h))) == screen;
    check(f, wait(3, || whole(h)), "the button of the title fills the screen");
    check(f, wait(4, || pane(&r, h).is_some_and(|p| height(p) == screen.1)), "with the video alone");
    support::hop(&[(screen.0 / 2, 40), (screen.0 / 2, 2), (screen.0 / 2 + 4, 1)], 60);
    check(f, wait(3, || pane(&r, h).is_some_and(|p| p.top > 10)), "the title comes back at the top edge");
    key(h, 1);
    let small = || !whole(h) && topmost(h) && pane(&r, h).is_some_and(|p| same(p, body(h)));
    check(f, wait(5, small), "and its button ends the full screen");
    sleep(500);
    key(h, 3);
    check(f, wait(3, || !topmost(h) && same(rect(h), home)), "the pin puts it back in its place");
    let tiny = r.hwnd(3);
    check(f, pane(&r, tiny).is_none(), "a fence too small for the player shows none");
    click(center(tiny));
    let wide = || windows(r.pid(), FENCE).into_iter().map(rect).any(|b| b.top > home.bottom - scale(200) && b.right - b.left > scale(300));
    check(f, wait(4, wide), "a click makes it big enough");
    check(f, wait(30, || windows(r.pid(), FENCE).into_iter().any(|x| x != h && x != other && pane(&r, x).is_some())), "and plays it");
    click(center(other));
    check(f, wait(30, || pane(&r, other).is_some()), "the second one plays once clicked");
    r.quit();
    let web = r.data.join("web");
    check(f, wait(15, || !web.exists() || fs::remove_dir_all(&web).is_ok()), "no web process is left once the program is closed");
}
