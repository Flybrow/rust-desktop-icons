#[path = "../support/mod.rs"]
mod support;

mod apart;
mod cameras;
mod films;
mod given;
mod pages;
mod photos;

use serde_json::{Value, json};
use std::{
    fs,
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};
use support::{chord, click, film, glide, menu, point, poll, rect, run::*, scale, wait, windows, work};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const RED: u32 = 0xC8_2828;
const GREEN: u32 = 0x28_A03C;
const BLUE: u32 = 0x28_46C8;
const DECK: &str = "RustDesktopIcons.Deck";
const PANE: &str = "RustDesktopIcons.Pane";
const FENCE: &str = "RustDesktopIcons.Fence";

const SCENES: [Scene; 20] = [
    ("photos", photos::browse),
    ("frames", photos::frames),
    ("slides", photos::slides),
    ("gone", photos::gone),
    ("early", photos::early),
    ("back", photos::back),
    ("given", given::dropped),
    ("shown", given::shown),
    ("links", given::links),
    ("film", films::controls),
    ("resume", films::resume),
    ("extra", films::extra),
    ("apart", apart::pin),
    ("full", apart::full),
    ("mixed", apart::mixed),
    ("camera", cameras::cut),
    ("address", cameras::address),
    ("login", cameras::login),
    ("real", cameras::real),
    ("page", pages::page),
];

fn files() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("rdi-media-files-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        for (name, color) in [("a-red.jpg", RED), ("b-green.jpg", GREEN), ("c-blue.jpg", BLUE)] {
            film::photo(&d.join(name), (640, 480), color).unwrap();
        }
        film::film(&d.join("film.mp4"), (640, 360), &[RED, GREEN, BLUE], 5).unwrap();
        d
    })
}

fn file(name: &str) -> Value {
    json!({"File": files().join(name)})
}

fn link(url: &str) -> Value {
    json!({"Link": {"url": url}})
}

fn media(id: u64, title: &str, from: Value, extra: Value) -> Value {
    let mut m = json!({"from": from, "secs": 0});
    m.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    json!({"id": id, "title": title, "media": m})
}

fn online(host: &str) -> bool {
    let reached = |a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).is_ok();
    let there = (0..20).any(|n| {
        sleep(500 * n.min(1));
        (host, 443).to_socket_addrs().is_ok_and(|mut all| all.any(reached))
    });
    if !there {
        println!("      no network: skipped");
    }
    there
}

fn bare() -> Value {
    json!({"borderless": true, "custom": ["AutoHeight", "Borderless"]})
}

fn quiet() -> Value {
    json!({"play": {"muted": true}})
}

fn start(tag: &str, fences: Value, env: &[(&str, &str)]) -> Run {
    let mut r = Run::new(tag, json!({"fences": fences}), &[], env);
    away();
    r.start();
    r
}

fn center(h: HWND) -> (i32, i32) {
    let r = rect(h);
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn color(h: HWND) -> [i32; 3] {
    let (w, ht, px) = support::painted(h);
    let mut sum = [0i64; 3];
    let spots: Vec<usize> = (0..20).flat_map(|y| (0..20).map(move |x| ((ht * (30 + y) / 80) * w + w * (20 + x) / 80) as usize)).collect();
    for i in &spots {
        let p = px.get(i * 4..i * 4 + 3).unwrap_or(&[0; 3]);
        (0..3).for_each(|c| sum[c] += p[2 - c] as i64);
    }
    sum.map(|s| (s / spots.len() as i64) as i32)
}

fn is(h: HWND, want: u32) -> bool {
    let c = color(h);
    (0..3).all(|i| (c[i] - (want >> (16 - 8 * i) & 0xFF) as i32).abs() < 48)
}

fn turns(h: HWND, want: u32, secs: u64) -> bool {
    wait(secs, || is(h, want))
}

fn tab_of(r: &Run, id: u64) -> Value {
    r.cfg(id)["tabs"][0]["media"].clone()
}

fn topmost(h: HWND) -> bool {
    let style = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
    style & WS_EX_TOPMOST.0 != 0
}

fn hover(h: HWND) -> Option<RECT> {
    let c = center(h);
    glide((c.0 - scale(20), c.1), c);
    poll(3, || windows(0, DECK).first().map(|d| rect(*d)))
}

fn deck(h: HWND, i: i32) -> bool {
    let Some(d) = hover(h) else { return false };
    let (key, pad) = (scale(28), scale(4));
    let x = if i < 0 { d.right - pad + key * i } else { d.left + pad + key * i };
    click((x + key / 2, d.bottom - pad - key / 2));
    sleep(500);
    true
}

fn stretch(h: HWND, (dx, dy): (i32, i32)) {
    let (r, grip) = (rect(h), scale(4));
    support::drag((r.right - grip, r.bottom - grip), (r.right + scale(dx), r.bottom + scale(dy)));
}

fn pick(at: (i32, i32), path: &[&str]) -> bool {
    support::right_click(at);
    let done = menu::open() && menu::pick(path);
    sleep(600);
    done
}

fn same(a: RECT, b: RECT) -> bool {
    [(a.left, b.left), (a.top, b.top), (a.right, b.right), (a.bottom, b.bottom)].iter().all(|(a, b)| (a - b).abs() <= 2)
}

fn main() {
    scenes("media", &SCENES);
    let _ = fs::remove_dir_all(files());
}
