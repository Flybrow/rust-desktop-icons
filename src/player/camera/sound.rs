use super::{ear::Ear, link::Link, mixer::Mixer, show::Com, speaker::Speaker, voice::Audio};
use std::{
    mem::take,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    thread::Builder,
    time::{Duration, Instant},
};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

const AGAIN: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(2);
const CALM: f32 = 0.05;
const MANY: usize = 100;

#[derive(Default)]
pub struct Level(AtomicU32);

impl Level {
    pub fn set(&self, volume: f32, muted: bool) {
        self.0.store(if muted || volume.is_nan() { 0. } else { volume.clamp(0., 1.) }.to_bits(), Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

struct Post {
    link: Link,
    mail: Mutex<Vec<Vec<u8>>>,
}

impl Post {
    fn mail(&self) -> MutexGuard<'_, Vec<Vec<u8>>> {
        self.mail.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, packet: &[u8]) {
        let mut mail = self.mail();
        if mail.len() < MANY {
            mail.push(packet.to_vec());
        }
        drop(mail);
        self.link.turn(true);
    }
}

pub struct Sound {
    audio: Audio,
    level: Arc<Level>,
    post: Option<Arc<Post>>,
}

impl Sound {
    pub fn new(audio: Audio, level: Arc<Level>) -> Sound {
        Sound { audio, level, post: None }
    }

    pub fn hear(&mut self, packet: &[u8]) {
        if self.level.get() == 0. {
            return self.hush();
        }
        if self.post.is_none() {
            self.post = self.start();
        }
        if let Some(p) = &self.post {
            p.put(packet);
        }
    }

    fn start(&self) -> Option<Arc<Post>> {
        let post = Arc::new(Post { link: Link::new().ok()?, mail: Mutex::default() });
        let (audio, level, own) = (self.audio.clone(), self.level.clone(), post.clone());
        Builder::new().name("sound".into()).spawn(move || play(&audio, &level, &own)).ok()?;
        Some(post)
    }

    fn hush(&mut self) {
        if let Some(p) = self.post.take() {
            p.link.leave();
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.hush();
    }
}

fn play(audio: &Audio, level: &Level, post: &Post) {
    let _com = Com::new();
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let Ok(mut ear) = Ear::new(audio) else { return };
    let mut stage: Option<(Speaker, Mixer)> = None;
    let (mut last, mut next) = (Instant::now(), Instant::now());
    while stage.is_some() || !post.link.gone() {
        match &stage {
            Some((s, _)) => s.ready.wait(IDLE),
            None => _ = post.link.wait(None, None),
        }
        let volume = if post.link.gone() { 0. } else { level.get() };
        if stage.is_none() && volume > 0. && Instant::now() >= next && !post.mail().is_empty() {
            stage = Speaker::open().ok().map(|s| {
                let mixer = Mixer::new(s.rate, s.channels);
                (s, mixer)
            });
            (last, next) = (Instant::now(), Instant::now() + AGAIN);
            let mut mail = post.mail();
            let old = mail.len().saturating_sub(1);
            mail.drain(..old);
        }
        let mail = take(&mut *post.mail());
        let Some((speaker, mixer)) = &mut stage else { continue };
        if !mail.is_empty() {
            last = Instant::now();
        }
        for packet in mail {
            ear.hear(&packet, &mut |pcm, rate, channels| mixer.push(pcm, rate, channels));
        }
        let fine = speaker.fill(|out| mixer.pull(out, volume)).is_ok() && !speaker.moved();
        if !fine || last.elapsed() > IDLE || volume == 0. && mixer.calm() > CALM {
            stage = None;
        }
    }
}

#[cfg(test)]
#[path = "sound_tests.rs"]
mod tests;
