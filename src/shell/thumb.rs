use crate::win::{bitmap::Pixels, wide_path};
use std::path::Path;
use windows::{
    Win32::{
        Foundation::SIZE,
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY},
    },
    core::PCWSTR,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    pub stamp: (u64, u64, i32),
}

pub fn thumbnail(p: &Path, size: i32) -> Option<Thumb> {
    let path = wide_path(p);
    let f: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }.ok()?;
    let bmp = unsafe { f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK) }.ok()?;
    let Pixels { w, h, px } = crate::win::bitmap::take(bmp)?;
    let k = size as f32 / w.max(h).max(1) as f32;
    let (dw, dh) = if k < 1. { (((w as f32 * k).round() as i32).max(1), ((h as f32 * k).round() as i32).max(1)) } else { (w, h) };
    let px = if (dw, dh) == (w, h) { px } else { crate::render::shrink(&px, (w, h), (dw, dh)) };
    Some(Thumb { w: dw, h: dh, px, stamp: (0, 0, size) })
}
