use super::{
    child::{Work, queue},
    engine::{Engine, Still, Tell, still_size},
    gpu::Gpu,
    live::Live,
    orders::{News, Place, Size, Start},
};
use std::{sync::Arc, time::Instant};
use windows::{
    Win32::{
        Foundation::{E_FAIL, RECT},
        Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Media::MediaFoundation::*,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::*,
};

const STEP: f64 = 0.4;
const UNKNOWN: [HRESULT; 4] =
    [MF_E_UNSUPPORTED_BYTESTREAM_TYPE, MF_E_TOPO_CODEC_NOT_FOUND, MF_E_INVALIDMEDIATYPE, MF_E_INVALID_FILE_FORMAT];

#[implement(IMFMediaEngineNotify)]
struct Ear(u64);

impl IMFMediaEngineNotify_Impl for Ear_Impl {
    fn EventNotify(&self, event: u32, a: usize, b: u32) -> Result<()> {
        queue(Work::Event(self.0, event, a, b));
        Ok(())
    }
}

pub struct Film {
    engine: IMFMediaEngineEx,
    gpu: Arc<Gpu>,
    tell: Tell,
    place: Place,
    from: f64,
    size: Size,
    told: f64,
    broken: bool,
    far: bool,
    live: Option<Live>,
    began: Instant,
}

impl Film {
    pub fn open(id: u64, url: &str, s: &Start, tell: Tell) -> Result<Self> {
        let (gpu, far) = (Gpu::shared()?, url.contains("://"));
        unsafe {
            let (mut at, ear) = (None, IMFMediaEngineNotify::from(Ear(id)));
            MFCreateAttributes(&mut at, 3)?;
            let at = at.ok_or(E_FAIL)?;
            at.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ear)?;
            at.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &gpu.manager)?;
            at.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let maker: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine: IMFMediaEngineEx = maker.CreateInstance(0, &at)?.cast()?;
            engine.EnableWindowlessSwapchainMode(true)?;
            engine.SetLoop(s.looped)?;
            engine.SetAutoPlay(s.play)?;
            let mut film = Self {
                engine,
                gpu,
                tell,
                place: s.place,
                from: s.from,
                size: (0, 0),
                told: -1.,
                broken: false,
                far,
                live: None,
                began: Instant::now(),
            };
            film.sound(s.sound.0 as f32 / 100., s.sound.1);
            film.engine.SetSource(&BSTR::from(url))?;
            Ok(film)
        }
    }

    fn metadata(&mut self) -> Result<()> {
        unsafe {
            let (mut w, mut h, mut ax, mut ay) = (0, 0, 0, 0);
            self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h))?;
            let _ = self.engine.GetVideoAspectRatio(Some(&mut ax), Some(&mut ay));
            let wide = if ax > 0 && ay > 0 { (h as u64 * ax as u64 / ay as u64) as i32 } else { w as i32 };
            self.size = (wide.max(1), (h as i32).max(1));
            (self.tell)(News::Size(self.size.0, self.size.1));
            let len = self.engine.GetDuration();
            if self.far && len.is_infinite() {
                self.follow(0., false);
            } else if self.from > 0. && (len.is_nan() || self.from < len - 1.) {
                self.engine.SetCurrentTime(self.from)?;
            }
            self.shape()?;
            (self.tell)(News::Surface(self.engine.GetVideoSwapchainHandle()?.0 as isize));
        }
        Ok(())
    }

    fn shape(&self) -> Result<()> {
        let ([left, top, right, bottom], (w, h)) = (self.place.crop, self.place.size);
        let (from, to) = (MFVideoNormalizedRect { left, top, right, bottom }, RECT { left: 0, top: 0, right: w.max(1), bottom: h.max(1) });
        unsafe { self.engine.UpdateVideoStream(Some(&from), Some(&to), None) }
    }

    fn clock(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn edge(&self) -> Option<f64> {
        let endless = self.far && unsafe { self.engine.GetDuration() }.is_infinite();
        let all = endless.then(|| unsafe { self.engine.GetSeekable() }.ok()).flatten()?;
        unsafe { all.GetEnd(all.GetLength().checked_sub(1)?) }.ok()
    }

    fn follow(&mut self, now: f64, stalled: bool) {
        let (Some(end), clock) = (self.edge(), self.clock()) else { return };
        let to = match &mut self.live {
            Some(l) if stalled => l.stalled(end, clock),
            Some(l) => l.tick(now, end, clock),
            None => Some(self.live.insert(Live::new(end, clock)).newest(end, clock)),
        };
        if let Some(to) = to {
            let _ = unsafe { self.engine.SetCurrentTime(to) };
        }
    }

    fn time(&mut self, always: bool) {
        let (now, len) = unsafe { (self.engine.GetCurrentTime(), self.engine.GetDuration()) };
        self.follow(now, false);
        if always || (now - self.told).abs() >= STEP {
            self.told = now;
            (self.tell)(News::Time(now, Some(len).filter(|l| l.is_finite() && *l > 0.)));
        }
    }

    fn fault(&mut self, kind: usize, code: u32) {
        if std::mem::replace(&mut self.broken, true) {
            return;
        }
        let code = HRESULT(code as i32);
        let why = format!("{} ({:#010X})", code.message(), code.0);
        let lost = kind == MF_MEDIA_ENGINE_ERR_NETWORK.0 as usize || self.far && !UNKNOWN.contains(&code);
        (self.tell)(if lost { News::Unreachable(why) } else { News::Unsupported(why) });
    }
}

