use super::lru::{Lru, Scaled};
use crate::{
    layered::Dib,
    render::{opaque_if_flat, shrink},
};
use std::{
    collections::HashSet,
    sync::{
        Arc, LazyLock, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::COLORREF,
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, GdiFlush, HDC, SelectObject,
            SetDIBitsToDevice,
        },
        UI::{
            Controls::{CLR_NONE, HIMAGELIST, IImageList, IImageList2, ILD_TRANSPARENT, IMAGELISTDRAWPARAMS},
            Shell::{SHGetImageList, SHIL_EXTRALARGE, SHIL_JUMBO, SHIL_LARGE, SHIL_SMALL},
        },
    },
    core::Interface,
};

const BUDGET: usize = 6 << 20;
const MOVING_BUDGET: usize = 1 << 20;
const READY: usize = 1 << 20;

type Key = (i32, i32, i32);
type Shared = LazyLock<Mutex<Lru<Key>>>;

static CACHE: Shared = LazyLock::new(|| Mutex::new(Lru::new(BUDGET)));
static MOVING: Shared = LazyLock::new(|| Mutex::new(Lru::new(MOVING_BUDGET)));

fn with<T>(cache: &Shared, f: impl FnOnce(&mut Lru<Key>) -> T) -> Option<T> {
    cache.lock().ok().map(|mut c| f(&mut c))
}

pub fn forget_moving() {
    with(&MOVING, |c| *c = Lru::new(MOVING_BUDGET));
}

fn query() -> Vec<(i32, i32)> {
    let mut v: Vec<(i32, i32)> = [SHIL_SMALL, SHIL_LARGE, SHIL_EXTRALARGE, SHIL_JUMBO]
        .into_iter()
        .filter_map(|l| {
            let list = unsafe { SHGetImageList::<IImageList>(l as i32) }.ok()?;
            let (mut w, mut h) = (0, 0);
            unsafe { list.GetIconSize(&mut w, &mut h) }.ok()?;
            Some((l as i32, w))
        })
        .collect();
    v.sort_by_key(|&(_, n)| n);
    v
}

fn lists() -> Option<&'static [(i32, i32)]> {
    static LISTS: OnceLock<Vec<(i32, i32)>> = OnceLock::new();
    static LOGGED: AtomicBool = AtomicBool::new(false);
    if let Some(l) = LISTS.get() {
        return Some(l);
    }
    let v = query();
    if v.is_empty() {
        if !LOGGED.swap(true, Ordering::Relaxed) {
            crate::report::log("system image lists unavailable, icons will be retried");
        }
        return None;
    }
    Some(LISTS.get_or_init(|| v))
}

fn pick(lists: &[(i32, i32)], rest: i32) -> Option<(i32, i32)> {
    lists.iter().find(|&&(_, n)| n >= rest).or(lists.last()).copied()
}

fn draw(dc: HDC, list: i32, index: i32, (x, y): (i32, i32), n: i32) {
    unsafe {
        if let Ok(l) = SHGetImageList::<IImageList>(list) {
            let p = IMAGELISTDRAWPARAMS {
                cbSize: size_of::<IMAGELISTDRAWPARAMS>() as u32,
                himl: HIMAGELIST(l.as_raw() as _),
                i: index,
                hdcDst: dc,
                x,
                y,
                cx: n,
                cy: n,
                rgbBk: COLORREF(CLR_NONE as u32),
                fStyle: ILD_TRANSPARENT.0,
                ..Default::default()
            };
            let _ = l.Draw(&p);
        }
    }
}

fn native(list: i32, index: i32, n: i32) -> Option<Dib> {
    let mut big = Dib::new(n, n)?;
    unsafe {
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, big.bmp.into());
        draw(dc, list, index, (0, 0), n);
        let _ = GdiFlush();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
    }
    opaque_if_flat(big.px(), n, (0, 0, n, n));
    Some(big)
}

fn scaled(list: i32, index: i32, n: i32, (px, rest): (i32, i32)) -> Option<Scaled> {
    let key = (list, index, px);
    if let Some(hit) = [&CACHE, &MOVING].into_iter().find_map(|c| with(c, |c| c.get(&key)).flatten()) {
        return Some(hit);
    }
    let small = Arc::new(shrink(native(list, index, n)?.px(), (n, n), (px, px)));
    match px == rest {
        true => with(&CACHE, |c| c.keep(key, small.clone())),
        false => with(&MOVING, |c| c.put(key, small.clone())),
    };
    Some(small)
}

pub fn ready(icons: impl Iterator<Item = i32>, px: i32) {
    let Some((list, n)) = lists().and_then(|l| pick(l, px)) else { return };
    let Ok(all) = (unsafe { SHGetImageList::<IImageList2>(list) }) else { return };
    let (mut seen, room) = (HashSet::new(), READY / (px * px * 4).max(1) as usize);
    for i in icons.filter(|i| *i >= 0 && seen.insert(*i)).take(room) {
        match n == px {
            true => _ = unsafe { all.ForceImagePresent(i, 0) },
            false => _ = scaled(list, i, n, (px, px)),
        }
    }
}

pub fn draw_icon(dc: HDC, index: i32, (x, y): (i32, i32), (px, rest): (i32, i32)) {
    let Some((list, n)) = lists().and_then(|l| pick(l, rest)) else { return };
    if n == px {
        return draw(dc, list, index, (x, y), px);
    }
    let Some(pixels) = scaled(list, index, n, (px, rest)) else { return };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: px,
            biHeight: -px,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe { SetDIBitsToDevice(dc, x, y, px as u32, px as u32, 0, 0, 0, px as u32, pixels.as_ptr().cast(), &info, DIB_RGB_COLORS) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_animated_icon_keeps_the_list_of_its_resting_size() {
        let l = [(1, 16), (0, 32), (2, 48), (4, 256)];
        assert_eq!([16, 24, 40, 48, 64, 300].map(|rest| pick(&l, rest).unwrap().0), [1, 0, 2, 2, 4, 4]);
        assert_eq!(pick(&[], 48), None);
        assert_eq!(shrink(&[0xFF11_2233; 4], (2, 2), (3, 3)), vec![0xFF11_2233; 9], "a bouncing icon is enlarged from it");
    }

    #[test]
    fn an_animated_icon_is_decoded_once_per_size() {
        with(&MOVING, |c| c.put((4, 7, 50), Arc::new(vec![9; 50 * 50])));
        assert_eq!(scaled(4, 7, 256, (50, 48)).unwrap()[0], 9, "the second icon of a bounce comes from the cache");
        forget_moving();
        assert_eq!(with(&MOVING, |c| c.used), Some(0), "and nothing is kept once the icons rest");
    }

    #[test]
    fn the_icons_of_a_tab_are_ready_before_it_is_shown() {
        let index = crate::shell::info(std::path::Path::new(r"C:\Windows\explorer.exe")).0;
        let Some((list, n)) = lists().and_then(|l| pick(l, 40)) else { return };
        ready([-1, index, index].into_iter(), n);
        assert_eq!(
            with(&CACHE, |c| c.get(&(list, index, n)).is_some()),
            Some(false),
            "an icon of a size Windows has stays in its own list"
        );
        ready([-1, index].into_iter(), 37);
        assert_eq!(with(&CACHE, |c| c.get(&(list, index, 37)).map(|v| v.len())), Some(Some(37 * 37)), "the others are made here");
    }
}
