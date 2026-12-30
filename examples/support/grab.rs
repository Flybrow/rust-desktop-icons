use std::{fs, path::Path};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::core::BOOL;

const WHOLE: u32 = 2;

#[link(name = "user32")]
unsafe extern "system" {
    fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
}

pub fn capture(r: &RECT, path: &Path) {
    let (w, h, px) = grab(r);
    let size = 54 + px.len() as u32;
    let mut out = vec![];
    out.extend(b"BM");
    out.extend(size.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend((-h).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 24]);
    out.extend(px);
    let _ = fs::write(path, out);
}

pub fn grab(r: &RECT) -> (i32, i32, Vec<u8>) {
    let copy = |dc: HDC, screen: HDC, (w, h): (i32, i32)| unsafe { _ = BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY) };
    drawn((r.right - r.left, r.bottom - r.top), copy)
}

pub fn painted(h: HWND) -> (i32, i32, Vec<u8>) {
    let r = super::rect(h);
    drawn((r.right - r.left, r.bottom - r.top), |dc, _, _| unsafe { _ = PrintWindow(h, dc, WHOLE) })
}

fn drawn((w, h): (i32, i32), draw: impl FnOnce(HDC, HDC, (i32, i32))) -> (i32, i32, Vec<u8>) {
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp.into());
        draw(dc, screen, (w, h));
        let mut bi = BITMAPINFO {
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
        GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
    (w, h, px)
}

pub fn brightness(h: HWND) -> u32 {
    let (_, _, px) = grab(&super::rect(h));
    let n = (px.len() / 4).max(1) as u64;
    (px.chunks(4).map(|c| (c[0] as u64 + c[1] as u64 + c[2] as u64) / 3).sum::<u64>() / n) as u32
}
