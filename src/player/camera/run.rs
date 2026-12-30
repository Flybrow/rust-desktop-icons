use super::{
    News, Res, Stop, Tell,
    auth::Auth,
    link::{Event, Link},
    mill::Size,
    mjpeg, rtsp,
    screen::Screen,
    show::{Com, Show},
    sound::Level,
    url::Url,
};
use std::{
    mem::replace,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

const FIRST: Duration = Duration::from_secs(2);
const LONGEST: Duration = Duration::from_secs(30);

pub struct Shared {
    pub link: Link,
    pub left: Event,
    pub level: Arc<Level>,
    tell: Tell,
    screen: Mutex<Screen>,
}

impl Shared {
    pub fn new(size: Size, tell: Tell) -> Res<Shared> {
        Ok(Shared { link: Link::new()?, left: Event::new()?, level: Arc::default(), tell, screen: Mutex::new(Screen::new(size)) })
    }

    pub fn tell(&self, n: News) {
        if !self.link.gone() {
            (self.tell)(n);
        }
    }

    pub fn screen(&self) -> MutexGuard<'_, Screen> {
        self.screen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn run(&self, url: &Url, login: Option<(String, String)>) {
        let _com = Com::new();
        let mut auth = Auth::new(login.or(url.login.clone()));
        let (mut pause, mut quiet) = (FIRST, false);
        while !self.link.gone() {
            self.link.begin();
            if !self.link.on() {
                if !replace(&mut quiet, true) {
                    self.tell(News::Paused);
                }
                self.link.wait(None, None);
                continue;
            }
            quiet = false;
            self.tell(News::Waiting);
            let mut show = Show::new(self);
            let stop = self.visit(url, &mut auth, &mut show);
            if show.playing {
                pause = FIRST;
            }
            drop(show);
            if self.link.gone() {
                break;
            }
            self.screen().rest();
            let news = match stop {
                Stop::Gone => continue,
                Stop::Refused => News::Refused,
                Stop::Unsupported(what) => News::Unsupported(what),
                Stop::Lost(why) | Stop::Moved(why) => {
                    self.tell(News::Unreachable(why));
                    self.link.wait(None, Some(Instant::now() + pause));
                    pause = (pause * 2).min(LONGEST);
                    continue;
                }
            };
            quiet = true;
            self.link.turn(false);
            self.tell(news);
        }
        self.left.set();
        self.screen().close();
    }

    fn visit(&self, first: &Url, auth: &mut Auth, show: &mut Show) -> Stop {
        let (mut url, mut stranger) = (first.clone(), Auth::default());
        for _ in 0..5 {
            let auth = if url.host == first.host || url.local() { &mut *auth } else { &mut stranger };
            auth.renew();
            let watch = if url.scheme == "rtsp" { rtsp::watch } else { mjpeg::watch };
            let to = match watch(&url, auth, &self.link, show) {
                Stop::Moved(to) => to,
                stop => return stop,
            };
            let Some(next) = url.moved(&to) else { return Stop::Unsupported(to) };
            (url, stranger) = (next.clone(), Auth::new(next.login));
        }
        Stop::Lost("too many redirections".into())
    }
}
