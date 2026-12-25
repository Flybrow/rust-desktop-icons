use super::{chord, click, poll, rect, windows};
use std::{fs, path::Path, thread, time::Duration};
use windows::Win32::{
    Foundation::HWND,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{VK_DOWN, VK_END, VK_HOME},
    },
};

const TOP: i32 = 56;
pub const SIDE: i32 = 226;

pub struct Row {
    y: i32,
    h: i32,
    act: bool,
    link: (i32, i32),
    label: String,
}

pub struct Map {
    pub rows: Vec<Row>,
}

fn s(h: HWND, v: i32) -> i32 {
    v * unsafe { GetDpiForWindow(h) } as i32 / 96
}

pub fn map(data: &Path) -> Map {
    let text = fs::read_to_string(data.join("settings.rows")).unwrap_or_default();
    let rows = text
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(6, '\t');
            let mut n = || p.next()?.parse().ok();
            let (y, h) = (n()?, n()?);
            let act = p.next()? == "r";
            let mut n = || p.next()?.parse().ok();
            let link = (n()?, n()?);
            Some(Row { y, h, act, link, label: p.next()?.to_string() })
        })
        .collect();
    Map { rows }
}

pub fn labels(data: &Path) -> Vec<String> {
    map(data).rows.into_iter().map(|r| r.label).collect()
}

fn find<'a>(m: &'a Map, label: &str) -> Option<&'a Row> {
    let hit = |l: &str| label.strip_suffix('*').map_or(l == label, |p| l.starts_with(p));
    m.rows.iter().find(|r| r.act && hit(&r.label))
}

pub fn spot(h: HWND, data: &Path, label: &str, scroll: i32) -> Option<(i32, i32)> {
    let m = map(data);
    let row = find(&m, label)?;
    let r = rect(h);
    Some((r.left + s(h, SIDE + 150), r.top + s(h, TOP + row.y + row.h.min(40) / 2) - scroll))
}

pub fn choose(pid: u32, data: &Path, label: &str) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
    let open = || windows(pid, "RustDesktopIcons.Drop").first().copied();
    let Some(list) = poll(6, open) else {
        return false;
    };
    thread::sleep(Duration::from_millis(550));
    let text = fs::read_to_string(data.join("dropdown.items")).unwrap_or_default();
    let mut lines = text.lines();
    let head: Vec<i32> = lines.next().unwrap_or_default().split('\t').filter_map(|v| v.parse().ok()).collect();
    let items: Vec<&str> = lines.collect();
    let norm = |t: &str| t.trim_end_matches('…').trim().to_lowercase();
    let hit = |l: &&str| label.strip_suffix('*').map_or(norm(l) == norm(label), |p| l.starts_with(p));
    let (Some(i), &[x, y, row, pad, first]) = (items.iter().position(hit), &head[..]) else {
        println!("      list entry {label:?} not found among {items:?}");
        chord(&[VK_ESCAPE]);
        return false;
    };
    let i = i as i32;
    if (first..first + 10).contains(&i) {
        click((x + 40, y + pad + (i - first) * row + row / 2));
    } else {
        chord(&[VK_HOME]);
        (0..i).for_each(|_| chord(&[VK_DOWN]));
        chord(&[VK_RETURN]);
    }
    poll(2, || (!windows(pid, "RustDesktopIcons.Drop").contains(&list)).then_some(())).is_some()
}

