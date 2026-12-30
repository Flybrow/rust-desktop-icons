pub mod away;
pub mod border;
pub mod deck;
pub mod fit;
pub mod link;
mod list;
pub mod page;
#[cfg(test)]
mod props;
pub mod reel;
pub mod spots;
pub mod svg;

use super::{Config, Fence, Tab, compat, faces::carried, pins::key};
use border::Border;
pub use link::Link;
pub use list::{natural, order, step};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub const SOURCES: usize = 500;
pub const SPEEDS: [u32; 8] = [0, 5, 10, 30, 60, 300, 1800, 3600];
const FASTEST: u32 = 3;
const SLOWEST: u32 = 86_400;

pub const PICTURES: [&str; 18] =
    ["jpg", "jpeg", "jpe", "jfif", "png", "svg", "bmp", "dib", "gif", "tif", "tiff", "webp", "heic", "heif", "avif", "jxl", "jxr", "wdp"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Photo,
    Film,
    Camera,
    Page,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    File(PathBuf),
    Link(Link),
}

impl Source {
    pub fn name(&self) -> String {
        match self {
            Source::File(p) => p.to_string_lossy().into_owned(),
            Source::Link(l) => l.url.clone(),
        }
    }

    pub fn key(&self) -> String {
        match self {
            Source::File(p) => key(p),
            Source::Link(l) => l.url.clone(),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match self {
            Source::File(p) => Some(p),
            Source::Link(_) => None,
        }
    }

    pub fn shows(&self) -> Option<Shows> {
        match self {
            Source::File(p) => shown(p),
            Source::Link(l) => Some(l.shows()),
        }
    }
}

pub fn shown(p: &Path) -> Option<Shows> {
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    if PICTURES.contains(&ext.as_str()) {
        return Some(Shows::Photo);
    }
    super::Kind::Videos.has(&ext).then_some(Shows::Film)
}

pub fn patterns(films: bool) -> String {
    let all = PICTURES.iter().chain(super::Kind::Videos.exts().iter().filter(|_| films));
    all.map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Play {
    #[serde(deserialize_with = "compat::text")]
    pub at: String,
    pub pos: f64,
    pub paused: bool,
    pub volume: u8,
    pub muted: bool,
}

impl Default for Play {
    fn default() -> Self {
        Self { at: String::new(), pos: 0., paused: false, volume: 100, muted: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fill {
    #[default]
    Auto,
    Cover,
    Whole,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Media {
    #[serde(deserialize_with = "compat::known")]
    pub from: Vec<Source>,
    #[serde(deserialize_with = "compat::or_default")]
    pub border: Border,
    #[serde(deserialize_with = "compat::or_default")]
    pub fill: Fill,
    pub back: bool,
    pub secs: u32,
    pub shuffle: bool,
    pub once: bool,
    #[serde(deserialize_with = "compat::or_default")]
    pub play: Play,
}

impl Default for Media {
    fn default() -> Self {
        let (back, shuffle, once) = (false, false, false);
        Self { from: vec![], border: Border::None, fill: Fill::Auto, back, secs: 30, shuffle, once, play: Play::default() }
    }
}

impl Media {
    pub fn add(&mut self, more: impl IntoIterator<Item = Source>) -> bool {
        let before = self.from.len();
        let mut seen: HashSet<String> = self.from.iter().map(Source::key).collect();
        let fresh: Vec<Source> = more.into_iter().filter(|s| seen.insert(s.key())).collect();
        self.from.extend(fresh);
        self.from.truncate(SOURCES);
        self.from.len() > before
    }

    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.from.iter().filter_map(|s| if let Source::Link(l) = s { Some(l) } else { None })
    }

    pub fn paged(&self) -> bool {
        self.links().any(|l| l.page().is_some())
    }

    fn sanitized(mut self) -> Self {
        let from = std::mem::take(&mut self.from).into_iter().filter(|s| !s.name().trim().is_empty());
        self.add(from);
        self.secs = if self.secs == 0 { 0 } else { self.secs.clamp(FASTEST, SLOWEST) };
        self.play.volume = self.play.volume.min(100);
        self.play.pos = if self.play.pos.is_finite() { self.play.pos.max(0.) } else { 0. };
        self
    }
}

impl Tab {
    pub fn media(id: u64, title: &str, from: Vec<Source>) -> Tab {
        Tab { id, title: title.into(), media: Some(Media { from, ..Media::default() }), ..Tab::default() }
    }

    pub fn items(&self) -> bool {
        self.note.is_none() && self.media.is_none()
    }

    pub(super) fn emptied(&mut self) {
        (self.kinds, self.pins, self.system, self.expire) = (vec![], vec![], vec![], None);
    }
}

impl Fence {
    pub fn medias(&self) -> impl Iterator<Item = &Media> {
        self.tabs.iter().filter_map(|t| t.media.as_ref())
    }
}

impl Config {
    pub fn medias(&self) -> impl Iterator<Item = &Media> {
        self.fences.iter().flat_map(Fence::medias)
    }

    pub fn backs(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.look).chain(self.fences.iter().map(|f| &f.look)).filter_map(|l| l.picture.as_ref())
    }

    pub fn links(&mut self) -> impl Iterator<Item = &mut Link> {
        let shown = self.fences.iter_mut().flat_map(|f| &mut f.tabs).filter_map(|t| t.media.as_mut()).flat_map(|m| &mut m.from);
        shown.filter_map(|s| if let Source::Link(l) = s { Some(l) } else { None })
    }

    fn pictures(&mut self) -> impl Iterator<Item = &mut PathBuf> {
        let looks = std::iter::once(&mut self.look);
        let (tabs, own): (Vec<_>, Vec<_>) = self.fences.iter_mut().map(|f| (&mut f.tabs, &mut f.look)).unzip();
        let shown = tabs.into_iter().flatten().filter_map(|t| t.media.as_mut()).flat_map(|m| &mut m.from);
        let files = shown.filter_map(|s| if let Source::File(p) = s { Some(p) } else { None });
        looks.chain(own).filter_map(|l| l.picture.as_mut()).chain(files)
    }

    pub fn repictured(&mut self, from: &Path, to: &Path) -> bool {
        let carry = carried(from, to);
        let mut any = false;
        for p in self.pictures() {
            if let Some(new) = carry(p) {
                (*p, any) = (new, true);
            }
        }
        for m in self.fences.iter_mut().flat_map(|f| &mut f.tabs).filter_map(|t| t.media.as_mut()) {
            if let Some(new) = carry(Path::new(&m.play.at)) {
                m.play.at = new.to_string_lossy().into_owned();
            }
        }
        any
    }

    pub(super) fn sanitize_media(&mut self) {
        for t in self.fences.iter_mut().flat_map(|f| f.tabs.iter_mut()) {
            t.media = t.media.take().filter(|_| t.portal.is_none() && t.note.is_none()).map(Media::sanitized);
            if t.media.is_some() {
                t.emptied();
                (t.filter, t.order) = (String::new(), vec![]);
            }
        }
    }
}

#[cfg(test)]
mod tests;
