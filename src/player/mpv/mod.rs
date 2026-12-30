use super::{
    engine::{Engine, Still, Tell, still_size},
    orders::{News, Place},
    pane::{self, Pane},
};
use crate::shell::picture::Picture;
use pipe::{Heard, Pipe, raw};
use serde_json::{Value, json};
use start::Running;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use talk::{Act, TICK_MS, Talk};
use windows::Win32::System::Threading::INFINITE;

mod args;
mod pipe;
mod start;
mod talk;
#[cfg(test)]
mod tests;

pub use args::signed;

const LONGEST: usize = 1 << 20;
const FAREWELL_MS: u32 = 400;
const SHOT_MS: u64 = 1500;
const NO_RUNTIME: u32 = 0xC000_0135;

struct Line {
    pipe: Pipe,
    run: Running,
    talk: Mutex<Talk>,
    tell: Tell,
    pane: isize,
    gone: AtomicBool,
    shot: Mutex<Option<Sender<bool>>>,
}

pub struct Mpv {
    line: Arc<Line>,
    pane: Pane,
    cache: PathBuf,
    sound: Option<(f64, bool)>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Line {
    fn say(&self, words: &Value) {
        self.pipe.write(format!("{words}\n").as_bytes());
    }

    fn with<R>(&self, f: impl FnOnce(&mut Talk) -> R) -> R {
        f(&mut held(&self.talk))
    }

    fn act(&self, all: impl IntoIterator<Item = Act>) {
        for act in all {
            match act {
                Act::Say(words) => self.say(&words),
                _ if self.gone.load(Relaxed) => {}
                Act::Tell(news) => (self.tell)(news),
                Act::Show => pane::show(self.pane, true),
                Act::Shot(taken) => _ = held(&self.shot).take().map(|to| to.send(taken)),
            }
        }
    }

    fn listen(&self) {
        let (mut waiting, mut room, mut last) = (vec![], [0; 4096], Instant::now());
        self.act(self.with(|t| t.hello()));
        loop {
            let patience = if self.with(|t| t.idle()) { INFINITE } else { TICK_MS };
            match self.pipe.read(&mut room, patience) {
                Heard::Bytes(n) => waiting.extend_from_slice(&room[..n]),
                Heard::Quiet => {}
                Heard::Closed => break,
            }
            while let Some(end) = waiting.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = waiting.drain(..=end).collect();
                self.act(self.with(|t| t.hear(&line)));
            }
            if waiting.len() > LONGEST {
                waiting.clear();
            }
            if last.elapsed() >= Duration::from_millis(TICK_MS as u64) {
                last = Instant::now();
                self.act(self.with(|t| t.tick()));
            }
        }
        let why = if self.run.ended(2000) == Some(NO_RUNTIME) { "runtime" } else { "crash" };
        self.act(self.with(|t| t.fail(News::Unreachable(why.into()))));
    }
}

fn read(file: &Path) -> Option<Still> {
    let shot = Picture::open(file).ok()?;
    let (w, h) = still_size(shot.size());
    Some(Still { w, h, px: shot.draw([0., 0., 1., 1.], (w, h)).ok()? })
}

impl Mpv {
    pub fn open(exe: &Path, source: &str, live: bool, pane: Pane, tell: Tell) -> Result<Self, String> {
        let folder = exe.parent().filter(|_| exe.is_file()).ok_or("missing")?;
        start::dress(folder);
        let code = |e: windows::core::Error| format!("start {:#010x}", e.code().0);
        let (pipe, handed) = Pipe::pair().map_err(code)?;
        let at = pane.hwnd().0 as isize;
        let args = args::options(at, raw(&handed).0 as isize, source, live);
        let run = start::start(exe, &args, handed).map_err(code)?;
        let line =
            Arc::new(Line { pipe, run, talk: Talk::new(source, live).into(), tell, pane: at, gone: false.into(), shot: Mutex::default() });
        (line.tell)(News::Window(at));
        let heard = line.clone();
        thread::Builder::new().name("mpv".into()).spawn(move || heard.listen()).map_err(|e| e.to_string())?;
        Ok(Self { line, pane, cache: folder.join(args::CACHE), sound: None })
    }

    pub fn repeat(&mut self, on: bool) {
        self.line.act(self.line.with(|t| t.repeat(on)));
    }

    fn set(&self, name: &str, value: Value) {
        self.line.say(&json!({ "command": ["set_property", name, value] }));
    }
}

impl Engine for Mpv {
    fn place(&mut self, at: Place) {
        self.pane.put(&at);
        self.line.act(self.line.with(|t| t.part(at.crop, at.size)));
    }

    fn play(&mut self, on: bool) {
        self.line.act(self.line.with(|t| t.play(on)));
    }

    fn seek(&mut self, to: f64) {
        self.line.act(self.line.with(|t| t.seek(to)));
    }

    fn sound(&mut self, volume: f32, muted: bool) {
        let volume = if volume.is_finite() { volume.clamp(0., 1.) as f64 } else { 0. };
        let now = (volume, !muted && volume > 0.);
        let old = self.sound.replace(now);
        if now.1 && old.map(|o| o.0) != Some(volume) {
            self.set("volume", (100. * volume.cbrt()).into());
        }
        if old.map(|o| o.1) != Some(now.1) {
            self.set("aid", if now.1 { "auto" } else { "no" }.into());
        }
    }

    fn snap(&mut self) -> Option<Still> {
        if self.line.run.ended(0).is_some() {
            return None;
        }
        let (to, taken) = channel();
        let file = self.cache.join(format!("{:x}.jpg", self.line.pane));
        std::fs::create_dir_all(&self.cache).ok()?;
        *held(&self.line.shot) = Some(to);
        self.line.act([talk::shot(file.to_str()?)]);
        let still = taken.recv_timeout(Duration::from_millis(SHOT_MS)).is_ok_and(|t| t).then(|| read(&file)).flatten();
        let _ = std::fs::remove_file(&file);
        still
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        self.line.gone.store(true, Relaxed);
        self.pane.show(false);
        self.line.say(&json!({ "command": ["quit"] }));
        if self.line.run.ended(FAREWELL_MS).is_none() {
            self.line.run.stop();
        }
    }
}
