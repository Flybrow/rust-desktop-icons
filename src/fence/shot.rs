use crate::{
    domain::media::{
        Fill,
        border::{Area, Border},
        fit::{Fit, fit, seen},
    },
    render::{resample, shrink},
    shell::{self, picture::Picture},
};
use std::{borrow::Cow, path::Path, sync::Mutex, time::UNIX_EPOCH};

const BLUR: i32 = 9;
const PAD: i32 = 8;
const DARK: u32 = 0xFF14_1416;

static TURN: Mutex<()> = Mutex::new(());

pub(super) type Stamp = (u64, u64);

#[derive(Clone, Copy, Debug, Default)]
pub struct How {
    pub fill: Fill,
    pub framed: bool,
}

pub struct Shot {
    pub key: String,
    pub stamp: Stamp,
    pub size: (i32, i32),
    pub fill: Fill,
    pub whole: bool,
    pub clear: bool,
    pad: bool,
    crop: [f32; 4],
    made: (i32, i32),
    px: Vec<u32>,
}

pub(super) fn stamp(p: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    let secs = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    Some((secs, m.len()))
}

fn inner((x0, y0, x1, y1): Area, pad: bool) -> Area {
    let m = if pad { (x1 - x0).min(y1 - y0) * PAD / 100 } else { 0 };
    (x0 + m, y0 + m, x1 - m, y1 - m)
}

fn extent(f: &Fit) -> (i32, i32) {
    (f.to.2 - f.to.0, f.to.3 - f.to.1)
}

impl Shot {
    pub(super) fn take(p: &Path, How { fill, framed }: How, (w, h): (i32, i32)) -> Option<Self> {
        let _turn = (!shell::remote(&p.to_string_lossy())).then(|| TURN.lock().unwrap_or_else(|e| e.into_inner()));
        let (stamp, pic) = (stamp(p)?, Picture::open(p).ok()?);
        let size = pic.size();
        let drawn = |whole: bool, pad: bool| {
            let f = fit(whole, size, inner((0, 0, w.max(1), h.max(1)), pad));
            let px = pic.draw(f.crop, extent(&f)).ok()?;
            let clear = px.iter().any(|p| p >> 24 != 0xFF);
            Some(Self { key: p.to_string_lossy().into_owned(), stamp, size, fill, whole, clear, pad, crop: f.crop, made: extent(&f), px })
        };
        let first = drawn(fill != Fill::Cover, false)?;
        match first.clear {
            true if framed => drawn(first.whole, true),
            false if fill == Fill::Auto => drawn(false, false),
            _ => Some(first),
        }
    }

    pub fn snug(&self, border: Border, hole: Area) -> Option<Area> {
        ((border.wooden() || border.paper()) && self.whole && !self.clear).then(|| self.place(hole).to)
    }

    pub(super) fn film(still: &Path, name: String, fill: Fill, room: (i32, i32)) -> Self {
        let whole = fill != Fill::Cover;
        let how = How { fill: if whole { Fill::Whole } else { Fill::Cover }, framed: false };
        let kept = Self::take(still, how, room).unwrap_or_else(|| Self {
            stamp: (0, 0),
            size: (16, 9),
            clear: false,
            pad: false,
            crop: [0., 0., 1., 1.],
            made: (1, 1),
            px: vec![DARK],
            key: String::new(),
            fill,
            whole,
        });
        Self { key: name, fill, whole, clear: false, ..kept }
    }

    pub(super) fn drawn(&self) -> bool {
        self.stamp != (0, 0)
    }

    pub(super) fn place(&self, hole: Area) -> Fit {
        fit(self.whole, self.size, inner(hole, self.pad))
    }

    pub(super) fn fits(&self, hole: Area) -> bool {
        let f = self.place(hole);
        extent(&f) == self.made && f.crop == self.crop
    }

