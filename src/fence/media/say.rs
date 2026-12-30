use super::{State, add, control, mouse, page, reel, show, tab};
use crate::{
    app::{App, edit},
    domain::media::{
        Media, Source,
        reel::{Fault, Run},
    },
    i18n::T,
    layered::glyph as g,
    prompt, shell, store,
};
use std::path::Path;
use windows::Win32::Foundation::HWND;

const RUNTIME: &str = "https://developer.microsoft.com/microsoft-edge/webview2/consumer/";

fn name(of: &Source) -> String {
    match of {
        Source::File(p) => store::name(p),
        Source::Link(l) => l.title(),
    }
}

pub(in crate::fence) fn notice(a: &App, tab: u64, m: &Media, cramped: bool) -> Option<(char, String)> {
    let s = a.shows.get(&tab).filter(|s| s.state == State::Shown)?;
    let of = s.film.as_ref()?;
    let say = |glyph, t: T| Some((glyph, a.t(t).replace("{}", &name(of))));
    let run = s.reel.as_ref().map_or(Run::Closed, |r| r.run);
    let Run::Failed(fault) = run else {
        return match run {
            Run::Closed if cramped => say(g::FULL, T::PageSmall),
            Run::Closed if m.play.paused => Some((g::PLAY, String::new())),
            Run::Opening if of.path().is_none() && !m.play.paused => say(g::SYNC, T::Connecting),
            Run::Opening if s.extra && !m.play.paused && !s.pic.as_ref().is_some_and(|p| p.drawn()) => Some((g::SYNC, String::new())),
            _ => None,
        };
    };
    let why = s.reel.as_ref().map_or("", |r| r.why.as_str());
    match (fault, super::more::at()) {
        (Fault::Refused, _) if s.page() => say(g::PORTAL, T::PageRefused),
        (Fault::Refused, _) => say(g::LOCK, T::CameraLogin),
        (Fault::Gone, _) => say(g::WARN, T::MediaGone),
        (Fault::Unreachable, _) if why == "offline" => say(g::VIDEO, T::PageOffline),
        (Fault::Unreachable, _) if s.unseen() => say(g::WARN, T::NoAnswer),
        (Fault::Unreachable, _) if of.path().is_none() => say(g::WARN, T::NoSignal),
        (Fault::Unsupported, _) if s.page() && why == "missing" => say(g::WARN, T::WebMissing),
        (Fault::Unsupported, Some(at)) if !s.page() => Some((g::SYNC, a.t(T::PlayerLoading).replace("{}", &format!("{at} %")))),
        _ => say(g::WARN, T::CannotPlay),
    }
}

pub(super) fn login(h: HWND) {
    let Some(Source::Link(l)) = control::film(h) else { return };
    let was = shell::seal::opened(&l.login).map(|(user, _)| format!("{user}:")).unwrap_or_default();
    let Some(text) = prompt::login(&was) else { return };
    let (user, pass) = text.split_once(':').unwrap_or((&text, ""));
    let kept = shell::seal::sealed(&(user.into(), pass.into()));
    edit(|a| a.cfg.links().filter(|x| x.url == l.url).for_each(|x| x.login = kept.clone()));
    if tab(h).is_some() {
        again(h);
    }
}

pub(super) fn again(h: HWND) {
    show(h, |s| (s.reel, s.falls) = (None, 0));
    super::ask(h, 0);
    reel::watch();
    reel::redraw(h);
}

pub(super) fn answer(h: HWND, fault: Fault) {
    let helped = show(h, |s| s.reel.as_ref().is_some_and(|r| r.helped())) == Some(true);
    match fault {
        Fault::Refused if page(h) => mouse::open(h),
        Fault::Refused => login(h),
        Fault::Unreachable if show(h, |s| s.unseen()) == Some(true) => crate::undo::step(|| add::relink(h)),
        Fault::Unsupported if helped => super::more::offer(h),
        Fault::Unsupported if page(h) => shell::open(Path::new(RUNTIME)),
        _ => again(h),
    }
}
