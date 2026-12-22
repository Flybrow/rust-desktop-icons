use std::ffi::c_void;
use windows::Win32::{
    Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW,
        HBITMAP, ReleaseDC,
    },
    UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

fn header(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn real(b: HBITMAP) -> bool {
    !(-1..=11).contains(&(b.0 as isize))
}

fn clear(px: &[u32]) -> bool {
    px.iter().all(|p| p >> 24 == 0)
}

fn sound(p: u32) -> u32 {
    let a = p >> 24;
    (0..3).fold(a << 24, |out, c| out | (p >> (8 * c) & 0xFF).min(a) << (8 * c))
}

pub fn read(b: HBITMAP) -> Option<Pixels> {
    let mut out = raw(b)?;
    if clear(&out.px) {
        out.px.iter_mut().for_each(|p| *p |= 0xFF00_0000);
    }
    out.px.iter_mut().for_each(|p| *p = sound(*p));
    Some(out)
}

fn raw(b: HBITMAP) -> Option<Pixels> {
    if !real(b) {
        return None;
    }
    let mut info = BITMAP::default();
    let got = unsafe { GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as _)) };
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    if got <= 0 || w <= 0 || h <= 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut px = vec![0u32; (w * h) as usize];
    let mut bi = header(w, h);
    let dc = unsafe { GetDC(None) };
    let lines = unsafe { GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS) };
    unsafe { ReleaseDC(None, dc) };
    (lines == h).then_some(Pixels { w, h, px })
}

pub fn take(b: HBITMAP) -> Option<Pixels> {
    let out = read(b);
    let _ = unsafe { DeleteObject(b.into()) };
    out
}

pub fn make(p: &Pixels) -> Option<HBITMAP> {
    if p.w <= 0 || p.h <= 0 || p.px.len() != (p.w * p.h) as usize {
        return None;
    }
    let mut bits: *mut c_void = std::ptr::null_mut();
    let b = unsafe { CreateDIBSection(None, &header(p.w, p.h), DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() {
        let _ = unsafe { DeleteObject(b.into()) };
        return None;
    }
    unsafe { std::ptr::copy_nonoverlapping(p.px.as_ptr(), bits.cast(), p.px.len()) };
    Some(b)
}

pub fn icon(i: HICON) -> Option<Pixels> {
    let mut info = ICONINFO::default();
    let ok = unsafe { GetIconInfo(i, &mut info) }.is_ok();
    let out = ok.then(|| Some((raw(info.hbmColor)?, raw(info.hbmMask)))).flatten();
    unsafe {
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DestroyIcon(i);
    }
    let (mut out, mask) = out?;
    if let Some(m) = mask.filter(|m| clear(&out.px) && (m.w, m.h) == (out.w, out.h)) {
        out.px.iter_mut().zip(&m.px).for_each(|(p, m)| *p = if m & 0xFF_FFFF == 0 { *p | 0xFF00_0000 } else { 0 });
    }
    crate::render::premultiplied(&mut out.px);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{Graphics::Gdi::CreateBitmap, UI::WindowsAndMessaging::CreateIconIndirect};

    fn old_icon(px: Vec<u32>) -> HICON {
        let color = make(&Pixels { w: 2, h: 2, px }).unwrap();
        let mask = unsafe { CreateBitmap(2, 2, 1, 1, Some([0x40u8, 0, 0x80, 0].as_ptr().cast())) };
        let info = ICONINFO { fIcon: true.into(), hbmColor: color, hbmMask: mask, ..Default::default() };
        let out = unsafe { CreateIconIndirect(&info) }.unwrap();
        [color, mask].iter().for_each(|b| _ = unsafe { DeleteObject((*b).into()) });
        out
    }

    #[test]
    fn a_menu_picture_with_colors_brighter_than_its_alpha_never_overflows() {
        let b = make(&Pixels { w: 2, h: 1, px: vec![0x40FF_8020, 0xFF11_2233] }).unwrap();
        assert_eq!(take(b).unwrap().px, vec![0x4040_4020, 0xFF11_2233]);
        assert_eq!(sound(0x00FF_FFFF), 0, "a see-through pixel adds nothing");
        assert!(std::panic::catch_unwind(|| crate::render::over(0xFFFF_FFFF, sound(0x40FF_FFFF))).is_ok());
    }

    #[test]
    fn an_old_icon_without_alpha_is_cut_by_its_mask() {
        let p = icon(old_icon(vec![0x11_2233, 0, 0, 0x44_5566])).unwrap();
        assert_eq!((p.w, p.h, p.px), (2, 2, vec![0xFF11_2233, 0, 0, 0xFF44_5566]));
        let p = icon(old_icon(vec![0xFF11_2233, 0x8000_0000, 0, 0xFF44_5566])).unwrap();
        assert_eq!(p.px, vec![0xFF11_2233, 0x8000_0000, 0, 0xFF44_5566], "an icon with alpha keeps it");
    }
}
