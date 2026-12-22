use super::{glide, poll, press, windows};
use std::{thread, time::Duration};
use windows::Win32::{
    Foundation::{LPARAM, RECT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{VK_ESCAPE, VK_RIGHT},
        WindowsAndMessaging::*,
    },
};

fn norm(s: &str) -> String {
    s.split('\t').next().unwrap_or("").replace('&', "").trim_end_matches('…').trim().to_lowercase()
}

fn menus() -> Vec<HMENU> {
    windows(0, "#32768")
        .into_iter()
        .map(|w| HMENU(unsafe { SendMessageW(w, MN_GETHMENU, Some(WPARAM(0)), Some(LPARAM(0))) }.0 as _))
        .collect()
}

pub fn label(m: HMENU, i: i32) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION) } as usize;
    String::from_utf16_lossy(&b[..n])
}

fn find(text: &str) -> Option<(HMENU, i32)> {
    let want = norm(text);
    menus().into_iter().find_map(|m| (0..unsafe { GetMenuItemCount(Some(m)) }).find(|&i| norm(&label(m, i)) == want).map(|i| (m, i)))
}

const DRAWN: &str = "RustDesktopIcons.Menu";

struct Drawn {
    level: usize,
    rect: RECT,
    sub: bool,
    check: bool,
    hot: bool,
    icon: bool,
    text: String,
}

fn drawn() -> Option<Vec<Drawn>> {
    if windows(0, DRAWN).is_empty() {
        return None;
    }
    let text = std::fs::read_to_string(super::data_root()?.join("menu.items")).ok()?;
    let row = |l: &str| {
        let p: Vec<&str> = l.splitn(7, '\t').collect();
        let n = |i: usize| p.get(i)?.parse::<i32>().ok();
        let rect = RECT { left: n(1)?, top: n(2)?, right: n(3)?, bottom: n(4)? };
        let flags = p.get(5)?;
        Some(Drawn {
            level: n(0)? as usize,
            rect,
            sub: flags.contains('s'),
            check: flags.contains('c'),
            hot: flags.contains('h'),
            icon: flags.contains('i'),
            text: p.get(6)?.to_string(),
        })
    };
    Some(text.lines().filter_map(row).collect())
}

fn find_drawn(text: &str) -> Option<Drawn> {
    let want = norm(text);
    let mut all = drawn()?;
    all.sort_by_key(|d| std::cmp::Reverse(d.level));
    all.into_iter().find(|d| norm(&d.text) == want)
}

pub fn first_sub() -> Option<RECT> {
    drawn()?.into_iter().find(|d| d.level == 0 && d.sub).map(|d| d.rect)
}

pub fn plain() -> Vec<RECT> {
    drawn().unwrap_or_default().into_iter().filter(|d| d.level == 0 && !d.sub).map(|d| d.rect).collect()
}

pub fn first_plain() -> Option<RECT> {
    drawn()?.into_iter().find(|d| d.level == 0 && !d.sub).map(|d| d.rect)
}

pub fn iconed(text: &str) -> Option<bool> {
    find_drawn(text).map(|d| d.icon)
}

pub fn level(n: usize) -> Vec<String> {
    drawn().unwrap_or_default().into_iter().filter(|d| d.level == n).map(|d| d.text).collect()
}

pub fn lit() -> Vec<(usize, String)> {
    drawn().unwrap_or_default().into_iter().filter(|d| d.hot).map(|d| (d.level, d.text)).collect()
}

pub fn drawn_windows() -> Vec<windows::Win32::Foundation::HWND> {
    windows(0, DRAWN)
}

fn any_open() -> bool {
    !windows(0, "#32768").is_empty() || !windows(0, DRAWN).is_empty()
}

pub fn open() -> bool {
    super::wait(3, any_open)
}

pub fn entries() -> Vec<String> {
    if let Some(d) = drawn() {
        return d.into_iter().map(|d| d.text).collect();
    }
    menus()
        .into_iter()
        .flat_map(|m| (0..unsafe { GetMenuItemCount(Some(m)) }).map(move |i| label(m, i)))
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn checked(text: &str) -> Option<bool> {
    if !windows(0, DRAWN).is_empty() {
        return find_drawn(text).map(|d| d.check);
    }
    let (m, i) = find(text)?;
    Some(unsafe { GetMenuState(m, i as u32, MF_BYPOSITION) } & MF_CHECKED.0 != 0 || label(m, i).ends_with('✓'))
}

pub fn close() {
    for _ in 0..4 {
        if !any_open() {
            return;
        }
        super::chord(&[VK_ESCAPE]);
    }
}

pub fn right_pick(text: &str) -> bool {
    let Some((m, i)) = poll(3, || find(text)) else {
        println!("      menu entry {text:?} not found among {:?}", entries());
        return false;
    };
    let mut r = RECT::default();
    let _ = unsafe { GetMenuItemRect(None, m, i as u32, &mut r) };
    let at = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    glide((at.0 - 10, at.1), at);
    thread::sleep(Duration::from_millis(120));
    super::right(true);
    super::right(false);
    thread::sleep(Duration::from_millis(400));
    true
}

pub fn hover(path: &[&str]) -> bool {
    path.iter().all(|text| {
        let Some(d) = poll(3, || find_drawn(text)) else { return false };
        let at = ((d.rect.left + d.rect.right) / 2, (d.rect.top + d.rect.bottom) / 2);
        glide((at.0 - 10, at.1), at);
        thread::sleep(Duration::from_millis(300));
        true
    })
}

fn pick_drawn(path: &[&str]) -> bool {
    for text in path {
        let Some(d) = poll(3, || find_drawn(text)) else {
            println!("      menu entry {text:?} not found among {:?}", entries());
            close();
            return false;
        };
        let at = ((d.rect.left + d.rect.right) / 2, (d.rect.top + d.rect.bottom) / 2);
        glide((at.0 - 10, at.1), at);
        thread::sleep(Duration::from_millis(120));
        press(true);
        press(false);
        if d.sub {
            super::wait(2, || drawn().is_some_and(|all| all.iter().any(|e| e.level > d.level)));
        }
        thread::sleep(Duration::from_millis(200));
    }
    true
}

pub fn pick(path: &[&str]) -> bool {
    if poll(1, || (!windows(0, DRAWN).is_empty()).then_some(())).is_some() {
        return pick_drawn(path);
    }
    for text in path {
        let Some((m, i)) = poll(3, || find(text)) else {
            println!("      menu entry {text:?} not found among {:?}", entries());
            close();
            return false;
        };
        let mut r = RECT::default();
        let _ = unsafe { GetMenuItemRect(None, m, i as u32, &mut r) };
        let at = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let (count, sub) = (windows(0, "#32768").len(), !unsafe { GetSubMenu(m, i) }.is_invalid());
        glide((at.0 - 10, at.1), at);
        thread::sleep(Duration::from_millis(120));
        press(true);
        press(false);
        if sub && !super::wait(1, || windows(0, "#32768").len() > count) {
            super::chord(&[VK_RIGHT]);
            super::wait(1, || windows(0, "#32768").len() > count);
        }
        thread::sleep(Duration::from_millis(300));
    }
    true
}
