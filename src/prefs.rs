use crate::{
    app::{App, change, offer_menus},
    i18n::{self, T},
    shell,
    tray::updates,
};

pub fn lang_name(a: &App) -> &'static str {
    a.cfg.lang.as_deref().and_then(i18n::index).map_or(a.t(T::Auto), |i| i18n::LANGS[i].1)
}

pub fn set_lang(choice: usize) {
    change(|c| c.lang = choice.checked_sub(1).and_then(|i| i18n::LANGS.get(i)).map(|l| l.0.to_string()));
    offer_menus();
    crate::fence::restyle_all();
    crate::settings::refresh();
}

pub fn toggle_autostart() {
    let Some(on) = crate::app::with(|a| !a.cfg.autostart) else { return };
    if autostart(on) {
        change(|c| c.autostart = on);
    }
}

pub fn autostart(on: bool) -> bool {
    let done = shell::set_autostart(on);
    if !done {
        crate::report::alert(crate::i18n::T::ErrSave, &format!(r"Task Scheduler, HKCU\{}", shell::RUN));
    }
    done
}

pub fn toggle_windows_menus() {
    change(|c| c.windows_menus ^= true);
    offer_menus();
}

pub fn toggle_tray() {
    change(|c| c.hide_tray ^= true);
    crate::tray::show_icon();
}

pub fn toggle_auto_update() {
    change(|c| {
        c.auto_update ^= true;
        updates::enable(c.auto_update);
    });
}
