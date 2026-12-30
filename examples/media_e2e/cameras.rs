use super::*;
use support::{camera::Camera, dialogs, type_text};

const CODE: &str = "YWRtaW46cGE6c3M=";

fn shots(colors: &[u32]) -> Vec<Vec<u8>> {
    let one = |c: &u32| {
        let p = files().join("shot.jpg");
        film::photo(&p, (640, 360), *c).unwrap();
        fs::read(p).unwrap()
    };
    colors.iter().map(one).collect()
}

fn zone(port: u16) -> Value {
    json!([fence(
        1,
        (120, 120),
        (480, 270),
        json!([media(1, "Door", json!([link(&format!("http://127.0.0.1:{port}/cam"))]), quiet())]),
        bare()
    )])
}

pub fn cut(f: &mut Fails) {
    let cam = Camera::start(8641, shots(&[GREEN]), None);
    let r = start("camera", zone(8641), &[]);
    let h = r.hwnd(1);
    check(f, turns(h, GREEN, 8), &format!("a camera is shown ({:?})", color(h)));
    drop(cam);
    check(f, wait(15, || !is(h, GREEN)), "a camera that stops says so");
    let _cam = Camera::start(8641, shots(&[BLUE]), None);
    check(f, turns(h, BLUE, 40), "and its picture comes back by itself");
}

pub fn address(f: &mut Fails) {
    let _cam = Camera::start(8643, shots(&[BLUE]), None);
    let mut r = start("address", zone(8644), &[]);
    let h = r.hwnd(1);
    sleep(3000);
    click(center(h));
    let asked = wait(4, || !dialogs(r.pid()).is_empty());
    check(f, asked, "a camera that never answered: a click asks for its address again");
    sleep(500);
    chord(&[VK_CONTROL, VK_A]);
    type_text("http://127.0.0.1:8643/cam");
    chord(&[VK_RETURN]);
    check(f, turns(h, BLUE, 10), &format!("the right address shows it ({:?})", color(h)));
    r.quit();
    let text = fs::read_to_string(r.data.join("config.json")).unwrap_or_default();
    check(f, text.contains(":8643/") && !text.contains(":8644/"), "it takes the place of the wrong one");
}

pub fn real(f: &mut Fails) {
    let all = std::env::var("RDI_CAMERA").unwrap_or_default();
    if all.is_empty() {
        println!("      no address in RDI_CAMERA: skipped");
    }
    for url in all.split_whitespace() {
        let tab = json!([media(1, "Real", json!([link(url)]), quiet())]);
        let r = start("real", json!([fence(1, (120, 120), (640, 360), tab, bare())]), &[]);
        let h = r.hwnd(1);
        let moves = || {
            let was = support::painted(h).2;
            sleep(400);
            support::painted(h).2 != was
        };
        let seen = wait(30, moves);
        sleep(1500);
        check(f, seen && moves(), &format!("{url} is shown live"));
    }
}

pub fn login(f: &mut Fails) {
    let _cam = Camera::start(8642, shots(&[RED]), Some(CODE));
    let mut r = start("login", zone(8642), &[]);
    let h = r.hwnd(1);
    sleep(1500);
    click(center(h));
    let asked = wait(4, || !dialogs(r.pid()).is_empty());
    check(f, asked, "a click on the lock asks for the login of the camera");
    sleep(500);
    type_text("admin:pa:ss");
    chord(&[VK_RETURN]);
    check(f, turns(h, RED, 10), &format!("the camera is shown once the login is given ({:?})", color(h)));
    r.quit();
    let text = fs::read_to_string(r.data.join("config.json")).unwrap_or_default();
    check(f, !text.contains("pa:ss") && !text.contains("admin") && text.contains("\"login\""), "the login is never written in clear");
    r.start();
    check(f, turns(r.hwnd(1), RED, 10), "and it is remembered");
}
