use super::*;
use support::{dump::region, perf, wheel};

fn three(border: &str, secs: u32) -> Value {
    media(1, "Trip", json!([file("a-red.jpg"), file("b-green.jpg"), file("c-blue.jpg")]), json!({"border": border, "secs": secs}))
}

pub fn browse(f: &mut Fails) {
    let r = start("photos", json!([fence(1, (120, 120), (400, 300), json!([three("None", 0)]), bare())]), &[]);
    let h = r.hwnd(1);
    check(f, turns(h, RED, 5), &format!("the first photo fills its fence ({:?})", color(h)));
    let (b, c) = (rect(h), center(h));
    glide((c.0 - 20, c.1), c);
    click((b.right - scale(23), c.1));
    check(f, turns(h, GREEN, 4), "the arrow on the right shows the next photo");
    click((b.left + scale(23), c.1));
    check(f, turns(h, RED, 4), "the arrow on the left goes back");
    wheel(false);
    check(f, turns(h, GREEN, 4), "the wheel turns the photos");
    click((c.0, c.1 - scale(60)));
    sleep(700);
    chord(&[VK_RIGHT]);
    check(f, turns(h, BLUE, 4), "the arrow keys turn the photos");
    chord(&[VK_RIGHT]);
    check(f, turns(h, RED, 4), "after the last photo comes the first");
    chord(&[VK_DELETE]);
    let left = || tab_of(&r, 1)["from"].as_array().map_or(0, Vec::len);
    check(f, wait(3, || left() == 2) && files().join("a-red.jpg").exists(), "Delete takes the photo out of the fence, not off the disk");
    chord(&[VK_CONTROL, VK_Z]);
    check(f, wait(3, || left() == 3), "Ctrl+Z brings it back");
}

pub fn frames(f: &mut Fails) {
    let r = start("frames", json!([fence(1, (120, 120), (420, 240), json!([three("None", 0)]), bare())]), &[]);
    let h = r.hwnd(1);
    turns(h, RED, 5);
    let side = |r: &Run| {
        let (d, t) = (region(&r.dumps, 1, (scale(5), scale(90), scale(9), scale(120))), scale(1));
        let n = d.len().max(1) as i32 * t / t;
        let sum = |s: u32| d.iter().map(|p| (p >> s & 0xFF) as i32).sum::<i32>() / n;
        (sum(16), sum(8), sum(0))
    };
    check(f, pick(center(h), &["Frame", "Light oak"]), "the frames are in the menu of the fence");
    let (red, green, blue) = side(&r);
    let wood = red > green && green > blue && (150..=235).contains(&red) && green > 110;
    check(f, wood && tab_of(&r, 1)["border"] == "Oak", &format!("the oak frame is drawn around the photo ({red}, {green}, {blue})"));
    check(f, is(h, RED), "the photo stays in the middle of the frame");
    let (w, ht) = (rect(h).right - rect(h).left, height(rect(h)));
    check(f, pick(center(h), &["Size of the picture", "Fit the fence to the picture"]), "the fence can take the shape of the photo");
    sleep(700);
    let b = rect(r.hwnd(1));
    let (nw, nh) = (b.right - b.left, height(b));
    let ratio = (nw - scale(28)) as f32 / (nh - scale(28)) as f32;
    check(
        f,
        (w, ht) != (nw, nh) && (ratio - 4. / 3.).abs() < 0.08,
        &format!("the fence follows the 4:3 of the photo ({w} x {ht} to {nw} x {nh})"),
    );
    for name in ["Dark walnut", "White wood", "Black wood", "Frosted glass", "White border", "Instant photo", "None"] {
        let h = r.hwnd(1);
        let ok = pick(center(h), &["Frame", name]);
        check(f, ok && is(h, RED), &format!("{name}: the photo is still there ({:?})", color(h)));
    }
}

pub fn slides(f: &mut Fails) {
    support::animate();
    let fences = json!([fence(1, (120, 120), (400, 300), json!([three("White", 5)]), bare())]);
    let mut r = start("slides", fences, &[("RDI_PERF", "1")]);
    let (h, t0) = (r.hwnd(1), perf::now());
    let all = turns(h, GREEN, 9) && turns(h, BLUE, 9);
    check(f, all, "the slideshow turns the photos by itself");
    let at = tab_of(&r, 1)["play"]["at"].as_str().unwrap_or_default().to_string();
    r.quit();
    let fades = perf::count(&perf::log(&r.data), "fx.photos", None, (t0, perf::now()));
    check(f, (2..=4).contains(&fades), &format!("one photo melts into the next ({fades} times, last {at})"));
}

