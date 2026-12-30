use std::{ptr::null_mut, slice};
use windows::Win32::Graphics::Gdi::*;

pub struct Dib {
    pub bmp: HBITMAP,
    ptr: *mut u32,
    len: usize,
}

impl Dib {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bits = null_mut();
        let bmp = unsafe { CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
        if bits.is_null() {
            let _ = unsafe { DeleteObject(bmp.into()) };
            return None;
        }
        Some(Self { bmp, ptr: bits.cast(), len: w as usize * h as usize })
    }

    pub fn painted((w, h): (i32, i32), draw: impl FnOnce(HDC) -> bool) -> Option<Self> {
        let dib = Self::new(w, h)?;
        let drawn = unsafe {
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, dib.bmp.into());
            let drawn = draw(dc);
            let _ = GdiFlush();
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            drawn
        };
        drawn.then_some(dib)
    }

    pub fn px(&mut self) -> &mut [u32] {
        unsafe { slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    pub fn rows(&mut self, w: i32, (y0, y1): (i32, i32)) -> &mut [u32] {
        let at = |y: i32| ((y.max(0) * w) as usize).min(self.len);
        let (a, b) = (at(y0), at(y1));
        &mut self.px()[a..b.max(a)]
    }

    #[cfg(debug_assertions)]
    pub fn pixels(&self) -> &[u32] {
        unsafe { slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        let _ = unsafe { DeleteObject(self.bmp.into()) };
    }
}
