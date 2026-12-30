mod auth;
mod decode;
mod ear;
mod gpu;
mod head;
mod jpeg;
mod line;
mod link;
mod mill;
mod mixer;
mod mjpeg;
mod nal;
mod picture;
mod rtp;
mod rtsp;
mod run;
mod screen;
mod sdp;
mod show;
mod sound;
mod speaker;
mod sps;
#[cfg(test)]
mod tests;
mod url;
mod voice;
mod yuv;

use super::{
    engine::{Engine, Still, Tell},
    orders::{Login, News, Place, Size},
};
use run::Shared;
use sdp::Track;
use std::{sync::Arc, thread::Builder, time::Duration};
use url::Url;
use voice::Audio;
use windows::core::HRESULT;

const AGENT: &str = "player";
const FAREWELL: Duration = Duration::from_millis(300);

type Res<T> = Result<T, Stop>;

#[derive(Debug, PartialEq)]
enum Stop {
    Gone,
    Refused,
    Moved(String),
    Lost(String),
    Unsupported(String),
}

impl From<windows::core::Error> for Stop {
    fn from(e: windows::core::Error) -> Stop {
        Stop::Lost(e.message())
    }
}

impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Stop {
        Stop::Lost(e.raw_os_error().map_or_else(|| e.to_string(), |n| HRESULT::from_win32(n as u32).message()))
    }
}

trait Sink {
    fn start(&mut self, video: Option<&Track>) -> Res<()>;
    fn video(&mut self, unit: &[u8]) -> Res<bool>;
    fn jpeg(&mut self, bytes: Vec<u8>) -> Res<()>;
    fn voice(&mut self, audio: Audio);
    fn audio(&mut self, packet: &[u8]);
    fn idle(&mut self) -> Res<()>;
}

pub struct Camera(Option<Arc<Shared>>);

impl Camera {
    pub fn open(url: &str, login: Option<Login>, size: Size, tell: Tell) -> Camera {
        let Some(place) = Url::parse(url) else {
            let scheme = url.split_once("://").map(|(s, _)| s.trim()).filter(|s| Url::parse(&format!("{s}://a")).is_none());
            tell(News::Unsupported(scheme.unwrap_or("address").into()));
            return Camera(None);
        };
        let start = || {
            let shared = Arc::new(Shared::new(size, tell.clone())?);
            let own = shared.clone();
            Builder::new().name("camera".into()).spawn(move || own.run(&place, login))?;
            Ok(shared)
        };
        Camera(start().inspect_err(|e: &Stop| tell(News::Unreachable(format!("{e:?}")))).ok())
    }
}

impl Engine for Camera {
    fn place(&mut self, at: Place) {
        if let Some(s) = &self.0 {
            s.screen().fit(at.crop, at.size);
        }
    }

    fn play(&mut self, on: bool) {
        if let Some(s) = &self.0 {
            s.link.turn(on);
        }
    }

    fn sound(&mut self, volume: f32, muted: bool) {
        if let Some(s) = &self.0 {
            s.level.set(volume, muted);
        }
    }

    fn snap(&mut self) -> Option<Still> {
        self.0.as_ref()?.screen().snap()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        if let Some(s) = &self.0 {
            s.link.leave();
            s.left.wait(FAREWELL);
        }
    }
}
