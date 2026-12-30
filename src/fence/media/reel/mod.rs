mod news;
mod tend;

use super::{add, screen, slides};
use crate::{
    app::{App, with},
    domain::media::{
        Media, Source,
        reel::{Fault, Run},
    },
    fence::{read, window},
    player::{self, Order, Place, Start, What},
    store,
    win::now_ms,
};
use std::{
    os::windows::io::OwnedHandle,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};
use windows::Win32::Foundation::HWND;

pub use news::heard;
pub(super) use news::redraw;
pub(super) use tend::{fronted, peek};
pub use tend::{turned, watch, watch_soon};

pub struct Reel {
    pub id: u64,
    pub run: Run,
    pub size: Option<(i32, i32)>,
    pub time: f64,
    pub len: Option<f64>,
    pub why: String,
    pub surface: Option<OwnedHandle>,
    pub window: Option<isize>,
    pub place: Place,
    pub owner: Option<isize>,
    pub page: bool,
    heals: bool,
    on: bool,
    since: f64,
    kept: bool,
    asked: Option<f64>,
}

impl Reel {
    fn new(start: &Start) -> Self {
        let own = matches!(start.what, What::Page(_) | What::Any(..));
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Relaxed),
            run: Run::Opening,
            size: None,
            time: start.from,
            len: None,
            why: String::new(),
            surface: None,
            window: None,
            place: start.place,
            owner: own.then_some(start.owner),
            page: matches!(start.what, What::Page(_)),
            heals: matches!(start.what, What::Camera(..)),
            on: start.play,
            since: now_ms(),
            kept: false,
            asked: None,
        }
    }

    pub fn failed(&self) -> bool {
        self.fault().is_some()
    }

    pub fn fault(&self) -> Option<Fault> {
        if let Run::Failed(f) = self.run { Some(f) } else { None }
    }

    fn lives(&self) -> bool {
        self.fault().is_none_or(|f| self.heals && f == Fault::Unreachable)
    }

    pub fn helped(&self) -> bool {
        self.fault() == Some(Fault::Unsupported) && !self.page && !self.why.starts_with("text/")
    }

    pub fn put(&mut self, place: Place) {
        if std::mem::replace(&mut self.place, place) != place {
            self.send(&Order::Place(place));
        }
    }

    pub fn send(&self, order: &Order) {
        player::send(self.id, order);
    }

    pub fn jump(&mut self, to: f64) {
        (self.time, self.kept, self.asked) = (to, false, None);
        self.send(&Order::Seek(to));
    }

    fn turn(&mut self, run: Run) {
        if self.run != run {
            (self.run, self.since, self.kept) = (run, now_ms(), self.kept && run == Run::Paused);
        }
    }

    fn still(&mut self, tab: u64, of: &Source) {
        self.asked = Some(now_ms());
        self.send(&Order::Snap(store::still(tab, &of.name())));
    }
}

impl Drop for Reel {
    fn drop(&mut self) {
        self.send(&Order::Close);
    }
}

pub(super) fn media(a: &mut App, tab: u64) -> Option<&mut Media> {
    a.cfg.fences.iter_mut().flat_map(|f| &mut f.tabs).find(|t| t.id == tab)?.media.as_mut()
}

fn place_of(id: u64) -> Option<(u64, Option<HWND>)> {
    let tab = with(|a| a.shows.iter().find(|(_, s)| s.reel.as_ref().is_some_and(|r| r.id == id)).map(|(t, _)| *t)).flatten()?;
    let fence = with(|a| a.cfg.fences.iter().find(|f| f.tabs.iter().any(|t| t.id == tab)).map(|f| f.id)).flatten()?;
    Some((tab, window(fence).filter(|h| read(*h, |f| f.active().id) == Some(tab))))
}

fn reel<R>(tab: u64, f: impl FnOnce(&mut Reel, &mut App) -> R) -> Option<R> {
    with(|a| {
        let mut r = a.shows.get_mut(&tab)?.reel.take()?;
        let out = f(&mut r, a);
        a.shows.get_mut(&tab)?.reel = Some(r);
        Some(out)
    })
    .flatten()
}