pub fn gone(f: &mut Fails) {
    let moved = files().join("moved.jpg");
    let _ = fs::remove_file(&moved);
    let r = start(
        "gone",
        json!([fence(1, (120, 120), (400, 300), json!([media(1, "Trip", json!([file("moved.jpg")]), json!({}))]), bare())]),
        &[],
    );
    let h = r.hwnd(1);
    let grey = color(h);
    fs::copy(files().join("c-blue.jpg"), &moved).unwrap();
    check(f, turns(h, BLUE, 14), &format!("a photo that comes back is shown again (before: {grey:?})"));
    fs::remove_file(&moved).unwrap();
    check(f, wait(14, || !is(h, BLUE)), "a photo that goes away says so");
}

pub fn early(f: &mut Fails) {
    let film = json!([media(2, "Film", json!([file("film.mp4")]), quiet())]);
    let fences = json!([
        fence(1, (120, 120), (400, 300), json!([three("None", 0)]), bare()),
        fence(2, (560, 120), (400, 300), film, bare()),
        fence(3, (1000, 120), (240, 200), json!([{"id": 3, "title": "Files"}]), json!({}))
    ]);
    let seen = |h: HWND, all: &[u32]| all.iter().any(|c| is(h, *c));
    for (slow, when) in [("0", "are shown"), ("4000", "are still read")] {
        let mut r = start("early", fences.clone(), &[("RDI_SLOW_MEDIA", slow)]);
        let all = |r: &Run| [r.hwnd(1), r.hwnd(2)];
        let was = all(&r);
        let ready = if slow == "0" { turns(was[0], RED, 6) && wait(9, || seen(was[1], &[RED, GREEN, BLUE])) } else { !is(was[0], RED) };
        support::explorer_restarted(r.pid());
        let now = all(&r);
        check(
            f,
            ready && now.iter().all(|h| !was.contains(h)),
            &format!("the taskbar comes once the pictures {when}: every fence opens again"),
        );
        check(f, turns(now[0], RED, 9), &format!("the photo is there all the same ({:?})", color(now[0])));
        check(f, wait(9, || seen(now[1], &[RED, GREEN, BLUE])), &format!("and the film too ({:?})", color(now[1])));
        r.quit();
    }
}

pub fn back(f: &mut Fails) {
    let own = ["AutoHeight", "Picture", "PictureAlpha", "Color", "Alpha", "Glass"];
    let look = |alpha: u8, glass: bool| json!({"picture": files().join("a-red.jpg"), "picture_alpha": alpha, "color": 0, "alpha": 255, "glass": glass, "custom": own});
    let tabs = |id: u64| json!([{"id": id, "title": "Files"}, {"id": id + 10, "title": "More"}]);
    let logo = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><circle cx="40" cy="40" r="30" fill="#28a03c"/></svg>"##;
    fs::write(files().join("logo.svg"), logo).unwrap();
    let logo = |id: u64, back: bool| json!([media(id, "Logo", json!([file("logo.svg")]), json!({"back": back}))]);
    let fences = json!([
        fence(1, (120, 120), (400, 240), tabs(1), look(255, false)),
        fence(2, (560, 120), (400, 240), tabs(2), look(102, false)),
        fence(3, (120, 400), (400, 240), tabs(3), look(102, true)),
        fence(4, (560, 400), (240, 240), logo(4, true), bare()),
        fence(5, (820, 400), (240, 240), logo(5, false), bare())
    ]);
    let r = start("back", fences, &[]);
    let at = |id: u64, top: i32| {
        let d = region(&r.dumps, id, (scale(160), scale(top), scale(240), scale(top + 10)));
        [16, 8, 0].map(|s| d.iter().map(|p| (p >> s & 0xFF) as i32).sum::<i32>() / d.len().max(1) as i32)
    };
    wait(6, || (1..4).all(|id| at(id, 200)[0] > at(id, 200)[1] + 25));
    let (full, part, glass) = (at(1, 200), at(2, 200), at(3, 200));
    check(f, (full[0] - 200).abs() < 12 && full[1] < 60, &format!("a picture fills the background of a fence ({full:?})"));
    check(f, (part[0] - 80).abs() < 14 && part[1] < 40, &format!("at 40 % the color of the fence shows through ({part:?})"));
    check(f, glass[0] > glass[1] + 25 && glass[0] < full[0], &format!("and on the Glass theme too ({glass:?})"));
    let edge = |id: u64| region(&r.dumps, id, (scale(14), scale(14), scale(24), scale(24))).first().map_or(0, |p| p >> 24);
    let (backed, clear) = (edge(4), edge(5));
    check(f, is(r.hwnd(5), GREEN), "a logo is drawn whole");
    check(f, backed > 100 && clear <= 1, &format!("with the background of the fence behind it, or the desktop alone ({backed}, {clear})"));
    let b = rect(r.hwnd(1));
    click((b.left + (b.right - b.left) * 3 / 4, b.top + scale(15)));
    sleep(600);
    let other = at(1, 200);
    check(f, (other[0] - 200).abs() < 12, &format!("every tab keeps the picture ({other:?})"));
}
