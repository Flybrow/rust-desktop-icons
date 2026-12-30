pub mod desk_icons;
mod faces;
mod fences;
use fences::tidy;
mod instance;
mod make;
mod menus;
mod res;
pub use res::{installed_fonts, make as res_font, note_font};
pub mod screens;
pub mod theme;
mod view;

use crate::{
    domain::{Config, Fence, motions::Motion},
    fence,
    i18n::{self, T},
    report, rules, settings, shell, store, tray,
    win::*,
};
pub use fences::{close, duplicate, rebuild, recover, reopen};
pub use make::{choose, gather, kinds, make, new_fence, new_media};
pub use menus::offer_menus;
use std::{
    cell::RefCell,
    collections::HashSet,
    path::{Path, PathBuf},
};
pub use view::{Filter, Item, Note, Rename, View};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::HFONT,
        System::Ole::OleInitialize,
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

pub struct App {
    pub cfg: Config,
    pub views: Vec<View>,
    fonts: faces::Faces<HFONT>,
    pub taskbar: u32,
    pub seen: Option<HashSet<PathBuf>>,
    pub desk: Vec<shell::Watch>,
    pub panel: Option<settings::Panel>,
    pub dialog: Option<crate::dialog::Dialog>,
    pub sys_drag: Vec<crate::domain::system::Sys>,
    pub shows: fence::Shows,
    save_error: Option<String>,
    save_reported: bool,
}

impl App {
    pub fn new(cfg: Config, taskbar: u32) -> App {
        App {
            cfg,
            views: vec![],
            fonts: faces::Faces::new(256),
            taskbar,
            seen: None,
            desk: vec![],
            panel: None,
            dialog: None,
            sys_drag: vec![],
            shows: Default::default(),
            save_error: None,
            save_reported: false,
        }
    }

    pub fn lang(&self) -> usize {
        i18n::resolve(self.cfg.lang.as_deref(), shell::locale())
    }

    pub fn t(&self, k: T) -> &'static str {
        i18n::get(self.lang(), k)
    }

    pub fn rtl(&self) -> bool {
        i18n::rtl(self.lang())
    }

    pub fn moves(&self, m: Motion) -> bool {
        self.cfg.moves(m, crate::win::animations())
    }

    pub fn view(&mut self, h: HWND) -> Option<&mut View> {
        self.views.iter_mut().find(|v| v.hwnd == h)
    }

    pub fn fence(&mut self, id: u64) -> Option<&mut Fence> {
        self.cfg.fence_mut(id)
    }

    pub fn fence_of(&mut self, h: HWND) -> Option<&mut Fence> {
        let id = self.view(h)?.id;
        self.fence(id)
    }

    pub fn save(&mut self) {
        match store::save(&self.cfg) {
            Err(e) => {
                report::log(&format!("save failed: {e}"));
                self.save_error.get_or_insert(e.to_string());
            }
            Ok(()) => self.save_reported = false,
        }
    }
}

#[cfg(test)]
pub fn fake(cfg: Config) {
    APP.with(|a| *a.borrow_mut() = Some(App::new(cfg, 0)));
}

#[cfg(test)]
pub fn fake_view(h: HWND) {
    with(|a| a.views.push(View::new(h, &a.cfg.fences[0])));
}

pub fn save_now() {
    fence::save_notes();
    with(|a| a.save());
    check_save();
    crate::keep::settle();
}

pub fn unsaved() -> bool {
    with(|a| a.save_error.is_some() || a.save_reported) != Some(false)
}

pub fn check_save() {
    if let Some(e) = with(|a| a.save_error.take().filter(|_| !std::mem::replace(&mut a.save_reported, true))).flatten() {
        report::alert(T::ErrSave, &e);
    }
}

pub fn refaced(from: &Path, to: &Path) {
    if with(|a| a.cfg.faced(from)) == Some(true) {
        edit(|a| a.cfg.reface(from, to));
    }
    if with(|a| a.cfg.repictured(from, to)) == Some(true) {
        edit(|_| {});
    }
}

thread_local! {
    static HELD: std::cell::Cell<(u32, bool)> = const { std::cell::Cell::new((0, false)) };
}

pub fn batched<R>(f: impl FnOnce() -> R) -> R {
    HELD.set((HELD.get().0 + 1, HELD.get().1));
    let out = f();
    let (depth, owed) = HELD.get();
    HELD.set((depth - 1, owed && depth > 1));
    if depth == 1 && owed {
        with(|a| a.save());
        check_save();
    }
    out
}