pub fn page(h: HWND, data: &Path, label: &str) -> bool {
    let read = || fs::read_to_string(data.join("settings.pages")).ok();
    let (name, nth) = label.split_once('#').map_or((label, 1), |(n, k)| (n, k.parse().unwrap_or(1)));
    let find = || {
        read()?
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.splitn(3, '\t').collect();
                (p.get(2) == Some(&name)).then(|| Some((p[0].parse::<i32>().ok()?, p[1].parse::<i32>().ok()?))).flatten()
            })
            .nth(nth - 1)
    };
    let shown = || map(data).rows.first().is_some_and(|r| r.label == name);
    for _ in 0..3 {
        let Some((y0, y1)) = poll(3, find) else {
            println!("      settings page {label:?} not found");
            return false;
        };
        let r = rect(h);
        click((r.left + s(h, 60), r.top + (y0 + y1) / 2));
        if super::wait(2, shown) {
            thread::sleep(Duration::from_millis(300));
            return true;
        }
    }
    let first = map(data).rows.first().map(|r| r.label.clone());
    println!(
        "      settings page {label:?} did not open: pages {:?}, window {:?}, first row {first:?}",
        read(),
        (rect(h).left, rect(h).top)
    );
    false
}

pub fn front(h: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
    };
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        let _ = SetForegroundWindow(h);
    }
}

pub fn set(pid: u32, data: &Path, (page_label, label): (&str, &str), choice: Option<&str>) -> bool {
    let Some(h) = poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()) else {
        println!("      the settings window did not open");
        return false;
    };
    thread::sleep(Duration::from_millis(500));
    front(h);
    let ok = page(h, data, page_label) && row(h, data, label, false) && choice.is_none_or(|c| choose(pid, data, c));
    super::close(h);
    super::wait(3, || windows(pid, "RustDesktopIcons.Settings").is_empty());
    ok
}

pub fn has_reset(data: &Path, label: &str) -> bool {
    find(&map(data), label).is_some_and(|r| r.link.0 > 0)
}

pub fn max_scroll(h: HWND, data: &Path) -> i32 {
    let total = map(data).rows.last().map_or(0, |r| r.y + r.h);
    let r = rect(h);
    (s(h, TOP + 16) + s(h, total) - (r.bottom - r.top)).max(0)
}

pub fn row(h: HWND, data: &Path, label: &str, reset: bool) -> bool {
    let found = poll(3, || find(&map(data), label).map(|r| (r.y, r.h, r.link)).filter(|l| !reset || l.2.0 > 0));
    let Some((y, hh, (lx, ly))) = found else {
        println!(
            "      settings row {label:?} (reset: {reset}) not found among {:?}",
            map(data).rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
        );
        return false;
    };
    let r = rect(h);
    let (view, at) = (r.bottom - r.top, s(h, TOP + y + if reset { ly } else { hh.min(40) / 2 }));
    let down = at + s(h, 24) > view;
    let want = if down { max_scroll(h, data) } else { 0 };
    let near = || (scrolled(data) - want).abs() <= s(h, 2);
    for _ in 0..3 {
        super::point(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
        thread::sleep(Duration::from_millis(150));
        chord(&[if down { VK_END } else { VK_HOME }]);
        if super::wait(1, near) {
            break;
        }
        super::wheels(!down, 40);
        if super::wait(2, near) {
            break;
        }
    }
    let scroll = scrolled(data);
    let y = r.top + at - scroll;
    if !(r.top + s(h, TOP)..r.bottom - s(h, 8)).contains(&y) {
        println!("      settings row {label:?} is off view: scroll {scroll} of {want}, row at {at}, window {view} px high");
        return false;
    }
    let x = r.left + s(h, if reset { lx } else { SIDE + 150 });
    if std::env::var_os("RDI_TRACE").is_some() {
        use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::WindowFromPoint};
        let on = unsafe { WindowFromPoint(POINT { x, y }) } == h;
        println!("      trace {label:?}: click ({x}, {y}) scroll {scroll}/{want}, on the settings window: {on}");
    }
    let acted = || fs::read_to_string(data.join("settings.clicked")).ok();
    let before = acted();
    click((x, y));
    if !super::wait(5, || acted() != before) {
        println!("      settings row {label:?}: the click at ({x}, {y}) was not handled within 5 s");
        return false;
    }
    thread::sleep(Duration::from_millis(200));
    true
}

pub fn scrolled(data: &Path) -> i32 {
    fs::read_to_string(data.join("settings.scroll")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}
