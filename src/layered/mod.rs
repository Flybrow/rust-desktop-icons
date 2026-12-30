pub mod chrome;
mod dib;
pub mod glyph;
mod labels;
pub mod logo;
mod measure;
pub mod menu;
pub mod popup;
mod present;
mod skin;

use crate::{
    domain::part::Area,
    render::{Canvas, gray},
};
pub use dib::Dib;
pub use labels::Labels;
pub use measure::{ascent, extents, has_glyphs, line_width, measure};
pub use skin::{FADE_MS, Skin};
use windows::Win32::{Foundation::*, Graphics::Gdi::*};

pub const WHITE: u32 = 0xFF_FFFF;
pub const ACCENT: u32 = 0xD4_7800;

pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub canvas: Dib,
    pub mask: Dib,
    pub rtl: bool,
    only: Area,
    dc: HDC,
    old: HGDIOBJ,
}

impl Frame {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        let (canvas, mask) = (Dib::new(w, h)?, Dib::new(w, h)?);
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let old = SelectObject(dc, mask.bmp.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(WHITE));
            Some(Self { w, h, canvas, mask, rtl: false, only: (0, 0, w, h), dc, old })
        }
    }

    pub fn bare(w: i32, h: i32) -> Option<Self> {
        let mut f = Self::new(w, h)?;
        f.compact();
        Some(f)
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    pub fn text(&self, font: HFONT, text: &str, mut r: RECT, flags: DRAW_TEXT_FORMAT) {
        let mut t: Vec<u16> = text.encode_utf16().collect();
        self.text_w(font, &mut t, &mut r, flags);
    }

    pub fn text_w(&self, font: HFONT, text: &mut [u16], r: &mut RECT, flags: DRAW_TEXT_FORMAT) {
        let rtl = self.rtl && crate::domain::bidi::mixed(text);
        self.draw(font, text, r, if rtl { flags | DT_RTLREADING } else { flags });
    }

    pub fn draw(&self, font: HFONT, text: &mut [u16], r: &mut RECT, flags: DRAW_TEXT_FORMAT) {
        if text.is_empty() {
            return;
        }
        unsafe {
            SelectObject(self.dc, font.into());
            DrawTextW(self.dc, text, r, flags | DT_NOPREFIX);
        }
    }

    pub fn clip(&self, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
        unsafe { IntersectClipRect(self.dc, x0, y0, x1, y1) };
    }

    pub fn unclip(&self) {
        unsafe { SelectClipRgn(self.dc, None) };
    }

    pub fn target(&self, dib: &Dib) {
        unsafe { SelectObject(self.dc, dib.bmp.into()) };
    }

    pub fn flush(&mut self) {
        self.flush_rows((0, self.h));
    }

    pub fn flush_rows(&mut self, rows: (i32, i32)) {
        self.sync();
        gray(self.mask.rows(self.w, rows));
    }

    pub fn dim(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), k: u32) {
        let (w, h) = (self.w, self.h);
        let px = self.mask.px();
        let (x0, x1) = (x0.clamp(0, w), x1.clamp(0, w));
        for y in y0.max(0)..y1.min(h) {
            for p in &mut px[(y * w + x0) as usize..(y * w + x1.max(x0)) as usize] {
                *p = (*p & 0xFF) * k / 255;
            }
        }
    }

    pub fn sync(&self) {
        let _ = unsafe { GdiFlush() };
    }

    pub fn export_bitmap(&mut self) -> Option<HBITMAP> {
        let mut out = std::mem::ManuallyDrop::new(Dib::new(self.w, self.h)?);
        out.px().copy_from_slice(self.canvas.px());
        Some(out.bmp)
    }

    pub fn compact(&mut self) {
        unsafe { SelectObject(self.dc, self.canvas.bmp.into()) };
        if let Some(m) = (self.mask.px().len() > 1).then(|| Dib::new(1, 1)).flatten() {
            self.mask = m;
        }
    }

    pub fn clear_mask(&mut self) {
        self.mask.px().fill(0);
    }

    pub fn canvas(&mut self) -> Canvas<'_> {
        Canvas::new(self.canvas.px(), (self.w, self.h), self.only)
    }

    pub fn again(&mut self, area: Area) {
        self.only = area;
        self.unclip();
        self.canvas().wipe();
    }

    pub fn redrawn(&mut self) -> Area {
        std::mem::replace(&mut self.only, (0, 0, self.w, self.h))
    }

    #[cfg(debug_assertions)]
    pub fn dump(&mut self, name: &str) {
        if let Some(p) = std::env::var_os("RDI_DUMP") {
            let head = [self.w.to_le_bytes(), self.h.to_le_bytes()].concat();
            let body = self.canvas.px().iter().flat_map(|v| v.to_le_bytes()).collect();
            let _ = std::fs::write(std::path::PathBuf::from(p).join(format!("{name}.bin")), [head, body].concat());
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn frame_with_text() -> Frame {
        let mut f = Frame::new(120, 60).unwrap();
        f.canvas().px.fill(0xFF_20_30_40);
        let font = HFONT(unsafe { GetStockObject(DEFAULT_GUI_FONT) }.0);
        f.text(font, "Rapport annuel", RECT { left: 4, top: 10, right: 116, bottom: 50 }, DT_CENTER | DT_WORDBREAK);
        f.flush();
        f
    }

    #[test]
    fn empty_or_negative_sizes_make_no_bitmap() {
        assert!(Dib::new(0, 10).is_none() && Dib::new(10, -4).is_none() && Frame::new(-1, -1).is_none());
        assert_eq!(Dib::new(3, 2).map(|mut d| d.px().len()), Some(6));
    }

    #[test]
    fn an_arabic_sentence_reads_from_the_right_down_to_its_final_dot() {
        let font = crate::app::res_font("Segoe UI", 20, 400, 0);
        let text_drawn = |text: &str, rtl: bool, flags: DRAW_TEXT_FORMAT| {
            let mut f = Frame::new(300, 40).unwrap();
            f.rtl = rtl;
            f.text(font, text, RECT { left: 4, top: 4, right: 296, bottom: 36 }, DT_LEFT | DT_SINGLELINE | flags);
            f.flush();
            f.mask.px().to_vec()
        };
        let drawn = |rtl: bool, flags: DRAW_TEXT_FORMAT| text_drawn("\u{645}\u{631}\u{62d}\u{628}\u{627} RDI.", rtl, flags);
        for name in ["01 intro.mp4", ".gitignore", "C++", "*.pdf", "New folder (2)"] {
            assert!(text_drawn(name, true, DT_LEFT) == text_drawn(name, false, DT_LEFT), "{name} is not written from the right");
        }
        assert_eq!(drawn(true, DT_LEFT), drawn(false, DT_RTLREADING));
        assert_ne!(drawn(true, DT_LEFT), drawn(false, DT_LEFT), "the dot and the Latin word were on the wrong side");
        let _ = unsafe { DeleteObject(font.into()) };
    }

    #[test]
    fn dimming_an_inverted_or_outside_rect_is_harmless() {
        let mut f = frame_with_text();
        let before = f.mask.px().to_vec();
        f.dim((80, 0, 20, 60), 100);
        f.dim((-50, -10, -5, 70), 100);
        f.dim((130, 0, 200, 60), 100);
        assert_eq!(f.mask.px().to_vec(), before);
        f.dim((0, 0, 120, 60), 0);
        assert!(f.mask.px().iter().all(|p| *p == 0));
    }
}