pub fn edit<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    let held = HELD.get().0 > 0;
    let out = with(|a| {
        let out = f(a);
        if held {
            HELD.set((HELD.get().0, true));
        } else {
            a.save();
        }
        out
    });
    check_save();
    out
}

pub fn change(f: impl FnOnce(&mut Config)) {
    edit(|a| f(&mut a.cfg));
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn moves(m: Motion) -> bool {
    with(|a| a.moves(m)) == Some(true)
}

pub fn text(k: crate::i18n::T) -> String {
    with(|a| a.t(k).to_string()).unwrap_or_default()
}

pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn run() {
    let has = |arg: &str| std::env::args_os().any(|a| a == arg);
    if has(shell::UNINSTALL_ARG) {
        return crate::uninstall::run();
    }
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("RDI_CRASH_MS").ok().and_then(|v| v.parse().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            unsafe { windows::Win32::System::Diagnostics::Debug::RaiseException(0xC000_0005, 0, None) };
        });
    }
    unsafe {
        windows::Win32::System::Diagnostics::Debug::SetErrorMode(windows::Win32::System::Diagnostics::Debug::SEM_FAILCRITICALERRORS);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let shown = tray::shown::asked();
        let (relaunch, ask) = (has(shell::RELAUNCH_ARG), tray::ask::typed());
        let Some(_mutex) = instance::claim(relaunch) else {
            match (relaunch, shown.is_empty()) {
                (true, _) => {}
                (_, true) => tray::ask::request(ask),
                _ => tray::shown::hand_over(&shown),
            }
            return;
        };
        report::install_panic_hook();
        report::log(if relaunch { "started after an update" } else { "started" });
        if let Err(e) = OleInitialize(None) {
            report::log(&format!("OLE unavailable: {e}"));
        }
        if let Err(e) = crate::win::follow_desktop() {
            report::log(&format!("cannot follow the desktop shown over a full-screen program: {e}"));
        }
        register(fence::CLASS, Some(fence::proc));
        settings::register_class();
        crate::layered::menu::register_class();
        crate::message::register_class();
        fence::register_classes();
        crate::dialog::register_class();
        crate::keep::cover::register_class();
        crate::visibility::register_class();
        crate::search::register_class();
        crate::lasso::register_class();
        let Some(tray) = tray::create() else { return report::log("cannot create the tray window") };
        let existed = store::root().join("config.json").exists();
        let (mut cfg, damaged) = store::load();
        cfg.fences.iter_mut().for_each(crate::domain::Fence::unfill);
        std::thread::spawn(crate::update::clean);
        let stopped = shell::sync_autostart(cfg.autostart) != cfg.autostart;
        tray::updates::enable(cfg.auto_update);
        let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
        crate::win::allow(tray, &[taskbar]);
        APP.with(|a| *a.borrow_mut() = Some(App::new(cfg, taskbar)));
        if matches!(damaged, Some(store::Damage::Held(_))) {
            with(|a| a.save_reported = true);
        }
        if stopped {
            change(|c| c.autostart = false);
        }
        theme::apply(false);
        tray::show_icon();
        tidy(damaged.is_none());
        recover();
        crate::keep::resume();
        crate::keep::sync(false);
        screens::adapt();
        rebuild();
        match damaged {
            Some(store::Damage::SetAside(bad)) => report::alert(T::ErrConfig, &bad.display().to_string()),
            Some(store::Damage::Held(main)) => report::alert(T::ErrConfigHeld, &main.display().to_string()),
            None => {}
        }
        desk_icons::hide_placed();
        crate::keep::offer_cloud();
        rules::watch(tray);
        offer_menus();
        crate::visibility::recover();
        crate::visibility::hotkeys::register();
        crate::visibility::hotkeys::warn();
        crate::visibility::sync_dblclick();
        crate::visibility::privacy::sync(false);
        tray::ask::launch(tray, ask);
        tray::shown::ask(shown);
        crate::whatsnew::show(existed);
        if let Some(code) = crate::update::failed_install(&crate::update::args()) {
            tray::updates::install_failed(code);
        }
        tray::updates::schedule();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            crate::perf::turn(&msg, || {
                if !crate::visibility::key(&msg) && !fence::key(&msg) {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            });
        }
        shell::clip::keep();
        crate::fence::commit_edits();
        crate::keep::drain();
        crate::visibility::shutdown();
        crate::keep::shutdown();
        let _ = tray::icon(tray, NIM_DELETE);
        save_now();
        drop(APP.with(|a| a.borrow_mut().take()));
        crate::player::stop();
    }
}
