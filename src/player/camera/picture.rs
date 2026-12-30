use super::{gpu::Gpu, jpeg, mill::Size, yuv};
use windows::{
    Win32::{
        Foundation::{E_FAIL, RECT},
        Graphics::{Direct3D11::*, Dxgi::Common::*},
        Media::MediaFoundation::*,
    },
    core::{GUID, Result},
};

pub enum Picture {
    Card { tex: ID3D11Texture2D, slice: u32, _hold: Option<IMFSample> },
    Plain(IMFMediaBuffer),
    Jpeg(Vec<u8>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Format {
    pub wide: Size,
    pub stride: usize,
    pub deep: bool,
    pub area: RECT,
    pub shown: Size,
    pub colour: DXGI_COLOR_SPACE_TYPE,
}

impl Format {
    pub fn plain((w, h): Size) -> Format {
        Format {
            wide: (w, h),
            stride: w as usize,
            area: RECT { left: 0, top: 0, right: w, bottom: h },
            shown: (w, h),
            ..Default::default()
        }
    }

    pub fn of(t: &IMFMediaType) -> Format {
        let pair = |k: &GUID| unsafe { t.GetUINT64(k) }.map(|v| ((v >> 32) as i32, v as u32 as i32));
        let number = |k: &GUID| unsafe { t.GetUINT32(k) }.unwrap_or(0) as i32;
        let mut f = Format::plain(pair(&MF_MT_FRAME_SIZE).unwrap_or_default());
        f.stride = f.stride.max(number(&MF_MT_DEFAULT_STRIDE).max(0) as usize);
        f.deep = unsafe { t.GetGUID(&MF_MT_SUBTYPE) } == Ok(MFVideoFormat_P010);
        let mut a = MFVideoArea::default();
        let bytes = unsafe { std::slice::from_raw_parts_mut(&mut a as *mut _ as *mut u8, size_of::<MFVideoArea>()) };
        let given = unsafe { t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, bytes, None) }.is_ok();
        let (left, top) = (a.OffsetX.value as i32, a.OffsetY.value as i32);
        let (right, bottom) = (left + a.Area.cx, top + a.Area.cy);
        if given && left >= 0 && top >= 0 && right > left && bottom > top && right <= f.wide.0 && bottom <= f.wide.1 {
            f.area = RECT { left, top, right, bottom };
        }
        let (w, h) = (f.area.right - f.area.left, f.area.bottom - f.area.top);
        let (across, down) = pair(&MF_MT_PIXEL_ASPECT_RATIO).unwrap_or((1, 1));
        let wide = w as i64 * across.max(1) as i64 / down.max(1) as i64;
        f.shown = (wide.clamp(1, 65_535) as i32, h);
        let full = number(&MF_MT_VIDEO_NOMINAL_RANGE) == MFNominalRange_0_255.0;
        let old = match number(&MF_MT_YUV_MATRIX) {
            n if n == MFVideoTransferMatrix_BT601.0 => true,
            n if n == MFVideoTransferMatrix_BT709.0 => false,
            _ => h <= 576,
        };
        f.colour = match (old, full) {
            (true, false) => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601,
            (true, true) => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601,
            (false, false) => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
            (false, true) => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709,
        };
        f
    }

    pub fn part(&self, [l, t, r, b]: [f32; 4]) -> RECT {
        let along = |from: i32, to: i32, a: f32, b: f32| {
            let at = |v: f32| from + ((to - from) as f32 * v.clamp(0., 1.)).round() as i32;
            let a = at(a).min(to - 1);
            (a, at(b).max(a + 1))
        };
        let (left, right) = along(self.area.left, self.area.right, l, r);
        let (top, bottom) = along(self.area.top, self.area.bottom, t, b);
        RECT { left, top, right, bottom }
    }
}

impl Picture {
    pub fn keep(&mut self, gpu: &Gpu) -> Result<()> {
        let Picture::Card { tex, slice, _hold: Some(_) } = self else { return Ok(()) };
        unsafe {
            let (mut d, mut own) = (D3D11_TEXTURE2D_DESC::default(), None);
            tex.GetDesc(&mut d);
            (d.ArraySize, d.MiscFlags) = (1, 0);
            gpu.dev.CreateTexture2D(&d, None, Some(&mut own))?;
            let own = own.ok_or(E_FAIL)?;
            gpu.ctx.CopySubresourceRegion(&own, 0, 0, 0, 0, &*tex, *slice, None);
            *self = Picture::Card { tex: own, slice: 0, _hold: None };
        }
        Ok(())
    }

    pub fn pixels(&self, f: &Format, crop: [f32; 4], size: Size) -> Result<Vec<u32>> {
        match self {
            Picture::Card { .. } => Err(E_FAIL.into()),
            Picture::Jpeg(bytes) => jpeg::pixels(bytes, f.shown, crop, size),
            Picture::Plain(b) => unsafe {
                let (mut p, mut n) = (std::ptr::null_mut(), 0);
                b.Lock(&mut p, None, Some(&mut n))?;
                let (all, part) = (std::slice::from_raw_parts(p, n as usize), f.part(crop));
                let px = if f.deep {
                    let high: Vec<u8> = all.iter().skip(1).step_by(2).copied().collect();
                    yuv::paint(&high, &Format { stride: f.stride.max(2 * f.wide.0 as usize) / 2, ..*f }, &part, size)
                } else {
                    yuv::paint(all, f, &part, size)
                };
                b.Unlock()?;
                px.ok_or(E_FAIL.into())
            },
        }
    }
}
