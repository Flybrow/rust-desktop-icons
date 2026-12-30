use super::mill::Size;
use windows::{
    Win32::{
        Graphics::Imaging::*,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::Result,
};

const LARGEST: usize = 8 << 20;

#[derive(Default)]
pub struct Cutter {
    buf: Vec<u8>,
    from: usize,
    start: Option<usize>,
    at: usize,
    coded: bool,
}

impl Cutter {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.drain(..self.from);
        (self.at, self.start) = (self.at - self.from, self.start.map(|s| s - self.from));
        self.from = 0;
        if self.buf.len() + bytes.len() > LARGEST {
            *self = Cutter::default();
        }
        self.buf.extend_from_slice(bytes);
    }

    pub fn next(&mut self) -> Option<&[u8]> {
        if self.start.is_none() {
            let from = (self.from..self.buf.len()).find(|i| self.buf[*i..].starts_with(&[0xff, 0xd8, 0xff]));
            self.start = from;
            self.from = from.unwrap_or(self.from.max(self.buf.len().saturating_sub(2)));
            self.at = self.from + 2;
        }
        let end = self.end(self.start?)?;
        let start = self.start.take()?;
        (self.from, self.coded) = (end, false);
        Some(&self.buf[start..end])
    }

    fn end(&mut self, start: usize) -> Option<usize> {
        let b = &self.buf;
        loop {
            if self.coded || b.get(self.at).is_some_and(|c| *c != 0xff) {
                let mark = |i: &usize| b[*i] == 0xff && !matches!(b[*i + 1], 0 | 0xff | 0xd0..=0xd7);
                let last = b.len() - 1;
                self.at = (self.at..last).find(mark).unwrap_or(last.max(self.at));
            }
            match (b.get(self.at + 1)?, b.get(self.at + 2..self.at + 4)) {
                (0xd9, _) => return Some(self.at + 2),
                (0xd8, _) if self.at > start => return Some(self.at),
                (0xff, _) => self.at += 1,
                (0 | 1 | 0xd0..=0xd8, _) => self.at += 2,
                (kind, Some(n)) => (self.coded, self.at) = (*kind == 0xda, self.at + 2 + u16::from_be_bytes([n[0], n[1]]) as usize),
                (_, None) => return None,
            }
        }
    }
}

pub fn size(b: &[u8]) -> Option<Size> {
    let mut at = 2;
    loop {
        let [0xff, kind, hi, lo, _, h1, h0, w1, w0, ..] = *b.get(at..)? else { return None };
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
            let (w, h) = (i32::from(u16::from_be_bytes([w1, w0])), i32::from(u16::from_be_bytes([h1, h0])));
            return (w > 0 && h > 0).then_some((w, h));
        }
        at += if kind == 0xff { 1 } else { 2 + u16::from_be_bytes([hi, lo]) as usize };
    }
}

pub fn pixels(bytes: &[u8], own: Size, [l, t, r, b]: [f32; 4], size: Size) -> Result<Vec<u32>> {
    let whole = |a: f32, b: f32, n: i32| ((n as f32 / (b - a).clamp(0.001, 1.)).round() as i32).clamp(n, 65_535);
    let (w, h) = (whole(l, r, size.0), whole(t, b, size.1));
    let from = |a: f32, whole: i32, n: i32| ((a.clamp(0., 1.) * whole as f32).round() as i32).min(whole - n);
    let part = WICRect { X: from(l, w, size.0), Y: from(t, h, size.1), Width: size.0, Height: size.1 };
    let mut px = vec![0u32; size.0 as usize * size.1 as usize];
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = wic.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let frame = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let scaler = wic.CreateBitmapScaler()?;
        let mode = if w * 2 < own.0 { WICBitmapInterpolationModeFant } else { WICBitmapInterpolationModeLinear };
        scaler.Initialize(&frame, w as u32, h as u32, mode)?;
        let c = wic.CreateFormatConverter()?;
        c.Initialize(&scaler, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let out = std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4);
        c.CopyPixels(&part, size.0 as u32 * 4, out)?;
    }
    Ok(px)
}

#[cfg(test)]
#[path = "jpeg_tests.rs"]
mod tests;
