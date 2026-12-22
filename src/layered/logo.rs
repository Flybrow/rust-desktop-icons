use crate::win::inst;
use std::{cell::RefCell, rc::Rc};
use windows::{
    Win32::UI::WindowsAndMessaging::{HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW},
    core::PCWSTR,
};

thread_local! {
    static CACHE: RefCell<Option<(i32, Rc<Vec<u32>>)>> = const { RefCell::new(None) };
}

fn load(px: i32) -> Option<Vec<u32>> {
    let icon = HICON(unsafe { LoadImageW(Some(inst()), PCWSTR(1 as _), IMAGE_ICON, px, px, LR_DEFAULTCOLOR) }.ok()?.0);
    crate::win::bitmap::icon(icon).filter(|p| p.w == px && p.h == px).map(|p| p.px)
}

pub fn pixels(px: i32) -> Option<Rc<Vec<u32>>> {
    if let Some(hit) = CACHE.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == px).map(|(_, p)| p.clone())) {
        return Some(hit);
    }
    let p = Rc::new(load(px)?);
    CACHE.with(|c| *c.borrow_mut() = Some((px, p.clone())));
    Some(p)
}
