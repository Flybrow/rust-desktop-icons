use super::Frame;
use crate::render::{blur, premul};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{DRAW_TEXT_FORMAT, HFONT},
};

pub struct Labels {
    pub key: u64,
    top: i32,
    mask: Vec<u8>,
    soft: Vec<u8>,
}

impl Frame {
    pub fn labels(&mut self, key: u64, r: i32) -> Labels {
        self.labels_in(key, r, (0, self.h))
    }

    pub fn labels_in(&mut self, key: u64, r: i32, rows: (i32, i32)) -> Labels {
        let w = self.w;
        let mask = self.mask.rows(w, rows);
        let soft = if mask.is_empty() { vec![] } else { blur(mask, w, mask.len() as i32 / w, r) };
        Labels { key, top: rows.0.max(0), soft, mask: mask.iter().map(|p| *p as u8).collect() }
    }

    pub fn layers_with(&mut self, l: &Labels, fg: u32, (shadow, strength): (u32, u8), rows: (i32, i32)) {
        let mut c = self.canvas();
        if strength > 0 {
            c.stain(&l.soft, (0, l.top + 1), premul(shadow, strength), rows);
        }
        c.stain(&l.mask, (0, l.top), premul(fg, 255), rows);
    }

    pub fn put(
        &mut self,
        (font, text): (HFONT, &str),
        (x0, y0, x1, y1): (i32, i32, i32, i32),
        flags: DRAW_TEXT_FORMAT,
        (fg, shade): (u32, (u32, u8)),
    ) {
        const SPREAD: i32 = 4;
        let near = (y0 - SPREAD, y1 + SPREAD);
        self.mask.rows(self.w, near).fill(0);
        self.text(font, text, RECT { left: x0, top: y0, right: x1, bottom: y1 }, flags);
        self.flush_rows(near);
        let l = self.labels_in(0, SPREAD / 2, near);
        self.layers_with(&l, fg, shade, (y0, y1));
    }

    pub fn text_layers(&mut self, fg: u32, shadow: u32, r: i32, rows: (i32, i32)) {
        self.text_layers_with(fg, (shadow, 190), r, rows);
    }

    pub fn text_layers_with(&mut self, fg: u32, shadow: (u32, u8), r: i32, rows: (i32, i32)) {
        let l = self.labels(0, r);
        self.layers_with(&l, fg, shadow, rows);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{WHITE, tests::frame_with_text};
    use super::*;

    #[test]
    fn cached_labels_paint_the_same_pixels() {
        let mut a = frame_with_text();
        a.text_layers(WHITE, 0, 2, (0, 60));
        let mut b = frame_with_text();
        let labels = b.labels(7, 2);
        let mut c = Frame::new(120, 60).unwrap();
        c.canvas().px.fill(0xFF_20_30_40);
        c.layers_with(&labels, WHITE, (0, 190), (0, 60));
        assert!(a.canvas.px().iter().any(|p| *p != 0xFF_20_30_40));
        assert_eq!(a.canvas.px(), c.canvas.px());
        assert_eq!(labels.key, 7);
    }

    #[test]
    fn labels_read_from_their_own_rows_only_paint_the_same_pixels() {
        let drawn = |rows: Option<(i32, i32)>| {
            let mut f = frame_with_text();
            let l = if let Some(r) = rows { f.labels_in(1, 2, r) } else { f.labels(1, 2) };
            f.layers_with(&l, WHITE, (0, 190), (0, 60));
            (f.canvas.px().to_vec(), l.mask.len())
        };
        let (all, few, none) = (drawn(None), drawn(Some((4, 56))), drawn(Some((50, 10))));
        assert!(all.0 == few.0 && few.1 == 120 * 52, "the text is between these rows");
        assert!(none.1 == 0 && none.0.iter().all(|p| *p == 0xFF_20_30_40), "no row, nothing drawn");
    }
}
