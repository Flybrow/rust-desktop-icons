use super::{layouts, quit, updates};
use crate::{
    app::{kinds, make, with},
    domain::start::Start,
    i18n::T,
    layered::glyph as g,
    report, search, settings,
    win::*,
};
use windows::Win32::Foundation::HWND;

const CHECK: usize = 4;
const ABOUT: usize = 5;
const QUIT: usize = 6;
const SETTINGS: usize = 7;
const SEARCH: usize = 8;
const UNDO: usize = 9;
const PRIVACY: usize = 10;
const NEW: usize = 11;
const NEW_END: usize = NEW + Start::ALL.len() - 1;
const URL: &str = "https://github.com/Flybrow/rust-desktop-icons";

pub(super) fn show(h: HWND) {
    let Some((m, rtl)) = with(|a| {
        let m = menu();
        let new = kinds(a, NEW, None);
        a.sub(m, T::NewFence, new, g::ADD);
        separator(m);
        a.entry(m, SEARCH, T::Search, false, g::SEARCH);
        layouts::submenu(a, m);
        a.entry(m, PRIVACY, T::PrivacyOn, a.cfg.privacy.on, g::HIDE);
        if crate::undo::available() {
            a.entry(m, UNDO, T::Undo, false, g::UNDO);
        }
        separator(m);
        a.entry(m, SETTINGS, T::Settings, false, g::SETTINGS);
        a.entry(m, CHECK, T::CheckUpdates, false, g::REFRESH);
        a.entry(m, ABOUT, T::About, false, g::INFO);
        separator(m);
        a.entry(m, QUIT, T::Quit, false, g::POWER);
        (m, a.rtl())
    }) else {
        return;
    };
    match crate::layered::menu::track(h, m, cursor_pos(), rtl) {
        k @ NEW..=NEW_END => Start::at(k - NEW).into_iter().for_each(|s| make(h, s, cursor_pos())),
        SEARCH => search::open(None),
        PRIVACY => settings::private(|p| p.on ^= true),
        UNDO => crate::undo::undo(),
        SETTINGS => settings::open(),
        CHECK => updates::check_now(h),
        ABOUT => about(),
        QUIT => quit("closed from the tray menu"),
        n => _ = layouts::handle(n),
    }
    settings::refresh();
}

fn about() {
    let text = format!(
        "Rust Desktop Icons {}\n© 2026 Flybrow, vincentxjoubert-lang\nGNU General Public License 3.0\n{URL}",
        env!("CARGO_PKG_VERSION")
    );
    report::show(&text, crate::message::Kind::Info, false);
}