impl Engine for Film {
    fn place(&mut self, at: Place) {
        let fresh = (at.crop, at.size) != (self.place.crop, self.place.size);
        self.place = at;
        if fresh && self.size.0 > 0 {
            let _ = self.shape();
        }
    }

    fn play(&mut self, on: bool) {
        let (end, clock) = (self.edge(), self.clock());
        if let (true, Some(l), Some(end)) = (on, self.live.as_mut(), end) {
            let to = l.newest(end, clock);
            let _ = unsafe { self.engine.SetCurrentTime(to) };
        }
        let _ = unsafe { if on { self.engine.Play() } else { self.engine.Pause() } };
    }

    fn seek(&mut self, to: f64) {
        let _ = unsafe { self.engine.SetCurrentTime(to) };
        self.told = -1.;
    }

    fn sound(&mut self, volume: f32, muted: bool) {
        unsafe {
            let _ = self.engine.SetVolume(volume as f64);
            let _ = self.engine.SetMuted(muted);
        }
    }

    fn snap(&mut self) -> Option<Still> {
        let (w, h) = still_size(self.size);
        let (from, to) =
            (MFVideoNormalizedRect { left: 0., top: 0., right: 1., bottom: 1. }, RECT { left: 0, top: 0, right: w, bottom: h });
        let draw = |t: &_| unsafe { self.engine.TransferVideoFrame(t, Some(&from), &to, None) };
        let mut px = (self.size.0 > 0).then(|| self.gpu.drawn((w, h), draw).ok()).flatten()?;
        crate::render::full_range(&mut px);
        Some(Still { w, h, px })
    }

    fn heard(&mut self, (event, a, b): (u32, usize, u32)) {
        match MF_MEDIA_ENGINE_EVENT(event as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                if let Err(e) = self.metadata() {
                    self.fault(0, e.code().0 as u32);
                }
            }
            MF_MEDIA_ENGINE_EVENT_PLAYING => (self.tell)(News::Playing),
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY if unsafe { self.engine.IsPaused() }.as_bool() => (self.tell)(News::Paused),
            MF_MEDIA_ENGINE_EVENT_PAUSE => {
                self.time(true);
                (self.tell)(News::Paused);
            }
            MF_MEDIA_ENGINE_EVENT_WAITING => {
                self.follow(0., true);
                (self.tell)(News::Waiting)
            }
            MF_MEDIA_ENGINE_EVENT_ENDED => (self.tell)(News::Ended),
            MF_MEDIA_ENGINE_EVENT_SEEKED => self.time(true),
            MF_MEDIA_ENGINE_EVENT_TIMEUPDATE => self.time(false),
            MF_MEDIA_ENGINE_EVENT_ERROR => self.fault(a, b),
            _ => {}
        }
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = unsafe { self.engine.Shutdown() };
    }
}
