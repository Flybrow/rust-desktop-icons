use super::{FOLDER, MISSING, Page, Web, page};
use crate::player::{
    engine::{Engine, Tell},
    orders::{News, Place, Size, Start},
    pane::Pane,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
};

const SMALL: Size = (800, 450);
const AHEAD_S: f64 = 0.6;
const READY: u32 = 1;
const RUNS: u32 = 2;

pub struct Growing {
    page: Page,
    owner: isize,
    again: bool,
    tell: Tell,
    ready: Arc<dyn Fn(u32) + Send + Sync>,
    now: Web,
    next: Option<(Web, Arc<AtomicBool>)>,
    soft: bool,
    place: Place,
    play: bool,
    sound: (f32, bool),
    at: Arc<AtomicU64>,
    on: Arc<AtomicBool>,
}

fn small((w, h): Size) -> bool {
    w * h <= SMALL.0 * SMALL.1
}

fn start(page: &Page, owner: isize, place: Place, soft: bool, tell: Tell) -> Result<Web, News> {
    let pane = Pane::new(owner, &place, false).map_err(|e| News::Unsupported(e.message()))?;
    Web::open(page, &crate::store::root().join(FOLDER), soft, pane, tell).map_err(|why| match why.as_str() {
        MISSING => News::Unsupported(why),
        _ => News::Unreachable(why),
    })
}

impl Growing {
    pub fn open(url: &str, s: &Start, tell: Tell, ready: impl Fn(u32) + Send + Sync + 'static) -> Result<Self, News> {
        let page = page(url).ok_or(News::Refused)?;
        let (at, on, soft) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)), small(s.place.size));
        let noted: Tell = {
            let (tell, at, on) = (tell.clone(), at.clone(), on.clone());
            Arc::new(move |n| {
                match n {
                    News::Playing => on.store(true, Relaxed),
                    News::Paused | News::Ended => on.store(false, Relaxed),
                    News::Time(t, len) => at.store(len.map_or(0., |_| t).to_bits(), Relaxed),
                    _ => {}
                }
                tell(n)
            })
        };
        let mut now = start(&page, s.owner, s.place, soft, noted)?;
        now.repeat(s.looped);
        if s.from > 0. && !matches!(page, Page::List { .. }) {
            now.seek(s.from);
        }
        let (owner, again, place, play, sound) = (s.owner, s.looped, s.place, s.play, (0., true));
        Ok(Self { page, owner, again, tell, ready: Arc::new(ready), now, next: None, soft, place, play, sound, at, on })
    }

    fn grow(&mut self) {
        let fixed = matches!(self.page, Page::List { .. } | Page::Clip(_));
        if !self.soft || self.next.is_some() || !self.play || !self.on.load(Relaxed) || small(self.place.size) || fixed {
            return;
        }
        let live = Arc::new(AtomicBool::new(false));
        let (tell, ready, heard) = (self.tell.clone(), self.ready.clone(), live.clone());
        let wait: Tell = Arc::new(move |n| match n {
            n if heard.load(Relaxed) => tell(n),
            News::Paused => ready(READY),
            News::Playing => ready(RUNS),
            _ => {}
        });
        let hidden = Place { shown: false, ..self.place };
        self.next = start(&self.page, self.owner, hidden, false, wait).ok().map(|mut w| {
            w.repeat(self.again);
            w.play(false);
            w.0.pane.under(&self.now.0.pane);
            (w, live)
        });
    }
}

impl Engine for Growing {
    fn place(&mut self, at: Place) {
        self.place = at;
        self.now.place(at);
        self.grow();
    }

    fn play(&mut self, on: bool) {
        self.play = on;
        self.now.play(on);
    }

    fn seek(&mut self, to: f64) {
        self.now.seek(to);
    }

    fn sound(&mut self, volume: f32, muted: bool) {
        self.sound = (volume, muted);
        self.now.sound(volume, muted);
    }

    fn heard(&mut self, (event, ..): (u32, usize, u32)) {
        let Some((mut next, live)) = self.next.take().filter(|_| self.play && self.on.load(Relaxed)) else { return };
        next.place(self.place);
        if event == READY {
            let at = f64::from_bits(self.at.load(Relaxed));
            if at > 0. {
                next.seek(at + AHEAD_S);
            }
            next.play(true);
            self.next = Some((next, live));
            return;
        }
        live.store(true, Relaxed);
        next.sound(self.sound.0, self.sound.1);
        (self.tell)(News::Window(next.window()));
        (self.now, self.soft) = (next, false);
    }
}
