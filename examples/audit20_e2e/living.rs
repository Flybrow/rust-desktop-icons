use super::{
    desktop::{mostly, tint},
    *,
};
use support::{engine::Engine, perf, uncover};

pub fn animated(f: &mut Fails) {
    let glass = json!({"glass": true, "opacity": 40});
    let mut a = fence(1, (700, 200), (340, 240), json!([{"id": 1, "title": "Glass"}]), glass.clone());
    let mut b = fence(2, (300, 200), (340, 240), json!([{"id": 2, "title": "Color"}]), json!({"wallpaper": true}));
    a["custom"] = json!(["AutoHeight", "Glass", "Opacity"]);
    b["custom"] = json!(["AutoHeight", "Wallpaper"]);
    let lively = json!({"fences": [a, b], "lively": ["Live"]});
    let mut r = Run::new("living", lively, &[("1/a.txt", "x"), ("2/b.txt", "x")], &[("RDI_TOP", "1"), ("RDI_PERF", "1")]);
    point((scale(100), scale(700)));
    r.start();
    let plain = tint(&r);
    let Some(e) = Engine::start(0xD0_2020) else { return check(f, false, "a window can go behind the icons of the desktop") };
    println!("      the engine is {}", e.told());
    check(f, wait(8, || mostly(&r, 0)), &format!("a glass fence shows an animated wallpaper once it starts ({plain:?} -> {:?})", tint(&r)));
    e.show(0x20_20D0);
    check(f, wait(12, || mostly(&r, 2)), &format!("and follows it ({:?})", tint(&r)));
    e.show(0);
    let dark = || tint(&r).iter().all(|c| *c < 40);
    check(f, wait(12, dark), &format!("down to plain black, which is no missing picture ({:?})", tint(&r)));
    sleep(20_000);
    let still = (perf::now(), { sleep(9000) }, perf::now());
    let over = support::cover(work());
    sleep(3000);
    let hidden = (perf::now(), { sleep(9000) }, perf::now());
    uncover(over);
    e.show(0x20_D020);
    check(f, wait(12, || mostly(&r, 1)), &format!("seen again, it follows again ({:?})", tint(&r)));
    let (one, moving) = (r.hwnd(1).0 as isize, perf::now());
    for i in 0..10 {
        e.show(if i % 2 == 0 { 0xD0_2020 } else { 0x20_20D0 });
        sleep(1000);
    }
    let moving = (moving, perf::now());
    e.stop();
    let near = |t: [i32; 3]| t.iter().zip(plain).all(|(a, b)| (a - b).abs() < 12);
    check(f, wait(15, || near(tint(&r))), &format!("once it is closed the still wallpaper is back ({:?})", tint(&r)));
    let after = (perf::now(), { sleep(6000) }, perf::now());
    r.quit();
    let lines = perf::log(&r.data);
    let of = |what: &str, h, (a, _, b): (f64, (), f64)| perf::count(&lines, what, h, (a, b));
    let shots = [still, hidden, after].map(|t| of("live.shot", None, t));
    let drawn = [still, hidden, after].map(|t| of("render", None, t));
    check(
        f,
        shots[0] <= 2 && shots[1] == 0 && shots[2] == 0,
        &format!("a wallpaper that rests, is hidden or gone costs nothing ({shots:?})"),
    );
    check(f, drawn == [0; 3], &format!("and draws no fence again ({drawn:?})"));
    let n = perf::count(&lines, "live.shot", None, moving);
    let (cost, ui) = (perf::sum(&lines, "live.shot", None, moving), perf::sum(&lines, "render", Some(one), moving));
    println!("      moving 10 s: {n} pictures, {cost:.0} ms on their own thread, {ui:.0} ms to draw the glass fence");
    check(f, (4..=12).contains(&n), "a moving one is looked at about once a second");
}
