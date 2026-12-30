use crate::{
    app::{self, with},
    domain::{
        Fence,
        kind::ignored,
        lasso::{self, LEAST, Point},
        pins::key,
        screens::Rect,
        system::Sys,
    },
    fence,
    shell::hide::Desk,
    store, undo,
    win::*,
};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::Win32::Foundation::RECT;

pub type Drawn = [Point; 2];

const HIDDEN_SYSTEM: u32 = 0x6;

fn screen([a, b]: Drawn) -> (Rect, impl Fn(i32) -> i32) {
    let r = RECT { left: a.0.min(b.0), top: a.1.min(b.1), right: a.0.max(b.0) + 1, bottom: a.1.max(b.1) + 1 };
    let area = sides(work_area(&r));
    (area, move |v| scale_at((area[0] + area[2] / 2, area[1] + area[3] / 2), v))
}

pub fn zone(drawn: Drawn) -> Option<Rect> {
    let (area, s) = screen(drawn);
    lasso::zone(drawn, area, s(LEAST), (s(Fence::MIN.0), s(Fence::MIN.1)))
}

fn plain(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| !ignored(&store::name(p), m.file_attributes() & HIDDEN_SYSTEM == HIDDEN_SYSTEM, ""))
}

fn circled() -> Vec<PathBuf> {
    let (Some(desk), Some(pins)) = (Desk::open(), with(|a| a.cfg.pin_keys())) else { return vec![] };
    desk.picked().into_iter().filter(|p| !pins.contains(&key(p)) && (Sys::of(p).is_some() || plain(p))).collect()
}

pub fn around(drawn: Drawn) -> Option<(Rect, Vec<PathBuf>)> {
    let (zone, icons, (area, s)) = (zone(drawn)?, circled(), screen(drawn));
    let grid = with(|a| fence::grid_of(&a.cfg.look, &s)).flatten().filter(|_| !icons.is_empty());
    let rect = grid.map_or(zone, |g| lasso::holding(icons.len(), zone, g, (s(Fence::MIN.0), s(Fence::MIN.1)), area));
    Some((rect, icons))
}

pub fn make(drawn: Drawn) {
    if let Some((rect, icons)) = around(drawn) {
        undo::step(|| app::gather(rect, icons));
    }
}
