use std::{thread, time::Duration};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn send(inputs: &[INPUT]) {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    thread::sleep(Duration::from_millis(40));
}

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, ..Default::default() } } }
}

fn off_the_pad(vk: VIRTUAL_KEY) -> KEYBD_EVENT_FLAGS {
    let there = [VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_INSERT, VK_DELETE].contains(&vk);
    if there { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }
}

pub fn chord(keys: &[VIRTUAL_KEY]) {
    let down: Vec<INPUT> = keys.iter().map(|k| key(*k, 0, off_the_pad(*k))).collect();
    let up: Vec<INPUT> = keys.iter().rev().map(|k| key(*k, 0, off_the_pad(*k) | KEYEVENTF_KEYUP)).collect();
    send(&down);
    send(&up);
    thread::sleep(Duration::from_millis(150));
}

pub fn type_text(s: &str) {
    for c in s.encode_utf16() {
        send(&[key(VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE), key(VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]);
    }
    thread::sleep(Duration::from_millis(150));
}

pub fn double_click(p: (i32, i32)) {
    point(p);
    thread::sleep(Duration::from_millis(150));
    for down in [true, false, true, false] {
        press(down);
    }
}

pub fn point(p: (i32, i32)) {
    unsafe { SetCursorPos(p.0, p.1).unwrap() };
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).unwrap() };
    (p.x, p.y)
}

fn mouse(mi: MOUSEINPUT) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

fn flag(f: MOUSE_EVENT_FLAGS) -> INPUT {
    mouse(MOUSEINPUT { dwFlags: f, ..Default::default() })
}

fn button(f: MOUSE_EVENT_FLAGS) {
    unsafe { SendInput(&[flag(f)], size_of::<INPUT>() as i32) };
    thread::sleep(Duration::from_millis(60));
}

pub fn press(down: bool) {
    button(if down { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP });
}

pub fn right(down: bool) {
    button(if down { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_RIGHTUP });
}

fn moved((x, y): (i32, i32)) -> INPUT {
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    let norm = |v: i32, o: i32, len: i32| (((v - o) as i64 * 65535 + (len as i64 - 1) / 2) / (len as i64 - 1).max(1)) as i32;
    mouse(MOUSEINPUT {
        dx: norm(x, vx, vw),
        dy: norm(y, vy, vh),
        dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        ..Default::default()
    })
}

fn shove(p: (i32, i32)) {
    unsafe { SendInput(&[moved(p)], size_of::<INPUT>() as i32) };
    if cursor() != p {
        point(p);
    }
}

pub fn right_flick(at: (i32, i32), to: (i32, i32)) {
    point(at);
    thread::sleep(Duration::from_millis(300));
    send(&[flag(MOUSEEVENTF_RIGHTDOWN), flag(MOUSEEVENTF_RIGHTUP), moved(to)]);
}

pub fn fling(at: (i32, i32), to: (i32, i32)) {
    send(&[moved(at), flag(MOUSEEVENTF_LEFTUP), moved(to)]);
}

pub fn hop(path: &[(i32, i32)], ms: u64) {
    for p in path {
        shove(*p);
        thread::sleep(Duration::from_millis(ms));
    }
}

pub fn glide(from: (i32, i32), to: (i32, i32)) {
    for k in 1..=20 {
        shove((from.0 + (to.0 - from.0) * k / 20, from.1 + (to.1 - from.1) * k / 20));
        thread::sleep(Duration::from_millis(30));
    }
    thread::sleep(Duration::from_millis(200));
}

fn pull(with: impl Fn(bool), from: (i32, i32), to: (i32, i32)) {
    point(from);
    thread::sleep(Duration::from_millis(150));
    with(true);
    thread::sleep(Duration::from_millis(150));
    glide(from, to);
    with(false);
}

pub fn drag(from: (i32, i32), to: (i32, i32)) {
    pull(press, from, to);
}

pub fn right_drag(from: (i32, i32), to: (i32, i32)) {
    pull(right, from, to);
}

pub fn drag_with(key: VIRTUAL_KEY, from: (i32, i32), to: (i32, i32)) {
    point(from);
    thread::sleep(Duration::from_millis(150));
    press(true);
    thread::sleep(Duration::from_millis(150));
    glide(from, ((from.0 + to.0) / 2, (from.1 + to.1) / 2));
    hold(key, true);
    glide(((from.0 + to.0) / 2, (from.1 + to.1) / 2), to);
    press(false);
    thread::sleep(Duration::from_millis(500));
    hold(key, false);
}

pub fn show_desktop() {
    send(&[key(VK_LWIN, 0, KEYBD_EVENT_FLAGS(0))]);
    thread::sleep(Duration::from_millis(60));
    chord(&[VK_D]);
    send(&[key(VK_LWIN, 0, KEYEVENTF_KEYUP)]);
    thread::sleep(Duration::from_millis(800));
}

fn turn(delta: i32) -> INPUT {
    mouse(MOUSEINPUT { dwFlags: MOUSEEVENTF_WHEEL, mouseData: delta as u32, ..Default::default() })
}

fn wheel_input(up: bool) -> INPUT {
    turn(if up { 120 } else { -120 })
}

pub fn wheel_by(delta: i32) {
    send(&[turn(delta)]);
}

pub fn wheel(up: bool) {
    send(&[wheel_input(up)]);
    thread::sleep(Duration::from_millis(60));
}

pub fn wheels(up: bool, n: usize) {
    send(&vec![wheel_input(up); n]);
    thread::sleep(Duration::from_millis(60));
}

pub fn ctrl_wheel(up: bool) {
    send(&[key(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0))]);
    send(&[wheel_input(up)]);
    send(&[key(VK_CONTROL, 0, KEYEVENTF_KEYUP)]);
    thread::sleep(Duration::from_millis(200));
}

pub fn right_click(p: (i32, i32)) {
    point(p);
    thread::sleep(Duration::from_millis(150));
    right(true);
    right(false);
}

pub fn click(p: (i32, i32)) {
    point(p);
    thread::sleep(Duration::from_millis(150));
    press(true);
    press(false);
}

pub fn hold(vk: VIRTUAL_KEY, down: bool) {
    send(&[key(vk, 0, if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP })]);
}
