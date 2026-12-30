use super::Frame;
use crate::domain::part::{Area, overlap};
use std::ptr::null;
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type Pair = (i32, i32);

impl Frame {
    pub fn present(&self, h: HWND, pos: Pair, alpha: u8) {
        self.present_part(h, pos, (0, 0), (self.w, self.h), alpha);
    }

    pub fn present_part(&self, h: HWND, pos: Pair, src: Pair, size: Pair, alpha: u8) {
        self.send(h, (Some(pos), None), (src, size), alpha);
    }

    pub fn present_in(&self, h: HWND, pos: Option<Pair>, only: Option<Area>, alpha: u8) {
        if pos.is_some() || only.is_none_or(|a| overlap(a, a).is_some()) {
            self.send(h, (pos, only), ((0, 0), (self.w, self.h)), alpha);
        }
    }

    fn send(&self, h: HWND, (pos, only): (Option<Pair>, Option<Area>), ((sx, sy), (w, ht)): (Pair, Pair), alpha: u8) {
        let blend =
            BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
        let size = SIZE { cx: w.clamp(1, self.w), cy: ht.clamp(1, self.h) };
        let src = POINT { x: sx.clamp(0, self.w - size.cx), y: sy.clamp(0, self.h - size.cy) };
        let pos = pos.map(|(x, y)| POINT { x, y });
        let only = only.map(|(left, top, right, bottom)| RECT { left, top, right, bottom });
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            pptDst: pos.as_ref().map_or(null(), |p| p),
            psize: &size,
            hdcSrc: self.dc,
            pptSrc: &src,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: only.as_ref().map_or(null(), |r| r),
            ..Default::default()
        };
        unsafe {
            SelectObject(self.dc, self.canvas.bmp.into());
            let _ = UpdateLayeredWindowIndirect(h, &info);
        }
        #[cfg(debug_assertions)]
        self.mark_drawn(h, src, size, alpha);
    }

    #[cfg(debug_assertions)]
    fn mark_drawn(&self, h: HWND, src: POINT, size: SIZE, alpha: u8) {
        let px = self.canvas.pixels();
        let rows = (src.y..src.y + size.cy).map(|y| (y * self.w + src.x) as usize);
        let visible =
            alpha > 0 && rows.into_iter().any(|r| px.get(r..r + size.cx as usize).is_some_and(|row| row.iter().any(|p| p >> 24 != 0)));
        let _ = unsafe { SetPropW(h, windows::core::w!("RDI_DRAWN"), Some(HANDLE(visible as usize as _))) };
    }
}
