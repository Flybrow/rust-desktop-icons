use crate::{
    app,
    domain::{Config, Fence, Look},
};
use windows::Win32::Foundation::HWND;

#[test]
fn a_fence_whose_window_is_gone_keeps_its_saved_size() {
    let look = Look { auto_height: false, ..Look::default() };
    app::fake(Config { fences: vec![Fence::new(1, "Gone", (60, 80, 340, 240), look)], ..Config::default() });
    let dead = HWND(0x7ffe_fff0 as _);
    app::fake_view(dead);
    super::persist(dead);
    assert_eq!(app::with(|a| a.cfg.fence(1).map(|f| (f.x, f.y, f.w, f.h))).flatten(), Some((60, 80, 340, 240)));
}
