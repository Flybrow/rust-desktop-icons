use crate::{
    domain::wallpaper::{Fit, Rect, source, thumb},
    shell::{
        picture,
        reg::{reg_bytes, reg_dword},
        same_path,
    },
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::Imaging::{GUID_WICPixelFormat32bppBGR, WICBitmapInterpolationModeFant},
        System::{Com::*, Registry::RRF_RT_REG_BINARY},
        UI::Shell::*,
    },
    core::*,
};

const SMALL: u32 = 480;
pub const DESKTOP: &str = r"Control Panel\Desktop";

pub struct Picture {
    pub size: (i32, i32),
    pub small: (i32, i32),
    pub px: Vec<u32>,
}

pub struct Screen {
    pub rect: Rect,
    pub picture: Option<Arc<Picture>>,
}

pub struct Walls {
    pub screens: Vec<Screen>,
    pub fit: Fit,
    pub back: u32,
}

fn owned(p: PWSTR) -> Option<PathBuf> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    (!s.is_empty()).then(|| s.into())
}

fn read(p: &Path) -> Result<Picture> {
    let picture::Open { wic, frame, size, .. } = picture::open(p)?;
    let small = thumb(size, SMALL);
    let out = picture::scaled(&wic, &frame.cast()?, small, WICBitmapInterpolationModeFant)?;
    let (small, out) = ((small.0 as i32, small.1 as i32), picture::converted(&wic, &out, &GUID_WICPixelFormat32bppBGR)?);
    Ok(Picture { size: (size.0 as i32, size.1 as i32), small, px: picture::pixels(&out, (0, 0, small.0, small.1))? })
}

fn kept(p: &Path) -> Option<PathBuf> {
    let from = |value: &str| reg_bytes(DESKTOP, value, RRF_RT_REG_BINARY).and_then(|b| source(&b));
    let same = |suffix: &str| from(&format!("TranscodedImageCache{suffix}")).is_some_and(|s| same_path(Path::new(&s), p));
    let count = reg_dword(DESKTOP, "TranscodedImageCount").unwrap_or(0).min(16);
    let name = match same("") {
        true => "TranscodedWallpaper".to_string(),
        false => format!("Transcoded{}", (0..count).map(|i| format!("_{i:03}")).find(|n| same(n))?),
    };
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes").join(name))
}

fn picture(p: &Path) -> Option<Arc<Picture>> {
    read(p).ok().or_else(|| read(&kept(p)?).ok()).map(Arc::new)
}

fn walls() -> Result<Walls> {
    unsafe {
        let desk: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let COLORREF(c) = desk.GetBackgroundColor().unwrap_or_default();
        let fit = match desk.GetPosition()? {
            DWPOS_CENTER => Fit::Center,
            DWPOS_TILE => Fit::Tile,
            DWPOS_STRETCH => Fit::Stretch,
            DWPOS_FIT => Fit::Whole,
            DWPOS_SPAN => Fit::Span,
            _ => Fit::Fill,
        };
        let mut found: Vec<(PathBuf, Option<Arc<Picture>>)> = vec![];
        let mut screens = vec![];
        for i in 0..desk.GetMonitorDevicePathCount()? {
            let id = desk.GetMonitorDevicePathAt(i)?;
            let (rect, path) = (desk.GetMonitorRECT(PCWSTR(id.0)), desk.GetWallpaper(PCWSTR(id.0)).ok().and_then(owned));
            CoTaskMemFree(Some(id.0 as _));
            let Some(RECT { left, top, right, bottom }) = rect.ok().filter(|r| (r.left, r.top) != (0, 0)) else { continue };
            let picture = path.and_then(|p| match found.iter().find(|f| f.0 == p) {
                Some(f) => f.1.clone(),
                None => {
                    let new = picture(&p);
                    found.push((p, new.clone()));
                    new
                }
            });
            screens.push(Screen { rect: (left, top, right, bottom), picture });
        }
        Ok(Walls { screens, fit, back: c >> 16 & 0xFF | c & 0xFF00 | (c & 0xFF) << 16 })
    }
}

pub fn load() -> Option<Walls> {
    #[cfg(debug_assertions)]
    crate::perf::slow("RDI_SLOW_WALLS");
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let out = walls().inspect_err(|e| crate::report::log(&format!("wallpaper of the other screens: {e}"))).ok();
    if com {
        unsafe { CoUninitialize() };
    }
    out
}
