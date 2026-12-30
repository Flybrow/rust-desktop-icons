use super::{interrupted::body_menu, *};
use std::thread;
use support::answer;

pub fn announced_while_opening(f: &mut Fails) {
    let of = |id: u64, x: i32| fence(id, (x, 160), (300, 240), json!([{"id": id, "title": format!("F{id}")}]), json!({}));
    let cfg = json!({"fences": [of(1, 60), of(2, 420), of(3, 780)]});
    let mut r = Run::new("dawn", cfg, &[("1/a.txt", "x"), ("2/b.txt", "x"), ("3/c.txt", "x")], &[("RDI_SLOW_WINDOW", "600")]);
    let announced = thread::spawn(support::taskbar_while_opening);
    let pid = r.start();
    let announced = announced.join().unwrap_or(false);
    sleep(4000);
    let open = || windows(pid, "RustDesktopIcons.Fence").len();
    let once = open();
    check(
        f,
        announced && once == 3,
        &format!("a taskbar that comes while the fences open leaves one window for each ({once} for 3, announced {announced})"),
    );
    let picked = body_menu(r.hwnd(3), &["Delete fence"]) && answer(pid, &[VK_RETURN]);
    let gone = wait(4, || open() == 2);
    check(f, picked && gone, &format!("and a fence that is deleted leaves nothing behind (deleted {picked}, {} windows for 2)", open()));
    r.quit();
}
