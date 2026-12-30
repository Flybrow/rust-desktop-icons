use super::*;
use support::{
    answer,
    usage::{image, running},
    wheel,
};

fn one(name: &str, extra: Value) -> Value {
    json!([fence(1, (120, 120), (480, 270), json!([media(1, "Film", json!([file(name)]), extra)]), bare())])
}

pub fn controls(f: &mut Fails) {
    let mut r = start("film", one("film.mp4", json!({})), &[]);
    let h = r.hwnd(1);
    check(f, turns(h, RED, 8), &format!("a video plays by itself ({:?})", color(h)));
    check(f, turns(h, GREEN, 9), "the picture moves on");
    let own = image(r.pid()).unwrap_or_default();
    check(f, running(&own) == 2, &format!("one other process plays it ({})", running(&own)));
    let paused = |r: &Run| tab_of(r, 1)["play"]["paused"] == true;
    check(f, deck(h, 0) && wait(3, || paused(&r)), "the play button pauses the video");
    let Some(d) = hover(h) else { return check(f, false, "the controls stay while the video is paused") };
    let line = d.top + scale(4 + 7);
    click((d.left + (d.right - d.left) * 5 / 6, line));
    check(f, turns(h, BLUE, 5) && paused(&r), "a click on the line jumps there, still paused");
    click((d.left + (d.right - d.left) / 8, line));
    check(f, turns(h, RED, 5), "and back near the start");
    click((center(h).0, rect(h).top + scale(50)));
    check(f, wait(3, || !paused(&r)) && turns(h, GREEN, 9), "a click on the picture plays it again");
    check(f, deck(h, 1) && wait(3, || tab_of(&r, 1)["play"]["muted"] == true), "the sound button mutes");
    check(f, deck(h, 1) && wait(3, || tab_of(&r, 1)["play"]["muted"] == false), "and brings the sound back");
    point(center(h));
    (0..4).for_each(|_| wheel(false));
    chord(&[VK_SPACE]);
    let volume = || tab_of(&r, 1)["play"]["volume"].as_u64().unwrap_or(100);
    check(f, wait(3, || paused(&r) && volume() < 100), &format!("the wheel sets the volume and Space pauses ({} %)", volume()));
    away();
    check(f, wait(6, || windows(0, DECK).is_empty()), "the controls go away with the mouse");
    r.quit();
    check(f, wait(8, || running(&own) == 0), "no player is left once the program is closed");
}

pub fn resume(f: &mut Fails) {
    let mut r = start("resume", one("film.mp4", json!({"play": {"volume": 30}})), &[]);
    let h = r.hwnd(1);
    check(f, turns(h, GREEN, 12), "the video plays");
    r.quit();
    let at = tab_of(&r, 1)["play"]["pos"].as_f64().unwrap_or(0.);
    check(f, (4.5..=7.).contains(&at), &format!("its place is kept ({at:.1} s)"));
    r.start();
    let h = r.hwnd(1);
    check(f, turns(h, GREEN, 5) && turns(h, BLUE, 8), "after a restart it goes on from there");
    chord(&[VK_ESCAPE]);
    click((center(h).0, rect(h).top + scale(50)));
    check(f, wait(3, || tab_of(&r, 1)["play"]["paused"] == true), "paused by hand");
    r.quit();
    r.start();
    let h = r.hwnd(1);
    sleep(2500);
    let (c, still) = (color(h), tab_of(&r, 1)["play"]["paused"] == true);
    sleep(1500);
    check(f, still && color(h) == c && c.iter().sum::<i32>() > 60, &format!("a paused video stays paused, on its picture ({c:?})"));
}

pub fn extra(f: &mut Fails) {
    if !online("github.com") {
        return;
    }
    film::odd(&files().join("odd.mkv"), (320, 180), &[RED, GREEN, BLUE], 20).unwrap();
    let mut r = start("extra", one("odd.mkv", quiet()), &[]);
    let h = r.hwnd(1);
    sleep(3000);
    let before = color(h);
    click(center(h));
    check(f, answer(r.pid(), &[VK_ESCAPE]), &format!("a click on a video Windows cannot play offers the full player ({before:?})"));
    sleep(1500);
    let home = r.data.join("player");
    check(f, !home.exists(), "nothing is downloaded without a yes");
    click(center(h));
    check(f, answer(r.pid(), &[VK_RETURN]) && wait(120, || home.join("mpv.exe").is_file()), "it is downloaded after a yes");
    let pane = || windows(0, PANE).first().is_some_and(|p| is(*p, RED) || is(*p, GREEN));
    check(f, wait(60, pane), "and the video plays");
    check(f, deck(h, 0) && wait(3, || tab_of(&r, 1)["play"]["paused"] == true), "its controls are the same");
    let own = image(r.pid()).unwrap_or_default();
    r.quit();
    let left = fs::read_dir(&home).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let stray: Vec<_> = left.filter(|n| !["mpv.exe", "cache"].contains(&n.as_str()) && !n.ends_with(".dll")).collect();
    check(f, stray.is_empty() && wait(8, || running(&own) == 0), &format!("nothing but the player is kept ({stray:?})"));
    check(f, wait(8, || fs::remove_dir_all(&home).is_ok()), "and nothing holds them any more");
}
