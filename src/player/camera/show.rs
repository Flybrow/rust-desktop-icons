use super::{
    News, Res, Sink, Stop,
    decode::{Codec, Decoder},
    gpu::Gpu,
    jpeg,
    picture::{Format, Picture},
    run::Shared,
    sdp::Track,
    sound::Sound,
    sps,
    voice::Audio,
};
use std::{
    mem::replace,
    sync::Arc,
    thread::{Builder, JoinHandle},
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

const PATIENCE: u32 = 300;
const FAULT: u32 = 60;
const SMALL: u32 = 960 * 544;

pub struct Com(bool);

impl Com {
    pub fn new() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

struct Tools {
    decoder: Option<Decoder>,
    gpu: Arc<Gpu>,
}

pub struct Show<'a> {
    cam: &'a Shared,
    codec: Option<Codec>,
    light: bool,
    making: Option<JoinHandle<Res<Tools>>>,
    tools: Option<Tools>,
    fresh: Option<(Picture, Format)>,
    sound: Option<Sound>,
    dry: u32,
    pub playing: bool,
}

impl Tools {
    fn new(codec: Option<Codec>, light: bool) -> Res<Tools> {
        let gpu = Gpu::shared(light)?;
        let decoder = codec.map(|c| Decoder::new(c, &gpu, light)).transpose()?;
        Ok(Tools { decoder, gpu })
    }
}

impl<'a> Show<'a> {
    pub fn new(cam: &'a Shared) -> Show<'a> {
        Show { cam, codec: None, light: true, making: None, tools: None, fresh: None, sound: None, dry: 0, playing: false }
    }

    fn tools(&mut self) -> Res<&mut Tools> {
        if let Some(t) = self.tools.take() {
            return Ok(self.tools.insert(t));
        }
        let made = self.making.take().and_then(|m| m.join().ok()).unwrap_or_else(|| Tools::new(self.codec, self.light))?;
        let handle = self.cam.screen().open(&made.gpu)?;
        if let Some(h) = handle {
            self.cam.tell(News::Surface(h));
        }
        Ok(self.tools.insert(made))
    }
}

fn small(codec: Codec, set: &[u8]) -> bool {
    sps::size(codec, set).is_some_and(|(w, h)| w.saturating_mul(h) <= SMALL)
}

impl Sink for Show<'_> {
    fn start(&mut self, video: Option<&Track>) -> Res<()> {
        if self.making.is_none() && self.tools.is_none() {
            let light = video.is_none_or(|t| t.codec == Codec::H264 && t.sets.iter().any(|s| small(t.codec, s)));
            let codec = video.map(|t| t.codec);
            (self.codec, self.light) = (codec, light);
            let make = move || {
                let _com = Com::new();
                Tools::new(codec, light)
            };
            self.making = Builder::new().spawn(make).ok();
        }
        Ok(())
    }

    fn video(&mut self, unit: &[u8]) -> Res<bool> {
        let (Some(codec), light) = (self.codec, self.light) else { return Ok(false) };
        let t = self.tools()?;
        let mut d = match t.decoder.take() {
            Some(d) => d,
            None => Decoder::new(codec, &t.gpu, light)?,
        };
        let fed = d.feed(unit);
        let (format, good) = (d.format, fed.is_ok());
        if good {
            t.decoder = Some(d);
        }
        let why = match fed {
            Ok(Some(p)) => {
                (self.fresh, self.dry) = (Some((p, format)), 0);
                return Ok(true);
            }
            Ok(None) => String::new(),
            Err(e) => e.message(),
        };
        self.dry += if good { 1 } else { FAULT };
        match self.dry {
            0..PATIENCE => Ok(good),
            _ if self.playing => Err(Stop::Lost(why)),
            _ => Err(Stop::Unsupported(codec.name().into())),
        }
    }

    fn jpeg(&mut self, bytes: Vec<u8>) -> Res<()> {
        if let Some(size) = jpeg::size(&bytes) {
            self.fresh = Some((Picture::Jpeg(bytes), Format::plain(size)));
        }
        self.tools().map(|_| ())
    }

    fn voice(&mut self, audio: Audio) {
        self.sound = Some(Sound::new(audio, self.cam.level.clone()));
    }

    fn audio(&mut self, packet: &[u8]) {
        if let Some(s) = &mut self.sound {
            s.hear(packet);
        }
    }

    fn idle(&mut self) -> Res<()> {
        let Some((picture, format)) = self.fresh.take() else { return Ok(()) };
        let (old, (w, h)) = (self.cam.screen().shown(), format.shown);
        if old != Some((w, h)) {
            self.cam.tell(News::Size(w, h));
        }
        self.cam.screen().show(picture, format)?;
        if !replace(&mut self.playing, true) {
            self.cam.tell(News::Playing);
        }
        Ok(())
    }
}
