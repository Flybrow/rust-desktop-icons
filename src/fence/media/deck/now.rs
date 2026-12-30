use super::super::{afloat, filled, screen, tab};
use crate::{
    app::with,
    domain::media::{
        Shows, Source,
        deck::{Deck, Kind, deck},
        reel::Run,
    },
    win::scale,
};
use windows::Win32::Foundation::HWND;

pub struct Now {
    pub kind: Kind,
    pub playing: bool,
    pub muted: bool,
    pub volume: u8,
    pub time: f64,
    pub len: Option<f64>,
    pub apart: bool,
    pub full: bool,
}

pub fn now(h: HWND) -> Option<Now> {
    let ((id, m), apart, full) = (tab(h)?, afloat(h), filled(h));
    with(|a| {
        let s = a.shows.get(&id)?;
        let (of, r) = (s.film.as_ref()?, s.reel.as_ref());
        let len = r.and_then(|r| r.len);
        let live = of.shows() == Some(Shows::Camera) || matches!(of, Source::Link(_)) && len.is_none();
        Some(Now {
            kind: Kind { live, many: s.count > 1, apart: apart && !full },
            playing: !m.play.paused && r.is_none_or(|r| matches!(r.run, Run::Opening | Run::Playing)),
            muted: m.play.muted || m.play.volume == 0,
            volume: m.play.volume,
            time: r.map_or(m.play.pos, |r| r.time),
            len,
            apart,
            full,
        })
    })
    .flatten()
}

pub fn plan(h: HWND) -> Option<(Deck, Now)> {
    let n = now(h)?;
    Some((deck(screen::area(h)?, n.kind, |v| scale(h, v))?, n))
}
