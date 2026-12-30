use super::{
    super::{active, ask, deck, float, more, refresh},
    *,
};
use crate::{
    domain::media::reel::fault,
    fence::{hwnds, render, view},
    mail,
    player::{Heard, News},
    report,
};
use windows::Win32::{Foundation::LPARAM, UI::Input::KeyboardAndMouse::VIRTUAL_KEY};

const FIRST_S: f64 = 1.;
const YOUNG_MS: f64 = 5_000.;
const LATE_MS: f64 = 500.;

pub fn heard(lp: LPARAM) {
    match mail::take::<Heard>(lp) {
        Some(Heard::Gone(turn)) => player::gone(turn).into_iter().for_each(lost),
        Some(Heard::Extra(f)) => more::heard(f),
        Some(Heard::Surface(id, handle)) => {
            if let Some((tab, h)) = place_of(id) {
                reel(tab, |r, _| r.surface = Some(handle));
                h.into_iter().for_each(screen::sync);
            }
        }
        Some(Heard::News(id, n)) => {
            if let Some((tab, h)) = place_of(id) {
                news(tab, h, n);
            }
        }
        _ => {}
    }
}

fn news(tab: u64, h: Option<HWND>, n: News) {
    match n {
        News::Size(w, ht) => {
            let size = (w.max(1), ht.max(1));
            reel(tab, |r, _| r.size = Some(size));
            let fit = with(|a| {
                let s = a.shows.get_mut(&tab)?;
                if let Some(p) = &mut s.pic {
                    p.size = size;
                }
                s.fit.take()
            });
            let Some(h) = h else { return };
            match fit.flatten() {
                Some(at) => add::settle(h, size, at),
                None => redraw(h),
            }
        }
        News::Window(w) => {
            reel(tab, |r, _| r.window = Some(w));
            h.into_iter().for_each(screen::sync);
        }
        News::Playing => ran(tab, h, Run::Playing),
        News::Paused => ran(tab, h, Run::Paused),
        News::Sound(volume, muted) => {
            with(|a| media(a, tab).map(|m| (m.play.volume, m.play.muted) = (volume, muted)));
        }
        News::Key(k) => h.into_iter().for_each(|h| float::pressed(h, VIRTUAL_KEY(k))),
        News::Waiting | News::Surface(_) => {}
        News::Time(t, len) => {
            time(tab, t, len);
            h.into_iter().for_each(deck::refresh);
        }
        News::Ended => ended(tab, h),
        News::Refused => failed(tab, h, Fault::Refused, String::new()),
        News::Unreachable(why) => failed(tab, h, fault(&why), why),
        News::Unsupported(why) => failed(tab, h, Fault::Unsupported, why),
        News::Kept(_) => {
            reel(tab, |r, _| (r.kept, r.asked) = (true, None));
            h.into_iter().for_each(refresh);
        }
    }
}

pub fn redraw(h: HWND) {
    view(h, |v| v.frame = None);
    render(h);
}

fn first(r: &mut Reel, a: &App, tab: u64) {
    let blank = a.shows.get(&tab).filter(|s| !r.page && s.pic.as_ref().is_some_and(|p| !p.drawn()));
    if let Some(of) = blank.and_then(|s| s.film.as_ref()).filter(|_| r.asked.is_none() && !r.kept) {
        r.still(tab, of);
    }
}

fn ran(tab: u64, h: Option<HWND>, run: Run) {
    let was = reel(tab, |r, a| {
        let was = r.run;
        let own = if run == Run::Paused { r.on } else { r.on || now_ms() - r.since > LATE_MS };
        if r.page && was != run && own {
            media(a, tab).into_iter().for_each(|m| m.play.paused = run == Run::Paused);
        }
        r.turn(run);
        if run == Run::Paused {
            first(r, a, tab);
        }
        was
    });
    let Some(h) = h else { return };
    if matches!(was, Some(Run::Failed(_) | Run::Opening)) { redraw(h) } else { deck::refresh(h) }
}

fn time(tab: u64, t: f64, len: Option<f64>) {
    reel(tab, |r, a| {
        (r.time, r.len) = (t, len);
        if let Some(m) = media(a, tab) {
            m.play.pos = if len.is_some() { t } else { 0. };
        }
        if r.run == Run::Playing && t >= FIRST_S {
            first(r, a, tab);
        }
    });
}

fn ended(tab: u64, h: Option<HWND>) {
    let many = with(|a| a.shows.get(&tab).is_some_and(|s| s.count > 1)) == Some(true);
    reel(tab, |r, a| {
        r.turn(Run::Paused);
        if let Some(m) = media(a, tab) {
            (m.play.pos, m.play.paused) = (0., !many);
        }
    });
    if let Some(h) = h {
        if many { ask(h, 1) } else { deck::refresh(h) }
    }
}

fn failed(tab: u64, h: Option<HWND>, fault: Fault, why: String) {
    let Some((was, helped)) = reel(tab, |r, _| {
        let was = r.run;
        r.turn(Run::Failed(fault));
        (r.since, r.why) = (now_ms(), why.clone());
        if !r.lives() {
            (r.surface, r.window) = (None, None);
            r.send(&Order::Close);
        }
        (was, r.helped())
    }) else {
        return;
    };
    if was != Run::Failed(fault) {
        report::log(&format!("media: {fault:?} {why}"));
    }
    let extra = || with(|a| a.shows.get_mut(&tab).filter(|s| !s.extra).map(|s| s.extra())).flatten().is_some();
    if helped && player::extra::exe().is_some() && extra() {
        return watch_soon();
    }
    if let Some(h) = h {
        redraw(h);
        slides::arm(h);
    }
}

fn lost(well: bool) {
    if !well {
        report::log("the player stopped");
    }
    with(|a| {
        for s in a.shows.values_mut() {
            let Some(r) = s.reel.as_mut().filter(|r| r.lives()) else { continue };
            (r.surface, r.window) = (None, None);
            let young = r.run == Run::Opening || now_ms() - r.since < YOUNG_MS;
            s.falls = if young { s.falls + 1 } else { 0 };
            if s.falls > 1 {
                r.turn(Run::Failed(Fault::Unsupported));
            } else {
                s.reel = None;
            }
        }
    });
    hwnds().into_iter().filter(|h| active(*h)).for_each(redraw);
    watch_soon();
}
