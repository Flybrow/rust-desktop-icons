use super::{Res, Stop};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0},
    System::Threading::*,
};

pub struct Event(OwnedHandle);

impl Event {
    pub fn new() -> Res<Event> {
        Ok(Event(unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, false, false, None)?.0) }))
    }

    pub fn set(&self) {
        let _ = unsafe { SetEvent(self.raw()) };
    }

    pub fn wait(&self, time: Duration) {
        unsafe { WaitForSingleObject(self.raw(), time.as_millis() as u32 + 1) };
    }

    pub fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }
}

pub struct Link {
    on: AtomicBool,
    gone: AtomicBool,
    cut: AtomicBool,
    wake: Event,
    agent: Mutex<Option<ureq::Agent>>,
}

impl Link {
    pub fn new() -> Res<Link> {
        Ok(Link { on: true.into(), gone: false.into(), cut: false.into(), wake: Event::new()?, agent: Mutex::new(None) })
    }

    pub fn turn(&self, on: bool) {
        self.on.store(on, SeqCst);
        if on { self.wake.set() } else { self.cut() }
    }

    pub fn leave(&self) {
        self.gone.store(true, SeqCst);
        self.cut();
    }

    fn cut(&self) {
        self.cut.store(true, SeqCst);
        self.wake.set();
        let agent = self.agent.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(a) = agent {
            a.shutdown();
        }
    }

    pub fn begin(&self) {
        self.cut.store(false, SeqCst);
    }

    pub fn hold(&self, agent: &ureq::Agent) -> Res<()> {
        *self.agent.lock().unwrap_or_else(PoisonError::into_inner) = Some(agent.clone());
        self.check()
    }

    pub fn on(&self) -> bool {
        self.on.load(SeqCst)
    }

    pub fn gone(&self) -> bool {
        self.gone.load(SeqCst)
    }

    pub fn check(&self) -> Res<()> {
        if self.on() && !self.gone() && !self.cut.load(SeqCst) { Ok(()) } else { Err(Stop::Gone) }
    }

    pub fn wait(&self, ready: Option<&Event>, until: Option<Instant>) -> bool {
        let left = until.map(|u| u.saturating_duration_since(Instant::now()));
        let ms = left.map_or(INFINITE, |l| (l + Duration::from_micros(999)).as_millis().min(3_600_000) as u32);
        let own = [Some(self.wake.raw()), ready.map(Event::raw)];
        let all: Vec<HANDLE> = own.into_iter().flatten().collect();
        unsafe { WaitForMultipleObjects(&all, false, ms) == WAIT_OBJECT_0 }
    }
}
