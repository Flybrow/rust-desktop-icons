use super::with;
use crate::{
    domain::start::Start,
    i18n::{self, T},
    report,
    shell::{self, Labels},
};
use std::sync::{
    Mutex,
    atomic::{AtomicU32, Ordering::Relaxed},
};

static ASKED: AtomicU32 = AtomicU32::new(0);
static TURN: Mutex<()> = Mutex::new(());

pub fn offer_menus() {
    let texts = with(|a| {
        let labels = Labels { kinds: Start::ALL.map(|s| (s, a.t(i18n::start(s).0))), settings: a.t(T::Settings), new: a.t(T::FileNew) };
        (labels, a.t(T::OpenWithUs), a.cfg.windows_menus)
    });
    let Some((labels, open, shown)) = texts.filter(|_| !cfg!(debug_assertions)) else { return };
    let mine = ASKED.fetch_add(1, Relaxed) + 1;
    std::thread::spawn(move || {
        let _turn = TURN.lock();
        if ASKED.load(Relaxed) != mine {
            return;
        }
        if !shell::offer_new(&labels, shown) {
            report::log(r"cannot write the menu entries of the desktop (HKCU\Software\Classes\DesktopBackground, .rdizone)");
        }
        if !shell::offer(open, shown) {
            report::log(r"cannot write the picture and video menu entries (HKCU\Software\Classes\SystemFileAssociations)");
        }
    });
}
