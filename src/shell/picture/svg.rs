use super::{factory, pixels};
use crate::domain::media::svg::{Root, root};
use std::path::Path;
use windows::{
    Win32::{
        Graphics::{
            Direct2D::{Common::*, *},
            Imaging::*,
        },
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        UI::Shell::SHCreateMemStream,
    },
    core::*,
};

const BIGGEST: u64 = 32 << 20;

type Create =
    unsafe extern "system" fn(D2D1_FACTORY_TYPE, *const GUID, *const D2D1_FACTORY_OPTIONS, *mut *mut core::ffi::c_void) -> HRESULT;

fn drawer() -> Result<ID2D1Factory> {
    unsafe {
        let dll = LoadLibraryExW(w!("d2d1.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let made = GetProcAddress(dll, s!("D2D1CreateFactory")).ok_or_else(Error::from_thread)?;
        let (create, mut out) = (std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(made), std::ptr::null_mut());
        create(D2D1_FACTORY_TYPE_SINGLE_THREADED, &ID2D1Factory::IID, std::ptr::null(), &mut out).ok()?;
        Ok(ID2D1Factory::from_raw(out))
    }
}

pub struct Drawing {
    text: Vec<u8>,
    root: Root,
}

impl Drawing {
    pub(super) fn open(p: &Path) -> Result<Self> {
        if std::fs::metadata(p)?.len() > BIGGEST {
            return Err(Error::empty());
        }
        let text = std::fs::read(p)?;
        let root = root(&String::from_utf8_lossy(&text)).ok_or_else(Error::empty)?;
        Ok(Self { text, root })
    }

    pub(super) fn size(&self) -> (i32, i32) {
        let (w, h) = self.root.size;
        let k = 1024. / w.max(h);
        (((w * k).round() as i32).max(1), ((h * k).round() as i32).max(1))
    }

    pub(super) fn draw(&self, [l, t, r, b]: [f32; 4], (w, h): (i32, i32)) -> Result<Vec<u32>> {
        unsafe {
            let (wic, d2d) = (factory()?, drawer()?);
            let page = wic.CreateBitmap(w as u32, h as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let target = d2d.CreateWicBitmapRenderTarget(
                &page,
                &D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                    ..Default::default()
                },
            )?;
            let cx: ID2D1DeviceContext5 = target.cast()?;
            let stream = SHCreateMemStream(Some(&self.text)).ok_or_else(Error::empty)?;
            let (fw, fh) = (w as f32 / (r - l).max(0.001), h as f32 / (b - t).max(0.001));
            let doc = cx.CreateSvgDocument(&stream, D2D_SIZE_F { width: fw, height: fh })?;
            let top = doc.GetRoot()?;
            let set = |name: PCWSTR, value: &str| top.SetAttributeValue3(name, D2D1_SVG_ATTRIBUTE_STRING_TYPE_SVG, &HSTRING::from(value));
            if !self.root.boxed {
                set(w!("viewBox"), &format!("0 0 {} {}", self.root.size.0, self.root.size.1))?;
            }
            set(w!("width"), "100%")?;
            set(w!("height"), "100%")?;
            let moved = [1f32, 0., 0., 1., -l * fw, -t * fh];
            cx.BeginDraw();
            cx.SetTransform((&raw const moved).cast());
            cx.DrawSvgDocument(&doc);
            cx.EndDraw(None, None)?;
            pixels(&page.cast()?, (0, 0, w, h))
        }
    }
}
