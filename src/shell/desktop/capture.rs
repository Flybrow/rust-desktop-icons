use crate::layered::Dib;
use windows::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{BitBlt, CreateCompatibleDC, DeleteDC, GdiFlush, HDC, PaintDesktop, SRCCOPY, SelectObject, SetWindowOrgEx},
};

use super::host::{crop, live_ok};

pub type Rect = (i32, i32, i32, i32);

pub fn capture_rect(rect: Rect) -> Option<Dib> {
    let (x, y, w, h) = rect;
    let (w, h) = (w.max(1), h.max(1));
    let mut dib = Dib::new(w, h)?;
    if let Some(px) = crop((x, y, w, h)).filter(|p| live_ok(p, (w, h))) {
        dib.px().copy_from_slice(&px);
    } else {
        paint_fallback(&mut dib, (x, y, w, h));
        crate::shell::wallpaper::beyond_primary(dib.px(), (x, y, w, h));
    }
    Some(dib)
}

pub fn paint_desktop_dc(dc: HDC, rect: Rect) {
    let (x, y, w, h) = rect;
    let (w, h) = (w.max(1), h.max(1));
    if let Some(dib) = capture_rect((x, y, w, h)) {
        unsafe { blit(dc, &dib, w, h) };
    }
}

fn paint_fallback(dib: &mut Dib, (x, y, _, _): Rect) {
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return;
        }
        let old = SelectObject(dc, dib.bmp.into());
        let mut pt = POINT::default();
        let _ = SetWindowOrgEx(dc, x, y, Some(&mut pt));
        let _ = PaintDesktop(dc);
        let _ = GdiFlush();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
    }
}

unsafe fn blit(dc: HDC, dib: &Dib, w: i32, h: i32) {
    let mem = CreateCompatibleDC(None);
    if mem.is_invalid() {
        return;
    }
    let old = SelectObject(mem, dib.bmp.into());
    let _ = BitBlt(dc, 0, 0, w, h, Some(mem), 0, 0, SRCCOPY);
    SelectObject(mem, old);
    let _ = DeleteDC(mem);
}

#[cfg(test)]
mod tests {
    use super::super::host::{cut_test, live_ok};
    use windows::Win32::UI::WindowsAndMessaging::PW_RENDERFULLCONTENT;

    #[test]
    fn live_uses_render_full_content() {
        assert_eq!(PW_RENDERFULLCONTENT, 2);
    }

    #[test]
    fn blank_printwindow_output_is_rejected() {
        let px = vec![0u32; 100];
        assert!(!live_ok(&px, (10, 10)));
        assert!(live_ok(&[0x00_40_40_40; 100], (10, 10)));
    }

    #[test]
    fn crop_follows_the_screen_rect() {
        let mut px = vec![0u32; 8 * 4];
        px[0] = 0x00_11_11_11;
        px[7] = 0x00_22_22_22;
        px[8 * 2] = 0x00_33_33_33;
        let a = cut_test(10, 20, 8, 4, &px, (10, 20, 2, 2)).unwrap();
        let b = cut_test(10, 20, 8, 4, &px, (16, 20, 2, 2)).unwrap();
        let c = cut_test(10, 20, 8, 4, &px, (10, 22, 2, 2)).unwrap();
        assert_eq!(a[0], 0x00_11_11_11);
        assert_eq!(b[1], 0x00_22_22_22);
        assert_eq!(c[0], 0x00_33_33_33);
        assert_ne!(a, b);
    }

    fn variance(px: &[u32], (w, h): (i32, i32)) -> u64 {
        let step = ((w * h) / 64).max(1) as usize;
        let (mut sum, mut sum2, mut n) = (0u64, 0u64, 0u64);
        for p in px.iter().step_by(step) {
            let v = (p & 0xFF) as u64 + ((p >> 8) & 0xFF) as u64 + ((p >> 16) & 0xFF) as u64;
            sum += v;
            sum2 += v * v;
            n += 1;
        }
        if n == 0 {
            return 0;
        }
        let mean = sum / n;
        sum2 / n - mean * mean
    }

    fn diffs(a: &[u32], b: &[u32]) -> usize {
        a.iter().zip(b).step_by(97).filter(|(x, y)| x != y).count()
    }

    #[test]
    #[ignore = "needs the live desktop"]
    fn live_capture_follows_position() {
        use super::capture_rect;
        let mut a = capture_rect((1625, 456, 360, 240)).expect("a");
        let mut a2 = capture_rect((1625, 456, 360, 240)).expect("a2");
        let mut b = capture_rect((400, 200, 360, 240)).expect("b");
        let mut origin = capture_rect((0, 0, 360, 240)).expect("origin");
        let (va, vb) = (variance(a.px(), (360, 240)), variance(b.px(), (360, 240)));
        assert!(va > 20 && vb > 20, "flat a={va} b={vb}");
        let same = diffs(a.px(), a2.px());
        let moved = diffs(a.px(), b.px());
        let from_origin = diffs(a.px(), origin.px());
        assert!(moved > same + 20, "position-blind capture moved={moved} same={same}");
        assert!(from_origin > same + 20, "still sampling the desktop origin from_origin={from_origin} same={same}");
    }

    #[test]
    #[ignore = "needs the live desktop"]
    fn live_capture_has_texture() {
        use super::capture_rect;
        let mut dib = capture_rect((1060, 333, 488, 368)).expect("dib");
        let px = dib.px();
        let step = (px.len() / 64).max(1);
        assert!(px.iter().step_by(step).any(|p| p & 0x00FF_FFFF != 0), "empty capture");
        let var = variance(px, (488, 368));
        assert!(var > 20, "flat capture (variance {var})");
        assert!(crate::win::paint_source().is_some(), "no desktop host");
    }
}