    pub(super) fn px(&self, f: &Fit, blurred: bool) -> Cow<'_, [u32]> {
        let to = extent(f);
        if blurred {
            let k = |v: i32| (v * BLUR / self.made.0.max(self.made.1)).clamp(1, v.max(1));
            let small = (k(self.made.0), k(self.made.1));
            return resample(&shrink(&self.px, self.made, small), small, seen(self.crop, f.crop), to).into();
        }
        if to == self.made && f.crop == self.crop {
            return (&self.px).into();
        }
        resample(&self.px, self.made, seen(self.crop, f.crop), to).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bmp(name: &str, (w, h): (i32, i32), at: impl Fn(i32, i32) -> u32) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("rdi-shot-{}-{name}.bmp", std::process::id()));
        let mut out = b"BM".to_vec();
        [54 + w * h * 4, 0, 54, 40, w, -h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0].iter().for_each(|v| out.extend(v.to_le_bytes()));
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).for_each(|(x, y)| out.extend(at(x, y).to_le_bytes()));
        std::fs::write(&p, out).unwrap();
        p
    }

    fn how(fill: Fill, framed: bool) -> How {
        How { fill, framed }
    }

    fn com() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    }

    #[test]
    fn a_photo_is_cut_to_its_hole_and_a_drawing_is_shown_whole() {
        com();
        let p = bmp("half", (80, 40), |x, _| if x < 40 { 0xFF_0000 } else { 0x00_00FF });
        let shot = Shot::take(&p, how(Fill::Auto, false), (20, 20)).unwrap();
        assert_eq!((shot.size, shot.whole, shot.clear, shot.made), ((80, 40), false, false, (20, 20)));
        assert_eq!((shot.px[0], shot.px[19]), (0xFFFF_0000, 0xFF00_00FF));
        assert!(shot.fits((5, 5, 25, 25)) && !shot.fits((0, 0, 30, 20)));
        let whole = Shot::take(&p, how(Fill::Whole, false), (20, 20)).unwrap();
        assert_eq!((whole.made, whole.place((0, 0, 20, 20)).to), ((20, 10), (0, 5, 20, 15)));
        std::fs::remove_file(&p).unwrap();
        assert!(Shot::take(&p, how(Fill::Auto, false), (20, 20)).is_none());
        let svg = p.with_extension("svg");
        std::fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="20" height="20" fill="#ff0000"/></svg>"##,
        )
        .unwrap();
        let logo = Shot::take(&svg, how(Fill::Auto, false), (80, 80)).unwrap();
        let framed = Shot::take(&svg, how(Fill::Auto, true), (100, 100));
        std::fs::remove_file(&svg).unwrap();
        assert_eq!((logo.made, logo.whole, logo.clear), ((80, 40), true, true), "a logo is never cut");
        let at = |x: usize, y: usize| logo.px[y * 80 + x];
        assert_eq!((at(10, 20), at(70, 20), at(2, 2)), (0xFFFF_0000, 0, 0xFFFF_0000));
        let framed = framed.unwrap();
        assert_eq!((framed.made, framed.place((0, 0, 100, 100)).to), ((84, 42), (8, 29, 92, 71)), "a logo stays clear of its frame");
        assert!(framed.fits((10, 10, 110, 110)) && !framed.fits((0, 0, 80, 80)));
    }

    #[test]
    fn a_zone_being_resized_shows_what_it_has() {
        com();
        let p = bmp("grow", (40, 40), |x, y| if (x + y) % 2 == 0 { 0x40_4040 } else { 0x60_6060 });
        let shot = Shot::take(&p, how(Fill::Cover, false), (40, 40)).unwrap();
        std::fs::remove_file(&p).unwrap();
        let (f, big) = (shot.place((0, 0, 40, 40)), shot.place((0, 0, 60, 60)));
        assert!(matches!(shot.px(&f, false), Cow::Borrowed(_)));
        assert_eq!(shot.px(&big, false).len(), 3600);
        let soft = shot.px(&big, true);
        assert!(soft.iter().all(|p| (0x48..0x58).contains(&(p & 0xFF))), "nothing can be made out in privacy mode");
    }
}
