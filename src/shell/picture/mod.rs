mod svg;

use crate::{
    render::upright::{self, upright},
    win::wide_path,
};
use std::path::Path;
use svg::Drawing;
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE},
        Graphics::Imaging::*,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, StructuredStorage::PROPVARIANT},
    },
    core::{GUID, Interface, PCWSTR, Result, w},
};

const LONGEST: i32 = 16_384;
const OPAQUE: [GUID; 2] = [GUID_ContainerFormatJpeg, GUID_ContainerFormatHeif];
const TURNED: [GUID; 4] = [GUID_ContainerFormatJpeg, GUID_ContainerFormatTiff, GUID_ContainerFormatWmp, GUID_ContainerFormatWebp];

pub(super) struct Open {
    pub wic: IWICImagingFactory,
    pub frame: IWICBitmapFrameDecode,
    pub size: (u32, u32),
    kind: GUID,
}

pub(super) fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

pub(super) fn open(p: &Path) -> Result<Open> {
    unsafe {
        let wic = factory()?;
        let file = wic.CreateDecoderFromFilename(PCWSTR(wide_path(p).as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let (frame, mut size) = (file.GetFrame(0)?, (0, 0));
        frame.GetSize(&mut size.0, &mut size.1)?;
        Ok(Open { wic, frame, size, kind: file.GetContainerFormat()? })
    }
}

pub(super) fn converted(wic: &IWICImagingFactory, from: &IWICBitmapSource, format: &GUID) -> Result<IWICBitmapSource> {
    unsafe {
        let out = wic.CreateFormatConverter()?;
        out.Initialize(from, format, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        out.cast()
    }
}

pub(super) fn scaled(
    wic: &IWICImagingFactory,
    from: &IWICBitmapSource,
    (w, h): (u32, u32),
    how: WICBitmapInterpolationMode,
) -> Result<IWICBitmapSource> {
    unsafe {
        let out = wic.CreateBitmapScaler()?;
        out.Initialize(from, w, h, how)?;
        out.cast()
    }
}

pub(super) fn pixels(from: &IWICBitmapSource, (x, y, w, h): (i32, i32, i32, i32)) -> Result<Vec<u32>> {
    let mut bytes = vec![0u8; w as usize * h as usize * 4];
    unsafe { from.CopyPixels(&WICRect { X: x, Y: y, Width: w, Height: h }, w as u32 * 4, &mut bytes)? };
    Ok(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect())
}

pub fn keep(px: &[u32], (w, h): (i32, i32), to: &Path) -> Option<()> {
    let part = to.with_extension("part");
    let save = || unsafe {
        let wic = factory()?;
        let bytes: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
        let from = wic.CreateBitmapFromMemory(w as u32, h as u32, &GUID_WICPixelFormat32bppBGR, w as u32 * 4, &bytes)?;
        let (file, encoder) = (wic.CreateStream()?, wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?);
        file.InitializeFromFilename(PCWSTR(wide_path(&part).as_ptr()), GENERIC_WRITE.0)?;
        encoder.Initialize(&file, WICBitmapEncoderNoCache)?;
        let (mut frame, mut how) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut how)?;
        let frame = frame.ok_or_else(windows::core::Error::empty)?;
        frame.Initialize(None)?;
        frame.WriteSource(&from, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    };
    std::fs::create_dir_all(to.parent()?).ok()?;
    save().ok()?;
    std::fs::rename(&part, to).ok()
}

fn turn(frame: &IWICBitmapFrameDecode) -> Result<u16> {
    let mut v = PROPVARIANT::default();
    unsafe { frame.GetMetadataQueryReader()?.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)? };
    u16::try_from(&v)
}

fn managed(wic: &IWICImagingFactory, frame: &IWICBitmapFrameDecode, from: &IWICBitmapSource) -> Result<IWICBitmapSource> {
    unsafe {
        let (mut own, mut n) = ([Some(wic.CreateColorContext()?)], 0);
        frame.GetColorContexts(&mut own, &mut n)?;
        let (own, screen) = (own[0].take().filter(|_| n > 0).ok_or_else(windows::core::Error::empty)?, wic.CreateColorContext()?);
        screen.InitializeFromExifColorSpace(1)?;
        let out = wic.CreateColorTransformer()?;
        out.Initialize(from, &own, &screen, &GUID_WICPixelFormat32bppBGRA)?;
        out.cast()
    }
}

pub struct Bitmap {
    wic: IWICImagingFactory,
    frame: IWICBitmapFrameDecode,
    raw: (i32, i32),
    turn: u16,
    soft: bool,
}

impl Bitmap {
    fn open(p: &Path) -> Result<Self> {
        let Open { wic, frame, size: (w, h), kind } = open(p)?;
        let turn = if TURNED.contains(&kind) { turn(&frame).unwrap_or(1) } else { 1 };
        Ok(Self { wic, frame, raw: (w.max(1) as i32, h.max(1) as i32), turn, soft: !OPAQUE.contains(&kind) })
    }

    fn draw(&self, crop: [f32; 4], size: (i32, i32)) -> Result<Vec<u32>> {
        let (dw, dh) = upright::before(self.turn, size);
        let [l, t, r, b] = upright::crop(self.turn, crop);
        let whole = |d: i32, seen: f32| ((d as f32 / seen.max(0.001)).round() as i32).clamp(d, LONGEST.max(d));
        let at = |w: i32, d: i32, edge: f32| ((w as f32 * edge).round() as i32).clamp(0, w - d);
        let (w, h) = (whole(dw, r - l), whole(dh, b - t));
        let (full, fine) = ((w as u32, h as u32), WICBitmapInterpolationModeHighQualityCubic);
        let source: IWICBitmapSource = self.frame.cast()?;
        let out = if self.soft {
            scaled(&self.wic, &converted(&self.wic, &source, &GUID_WICPixelFormat32bppPBGRA)?, full, fine)?
        } else {
            let small = scaled(&self.wic, &source, full, fine)?;
            managed(&self.wic, &self.frame, &small).or_else(|_| converted(&self.wic, &small, &GUID_WICPixelFormat32bppPBGRA))?
        };
        Ok(upright(pixels(&out, (at(w, dw, l), at(h, dh, t), dw, dh))?, (dw, dh), self.turn))
    }
}

pub enum Picture {
    Bitmap(Bitmap),
    Drawing(Drawing),
}

impl Picture {
    pub fn open(p: &Path) -> Result<Self> {
        let svg = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        if svg { Drawing::open(p).map(Self::Drawing) } else { Bitmap::open(p).map(Self::Bitmap) }
    }

    pub fn size(&self) -> (i32, i32) {
        match self {
            Self::Bitmap(b) => upright::before(b.turn, b.raw),
            Self::Drawing(d) => d.size(),
        }
    }

    pub fn draw(&self, crop: [f32; 4], (w, h): (i32, i32)) -> Result<Vec<u32>> {
        let size = (w.clamp(1, LONGEST), h.clamp(1, LONGEST));
        match self {
            Self::Bitmap(b) => b.draw(crop, size),
            Self::Drawing(d) => d.draw(crop, size),
        }
    }
}
