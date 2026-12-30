use super::{
    super::{afloat, prune, show, tab},
    *,
};
use crate::{
    domain::media::{
        link::Link,
        reel::{Facts, Step, next},
    },
    fence::{hwnds, masked},
    tray::timers,
    win::visible,
};
use windows::Win32::Foundation::LPARAM;

const WATCH_MS: u32 = 1000;
const FRONT_MS: u32 = 150;
const SILENT_MS: f64 = 4_000.;
const HALF: usize = 5;

fn what(of: &Source, extra: bool) -> What {
    use crate::domain::media::Shows::*;
    let login = |l: &Link| crate::shell::seal::opened(&l.login);
    match (of, of.shows()) {
        (Source::Link(l), _) if extra => What::Any(l.url.clone(), login(l)),
        _ if extra => What::Any(of.name(), None),
        (Source::Link(l), Some(Camera)) => What::Camera(l.url.clone(), login(l)),
        (Source::Link(l), Some(Page)) => What::Page(l.url.clone()),
        _ => What::Film(of.name()),
    }
}

fn facts(h: HWND, tab: u64, spots: usize) -> Option<Facts> {
    let (active, visible, cramped) = (read(h, |f| f.active().id) == Some(tab), visible(h), super::super::float::cramped(h));
    with(|a| {
        let play = media(a, tab)?.play.clone();
        let s = a.shows.get(&tab).filter(|s| s.film.is_some())?;
        let (r, page) = (s.reel.as_ref(), s.page());
        let camera = s.link().is_some_and(|l| l.shows() == crate::domain::media::Shows::Camera);
        Some(Facts {
            run: r.map_or(Run::Closed, |r| r.run),
            wanted: !play.paused,
            visible,
            seen: active && if page { spots >= HALF && !cramped } else { spots > 0 },
            audible: !play.muted && play.volume > 0,
            poster: page || camera || s.pic.as_ref().is_some_and(|p| p.drawn()),
            page,
            heals: r.is_some_and(|r| r.heals),
            rest_ms: r.map_or(0., |r| now_ms() - r.since),
        })
    })
    .flatten()
}

fn open(h: HWND, tab: u64, on: bool) {
    crate::shell::dark::watch();
    let Some(size) = with(|a| a.shows.get(&tab)?.pic.as_ref().map(|p| p.size)).flatten() else { return };
    let aim = screen::aim(h, size);
    with(|a| {
        let m = media(a, tab)?.clone();
        let s = a.shows.get_mut(&tab)?;
        let what = what(s.film.as_ref()?, s.extra);
        let pane = matches!(what, What::Page(_) | What::Any(..));
        let start = Start {
            what,
            owner: h.0 as isize,
            place: aim.map(|a| a.place(pane)).unwrap_or_default(),
            play: on,
            from: m.play.pos,
            sound: (m.play.volume, m.play.muted),
            looped: !m.once && s.count < 2,
        };
        let reel = Reel::new(&start);
        reel.send(&Order::Open(Box::new(start)));
        s.reel = Some(reel);
        Some(())
    });
}

fn second(tab: u64) -> bool {
    let tube = |s: &super::super::Show| s.link().and_then(Link::page).is_some_and(|p| p.site() == "YouTube");
    let runs = |s: &super::super::Show| s.reel.as_ref().is_some_and(|r| matches!(r.run, Run::Opening | Run::Playing));
    with(|a| a.shows.get(&tab).is_some_and(|s| tube(s) && !s.asked) && a.shows.iter().any(|(id, s)| *id != tab && tube(s) && runs(s)))
        == Some(true)
}

pub fn peek(h: HWND) {
    if let Some((id, _)) = tab(h) {
        open(h, id, false);
        timers::set(timers::FILMS, Some(WATCH_MS));
    }
}

fn act(h: HWND, tab: u64, step: Step) {
    if let Step::Open(on) = step {
        if on && second(tab) {
            with(|a| media(a, tab).map(|m| m.play.paused = true));
            return redraw(h);
        }
        return open(h, tab, on);
    }
    with(|a| {
        let s = a.shows.get_mut(&tab)?;
        let (of, r) = (s.film.clone()?, s.reel.as_mut()?);
        match step {
            Step::Play | Step::Pause => {
                let on = step == Step::Play;
                r.on = on;
                r.send(&Order::Play(on));
                r.turn(if on { Run::Playing } else { Run::Paused });
            }
            Step::Close if r.page || r.kept || r.asked.is_some_and(|t| now_ms() - t > SILENT_MS) => s.reel = None,
            Step::Close if r.asked.is_none() => r.still(tab, &of),
            _ => {}
        }
        Some(())
    });
    if step == Step::Close && with(|a| a.shows.get(&tab).is_some_and(|s| s.reel.is_none())) == Some(true) {
        redraw(h);
    }
}

fn tend(h: HWND) -> bool {
    let tabs = read(h, |f| f.tabs.iter().filter(|t| t.media.is_some()).map(|t| t.id).collect::<Vec<_>>()).unwrap_or_default();
    let film = |id: &u64| with(|a| a.shows.get(id).is_some_and(|s| s.film.is_some())) == Some(true);
    let tabs: Vec<u64> = tabs.into_iter().filter(film).collect();
    let spots = if tabs.is_empty() || masked(h) { 0 } else { slides::spots(h) };
    let mut busy = false;
    for tab in tabs {
        if let Some(f) = facts(h, tab, spots) {
            busy |= f.wanted || f.run != Run::Closed;
            act(h, tab, next(&f));
        }
    }
    busy
}

pub fn watch() {
    prune();
    let busy = hwnds().into_iter().filter(|h| tend(*h)).count() > 0;
    timers::set(timers::FILMS, busy.then_some(WATCH_MS));
    let watched = |h: HWND| afloat(h) && show(h, |s| s.reel.as_ref().is_some_and(|r| r.run == Run::Playing)) == Some(true);
    crate::win::awake(busy && hwnds().into_iter().any(watched));
}

pub fn turned(lp: LPARAM) {
    if crate::shell::dark::turned(lp) {
        watch_soon();
    }
}

pub fn watch_soon() {
    timers::set(timers::FILMS, Some(1));
}

pub fn fronted() {
    if with(|a| a.shows.values().any(|s| s.film.is_some())) == Some(true) {
        timers::set(timers::FILMS, Some(FRONT_MS));
    }
}
