pub const RENAME: char = '\u{E8AC}';
pub const NOTE: char = '\u{E70B}';
pub const BULLETS: char = '\u{E8FD}';
pub const TASKS: char = '\u{E73A}';
pub const COLOR: char = '\u{E790}';
pub const OPACITY: char = '\u{E706}';
pub const SIZE: char = '\u{E80A}';
pub const TINT: char = '\u{E771}';
pub const EYE: char = '\u{E890}';
pub const ROLL: char = '\u{E70E}';
pub const TAB: char = '\u{E78B}';
pub const PORTAL: char = '\u{E71B}';
pub const CLOSE: char = '\u{E711}';
pub const DELETE: char = '\u{E74D}';
pub const ADD: char = '\u{E710}';
pub const SETTINGS: char = '\u{E713}';
pub const GLOBE: char = '\u{E774}';
pub const POWER: char = '\u{E7E8}';
pub const SYNC: char = '\u{E895}';
pub const REFRESH: char = '\u{E72C}';
pub const INFO: char = '\u{E946}';
pub const WARN: char = '\u{E7BA}';
pub const HELP: char = '\u{E9CE}';
pub const CHEVRON_DOWN: char = '\u{E70D}';
pub const CHEVRON_RIGHT: char = '\u{E76C}';
pub const CHEVRON_LEFT: char = '\u{E76B}';
pub const LAYERS: char = '\u{E81E}';
pub const SPEED: char = '\u{EC4A}';
pub const SORT: char = '\u{E8CB}';
pub const CHECK: char = '\u{E73E}';
pub const DOWNLOAD: char = '\u{E896}';
pub const HEIGHT: char = '\u{E75F}';
pub const LOCK: char = '\u{E72E}';
pub const PC: char = '\u{E7F4}';
pub const LABEL: char = '\u{E8EC}';
pub const SEARCH: char = '\u{E721}';
pub const KEYBOARD: char = '\u{E765}';
pub const HIDE: char = '\u{ED1A}';
pub const ALIGN: char = '\u{E8E3}';
pub const IMAGE: char = '\u{E91B}';
pub const FONT: char = '\u{E8D2}';
pub const PICTURE: char = '\u{E8B9}';
pub const UNDO: char = '\u{E7A7}';
pub const FILTER: char = '\u{E71C}';
pub const CORNER: char = '\u{E739}';
pub const VIEW: char = '\u{E8A9}';
pub const UP: char = '\u{E70E}';
pub const DOWN: char = '\u{E70D}';
pub const STAR: char = '\u{E735}';
pub const BOLT: char = '\u{E945}';
pub const REPAIR: char = '\u{E90F}';
pub const FULL: char = '\u{E740}';
pub const SHRINK: char = '\u{E73F}';
pub const PLAY: char = '\u{E768}';
pub const PAUSE: char = '\u{E769}';
pub const SOUND: char = '\u{E767}';
pub const SOUND_LOW: char = '\u{E993}';
pub const MUTE: char = '\u{E74F}';
pub const PIN: char = '\u{E718}';
pub const UNPIN: char = '\u{E77A}';
pub const REPEAT: char = '\u{E8EE}';
pub const VIDEO: char = '\u{E714}';
pub const SLIDES: char = '\u{E786}';
pub const MOUSE: char = '\u{E962}';
pub const CUT: char = '\u{E8C6}';
pub const COPY: char = '\u{E8C8}';
pub const MORE: char = '\u{E712}';
pub const OPEN: char = '\u{E8E5}';
pub const OPEN_WITH: char = '\u{E7AC}';

pub fn folder() -> char {
    if crate::win::windows_11() { '\u{F12B}' } else { '\u{E8B7}' }
}

#[cfg(test)]
#[test]
fn windows_draws_every_glyph() {
    let hex = |s: &str| u16::from_str_radix(s.split('}').next()?, 16).ok();
    let font = crate::app::res_font("Segoe MDL2 Assets", 20, 400, 0);
    let all: Vec<u16> =
        include_str!("glyph.rs").split("\\u{").filter_map(hex).filter(|g| *g != 0xF12B || crate::win::windows_11()).collect();
    let missing: Vec<String> = all.iter().filter(|g| !super::has_glyphs(font, &[**g])).map(|g| format!("{g:X}")).collect();
    let _ = unsafe { windows::Win32::Graphics::Gdi::DeleteObject(font.into()) };
    assert!(all.len() > 60 && missing.is_empty(), "missing {missing:?}");
}
