#![windows_subsystem = "windows"]

mod app;
mod backup;
mod dialog;
mod domain;
mod fence;
mod i18n;
mod keep;
mod lasso;
mod layered;
mod mail;
mod message;
mod perf;
mod player;
mod prefs;
mod prompt;
mod render;
mod report;
mod rules;
mod search;
mod settings;
mod shell;
mod store;
mod tray;
mod undo;
mod uninstall;
mod update;
mod visibility;
mod whatsnew;
mod win;

fn main() {
    unsafe { std::env::remove_var("ELECTRON_RUN_AS_NODE") };
    if std::env::args_os().nth(1).is_some_and(|a| a == player::ARG) {
        return player::run();
    }
    app::run();
}
