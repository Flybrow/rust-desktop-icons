use super::{
    camera::Camera,
    engine::{Engine, Still, Tell},
    extra,
    film::Film,
    mpv::{Mpv, signed},
    orders::{Login, News, Order, Start, What, line, read},
    pane::Pane,
    web::Growing,
};
use crate::shell::picture::keep;
use std::{
    collections::HashMap,
    io::{BufRead, Write, stdin, stdout},
    path::Path,
    sync::{
        Arc, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
        Threading::GetCurrentThreadId,
    },
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        WindowsAndMessaging::*,
    },
};

const WM_WORK: u32 = WM_APP + 1;
const IDLE_MS: u32 = 5_000;

pub(super) enum Work {
    Order(u64, Order),
    Event(u64, u32, usize, u32),
    Film(u64, String),
    Gone,
}

static QUEUE: OnceLock<(u32, Sender<Work>)> = OnceLock::new();

pub(super) fn queue(work: Work) {
    if let Some((thread, tx)) = QUEUE.get() {
        let _ = tx.send(work);
        let _ = unsafe { PostThreadMessageW(*thread, WM_WORK, WPARAM(0), LPARAM(0)) };
    }
}

fn tell(id: u64) -> Tell {
    Arc::new(move |n: News| {
        let mut out = stdout().lock();
        if out.write_all(line(id, &n).as_bytes()).and_then(|_| out.flush()).is_err() {
            std::process::exit(0);
        }
    })
}

fn listen() {
    for l in stdin().lock().lines().map_while(Result::ok) {
        if let Some((id, order)) = read(&l) {
            queue(Work::Order(id, order));
        }
    }
    queue(Work::Gone);
    thread::sleep(std::time::Duration::from_secs(3));
    std::process::exit(0);
}

fn filmed(kind: &str) -> bool {
    ["video/", "audio/", "application/octet-stream"].iter().any(|k| kind.starts_with(k)) || kind.contains("mpegurl")
}

fn camera(id: u64, url: &str, s: &Start, login: &Option<Login>) -> Camera {
    let (tell, address) = (tell(id), url.to_string());
    let tell = Arc::new(move |n: News| match n {
        News::Unsupported(kind) if filmed(&kind) => queue(Work::Film(id, address.clone())),
        n => tell(n),
    });
    let mut c = Camera::open(url, login.clone(), s.place.size, tell);
    c.place(s.place);
    c
}

fn any(id: u64, source: &str, login: &Option<Login>, s: &Start) -> Result<Mpv, News> {
    let exe = extra::exe().ok_or_else(|| News::Unsupported("missing".into()))?;
    let (live, source) = (login.is_some() || source.starts_with("rtsp"), login.as_ref().map_or(source.into(), |l| signed(source, l)));
    let pane = Pane::new(s.owner, &s.place, true).map_err(|e| News::Unsupported(e.message()))?;
    let mut m = Mpv::open(&exe, &source, live, pane, tell(id)).map_err(News::Unsupported)?;
    m.repeat(s.looped);
    m.place(s.place);
    if s.from > 0. {
        m.seek(s.from);
    }
    Ok(m)
}

fn open(id: u64, s: Start) -> Option<Player> {
    let engine: Result<Box<dyn Engine>, News> = match &s.what {
        What::Film(url) => Film::open(id, url, &s, tell(id)).map(|f| Box::new(f) as _).map_err(|e| News::Unsupported(e.message())),
        What::Camera(url, login) => Ok(Box::new(camera(id, url, &s, login))),
        What::Page(url) => Growing::open(url, &s, tell(id), move |e| queue(Work::Event(id, e, 0, 0))).map(|w| Box::new(w) as _),
        What::Any(source, login) => any(id, source, login, &s).map(|m| Box::new(m) as _),
    };
    let mut engine = engine.inspect_err(|n| tell(id)(n.clone())).ok()?;
    if !matches!(s.what, What::Film(_)) {
        engine.sound(s.sound.0 as f32 / 100., s.sound.1);
        engine.play(s.play);
    }
    Some(Player { start: s, engine })
}

fn snap(e: &mut dyn Engine, to: &Path) -> bool {
    let Some(Still { w, h, px }) = e.snap() else { return false };
    keep(&px, (w, h), to).is_some()
}

struct Player {
    start: Start,
    engine: Box<dyn Engine>,
}

type Players = HashMap<u64, Player>;

fn begin(all: &mut Players, id: u64, s: Start) {
    drop(all.remove(&id));
    all.extend(open(id, s).map(|p| (id, p)));
}

fn obey(all: &mut Players, id: u64, order: Order) {
    if let Order::Open(s) = order {
        return begin(all, id, *s);
    }
    let Some(Player { start: s, engine: e }) = all.get_mut(&id) else { return };
    match order {
        Order::Place(p) => {
            s.place = p;
            e.place(p);
        }
        Order::Play(on) => {
            s.play = on;
            e.play(on);
        }
        Order::Seek(to) => e.seek(to),
        Order::Sound(v, muted) => {
            s.sound = (v, muted);
            e.sound(v as f32 / 100., muted);
        }
        Order::Snap(to) => {
            if snap(e.as_mut(), &to) {
                tell(id)(News::Kept(to));
            }
        }
        Order::Close => drop(all.remove(&id)),
        Order::Open(_) => {}
    }
}

fn serve(rx: &Receiver<Work>, all: &mut Players) -> bool {
    for work in rx.try_iter() {
        match work {
            Work::Order(id, order) => obey(all, id, order),
            Work::Event(id, e, a, b) => _ = all.get_mut(&id).map(|p| p.engine.heard((e, a, b))),
            Work::Film(id, url) => {
                if let Some(p) = all.remove(&id) {
                    begin(all, id, Start { what: What::Film(url), ..p.start });
                }
            }
            Work::Gone => return false,
        }
    }
    true
}

pub fn run() {
    let (tx, rx) = channel();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = QUEUE.set((GetCurrentThreadId(), tx));
        thread::spawn(listen);
        let mut all = Players::new();
        let mut idle = SetTimer(None, 0, IDLE_MS, None);
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.hwnd.is_invalid() && m.message == WM_WORK {
                if !serve(&rx, &mut all) {
                    break;
                }
            } else if m.hwnd.is_invalid() && m.message == WM_TIMER && m.wParam.0 == idle {
                break;
            } else {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if all.is_empty() == (idle == 0) {
                if idle != 0 {
                    let _ = KillTimer(None, idle);
                }
                idle = if all.is_empty() { SetTimer(None, 0, IDLE_MS, None) } else { 0 };
            }
        }
        drop(all);
    }
    std::process::exit(0);
}
