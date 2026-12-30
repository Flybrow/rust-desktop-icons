use super::*;
use support::{cover, drag, uncover, window};

fn one() -> Value {
    json!([fence(1, (120, 120), (480, 270), json!([media(1, "Film", json!([file("film.mp4")]), quiet())]), bare())])
}

fn front(h: HWND) -> bool {
    let c = center(h);
    let at = unsafe { GetAncestor(WindowFromPoint(windows::Win32::Foundation::POINT { x: c.0, y: c.1 }), GA_ROOT) };
    at == h
}

pub fn pin(f: &mut Fails) {
    let mut r = start("apart", one(), &[]);
    let h = r.hwnd(1);
    turns(h, RED, 8);
    let home = rect(h);
    check(f, deck(h, -2) && wait(3, || topmost(h)), "the pin detaches the video");
    sleep(900);
    let (b, a) = (rect(h), work());
    let aside = a.right - b.right <= scale(20) && a.bottom - b.bottom <= scale(20) && b.right - b.left < home.right - home.left;
    check(f, aside, &format!("it waits small in the corner of the screen ({} x {})", b.right - b.left, height(b)));
    let over = window(a, WS_EX_TOOLWINDOW, vec![]);
    let _ = unsafe { SetForegroundWindow(over) };
    sleep(600);
    check(f, front(over) && front(h), "it stays above the window of another program");
    let c = center(h);
    drag((c.0, b.top + scale(30)), (c.0 - scale(300), b.top - scale(170)));
    let m = rect(h);
    check(f, (m.left - (b.left - scale(300))).abs() < scale(20) && height(m) == height(b), "it is dragged by its picture");
    stretch(h, (120, 20));
    let g = rect(h);
    let ratio = (g.right - g.left) as f32 / height(g) as f32;
    let wider = g.right - g.left > m.right - m.left + scale(60);
    check(
        f,
        wider && (ratio - 16. / 9.).abs() < 0.03,
        &format!("it is resized and keeps the shape of the video ({} x {})", g.right - g.left, height(g)),
    );
    r.quit();
    r.start();
    let h = r.hwnd(1);
    check(f, topmost(h) && same(rect(h), g) && (turns(h, GREEN, 9) || turns(h, BLUE, 9)), "after a restart it is there again, playing");
    check(f, deck(h, -3) && wait(3, || !topmost(h)), "the pin puts it back");
    sleep(900);
    check(f, same(rect(h), home), "in its own place");
    uncover(over);
    sleep(400);
    check(f, deck(h, -2) && wait(3, || topmost(h)), "detached again");
    sleep(900);
    check(f, same(rect(h), g), "it goes where it was detached last");
    check(f, deck(h, -1) && wait(3, || !topmost(h)), "the cross brings a fence of the desktop back to it");
}

pub fn mixed(f: &mut Fails) {
    let tabs = json!([media(1, "Film", json!([file("film.mp4")]), quiet()), {"id": 2, "title": "Files"}]);
    let mut r = Run::new("mixed", json!({"fences": [fence(1, (120, 120), (480, 304), tabs, json!({}))]}), &[("2/one.txt", "1")], &[]);
    away();
    r.start();
    let h = r.hwnd(1);
    turns(h, RED, 8);
    check(f, deck(h, -2) && wait(3, || topmost(h)), "a fence with a video and files is detached");
    sleep(900);
    let b = rect(h);
    click(((b.left + 3 * b.right) / 4, b.top + scale(support::bar_h()) / 2));
    sleep(800);
    click(icon(h, 0));
    sleep(300);
    chord(&[VK_F2]);
    let named = wait(2, || !windows(r.pid(), "Edit").is_empty());
    check(f, topmost(h) && named, "the keyboard works on the icons of its other tab");
    chord(&[VK_ESCAPE]);
}

pub fn full(f: &mut Fails) {
    let r = start("full", one(), &[]);
    let h = r.hwnd(1);
    turns(h, RED, 8);
    let home = rect(h);
    let screen =
        RECT { left: 0, top: 0, right: unsafe { GetSystemMetrics(SM_CXSCREEN) }, bottom: unsafe { GetSystemMetrics(SM_CYSCREEN) } };
    let upper = |h: HWND| (center(h).0, rect(h).top + height(rect(h)) / 4);
    support::double_click(upper(h));
    check(f, wait(3, || same(rect(h), screen)) && topmost(h), "a double click fills the screen");
    check(f, turns(h, GREEN, 9) || is(h, BLUE), "and the video goes on");
    chord(&[VK_ESCAPE]);
    check(f, wait(3, || same(rect(h), home)) && !topmost(h), "Escape brings it back");
    check(f, tab_of(&r, 1)["play"]["paused"] == false, "a double click does not pause it");
    check(f, deck(h, -1) && wait(3, || same(rect(h), screen)), "the button fills the screen too");
    drag((1, screen.bottom / 2), (scale(200), screen.bottom / 2));
    check(f, same(rect(h), screen), "its edges stay at the edges of the screen");
    let over = cover(RECT { left: 200, top: 200, right: 600, bottom: 500 });
    sleep(700);
    let ahead = support::front() == over;
    let said = format!("a program that opens without coming to the front leaves the full screen alone (in front {ahead})");
    check(f, ahead || same(rect(h), screen), &said);
    support::lift(over);
    click(center(over));
    check(f, wait(3, || same(rect(h), home)), "another program that comes to the front ends the full screen");
    uncover(over);
}
