use super::{
    engine::{Engine, Tell},
    orders::{News, Place},
    pane::Pane,
};
use live::Live;
use serde_json::{Value, json};
use std::{path::Path, rc::Rc};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::*;

mod grow;
mod guard;
mod live;
#[cfg(test)]
mod tests;

use crate::domain::media::page::{Page, page};
pub use grow::Growing;

const PAGE: &str = include_str!("page.html");
const MISSING: &str = "missing";
pub const FOLDER: &str = "web";

struct Web(Rc<Live>);

fn runtime() -> Option<String> {
    guard::text(|v| unsafe { GetAvailableCoreWebView2BrowserVersionString(None, v) }).ok().filter(|v| !v.is_empty())
}

fn code(e: &Error) -> String {
    format!("start {:#010x}", e.code().0)
}

fn job(page: &Page) -> Value {
    match page {
        Page::Video { id, at, .. } => json!({ "kind": "youtube", "id": id, "vars": { "start": at } }),
        Page::List { id, first, at } => {
            json!({ "kind": "youtube", "id": first.as_deref().unwrap_or("videoseries"), "vars": { "listType": "playlist", "list": id, "start": at } })
        }
        Page::Twitch(name) => json!({ "kind": "twitch", "vars": { "channel": name } }),
        Page::Recording { id, at } => {
            json!({ "kind": "twitch", "vars": { "video": id, "time": format!("{}h{}m{}s", at / 3600, at / 60 % 60, at % 60) } })
        }
        Page::Clip(slug) => json!({ "kind": "clip", "id": slug }),
    }
}

impl Web {
    fn open(page: &Page, folder: &Path, soft: bool, pane: Pane, tell: Tell) -> std::result::Result<Self, String> {
        runtime().ok_or(MISSING)?;
        let html = PAGE.replacen("const job = {}", &format!("const job = {}", job(page)), 1);
        let live = Rc::new(Live::new(pane, tell, html));
        live.start(&folder.join(if soft { "soft" } else { "card" }), soft).map_err(|e| code(&e))?;
        let (w, h) = page.size();
        (live.tell)(News::Size(w, h));
        let web = Self(live);
        (web.0.tell)(News::Window(web.window()));
        Ok(web)
    }

    fn window(&self) -> isize {
        self.0.pane.hwnd().0 as isize
    }

    fn repeat(&mut self, on: bool) {
        self.0.again.set(on);
    }
}

fn news(s: &str) -> Option<News> {
    let (word, rest) = s.split_once(' ').unwrap_or((s, ""));
    let mut numbers = rest.split(' ').map(|n| n.parse().ok().filter(|n: &f64| n.is_finite() && *n >= 0.));
    Some(match (word, rest) {
        ("playing", _) => News::Playing,
        ("paused", _) => News::Paused,
        ("waiting", _) => News::Waiting,
        ("ended", _) => News::Ended,
        ("time", _) => News::Time(numbers.next()??, numbers.next().flatten().filter(|d| *d > 0.)),
        ("sound", _) => News::Sound((numbers.next()??.min(1.) * 100.).round() as u8, numbers.next().flatten() == Some(1.)),
        ("error", "refused" | "153" | "5") => News::Refused,
        ("error", "2" | "100") => News::Unreachable("gone".into()),
        ("error", why) => News::Unreachable(why.into()),
        _ => return None,
    })
}

impl Engine for Web {
    fn place(&mut self, at: Place) {
        self.0.pane.put(&at);
        self.0.fit();
    }

    fn play(&mut self, on: bool) {
        self.0.play.set(on);
        self.0.send_play();
    }

    fn seek(&mut self, to: f64) {
        self.0.seek(to);
    }

    fn sound(&mut self, volume: f32, muted: bool) {
        self.0.sound.set((if volume.is_finite() { volume.clamp(0., 1.) } else { 0. }, muted));
        self.0.send_sound();
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        if let Some((ctl, _)) = self.0.view.take() {
            let _ = unsafe { ctl.Close() };
        }
    }
}
