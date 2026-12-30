use super::{afloat, deck, filled, page};
use crate::{
    domain::media::deck::Part,
    fence::{header, layout, read, to_client, view},
};
use windows::Win32::Foundation::HWND;

fn parts(h: HWND) -> Vec<Part> {
    if !page(h) || view(h, |v| v.unroll > 0.) != Some(true) {
        return vec![];
    }
    let (apart, full) = (afloat(h), filled(h));
    [Part::Pin, Part::Full].into_iter().chain((apart && !full).then_some(Part::Shut)).collect()
}

pub(in crate::fence) fn keys(h: HWND) -> Vec<char> {
    let (apart, full) = (afloat(h), filled(h));
    parts(h).into_iter().map(|p| deck::sign(p, apart, full)).collect()
}

fn at(h: HWND, screen: (i32, i32)) -> Option<Part> {
    let (parts, g) = (parts(h), layout::geo_now(h));
    let end = read(h, |f| header::tail_end(g.length(), f, false))?;
    let back = end - 1 - g.along_bar(to_client(h, screen))?;
    let i = (back >= 0).then(|| (back / g.bar.max(1)) as usize)?;
    parts.iter().rev().nth(i).copied()
}

pub(in crate::fence) fn on_bar(h: HWND, screen: (i32, i32)) -> bool {
    at(h, screen).is_some()
}

pub(in crate::fence) fn bar_click(h: HWND, screen: (i32, i32)) -> bool {
    at(h, screen).map(|p| deck::window(h, p)).is_some()
}
