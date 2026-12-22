mod layout;
mod notes;
mod paint;
mod window;

use crate::update::notes::Block;
use crate::{
    app::{App, with},
    layered::{chrome::inside, popup},
    win::*,
};
use layout::{Layout, Metrics, button_w, hit, layout};
use std::rc::Rc;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::HFONT,
        UI::{
            Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_NEXT, VK_PRIOR, VK_UP},
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

const CLASS: PCWSTR = w!("RustDesktopIcons.Dialog");
const WIDTH: i32 = 600;
const HEAD: i32 = 72;
const APP: &str = "Rust Desktop Icons";
const ANIM: usize = 1;

pub struct Button {
    pub label: String,
    pub act: fn(),
}

pub struct Progress {
    pub value: Option<f32>,
    pub text: String,
}

pub struct Spec {
    pub title: String,
    pub body: String,
    pub buttons: Vec<Button>,
    pub progress: Option<Progress>,
    pub dismiss: fn(),
    pub notes: Vec<Block>,
    pub badge: Option<String>,
}

pub struct Dialog {
    pub hwnd: HWND,
    pub spec: Spec,
    pub hover: Option<usize>,
    pub close_hot: bool,
    pub scroll: i32,
    pub phase: u32,
    pressed: bool,
    measured: Option<Measured>,
    pub base: Option<(i32, i32, Vec<u32>)>,
}

type Measured = ((i32, i32), Rc<notes::Placed>);

pub fn register_class() {
    register(CLASS, Some(window::proc));
}

fn hwnd() -> Option<HWND> {
    with(|a| a.dialog.as_ref().map(|d| d.hwnd)).flatten()
}

pub fn close() {
    if let Some(h) = hwnd() {
        unsafe { DestroyWindow(h).ok() };
    }
}

pub fn repaint() {
    if let Some(h) = hwnd() {
        paint::render(h, &current(h));
    }
}

fn metrics(h: HWND) -> Metrics {
    let s = |v| scale(h, v);
    let area = work_area(&window_rect(h));
    Metrics {
        width: s(WIDTH),
        top: s(HEAD),
        pad: s(22),
        gap: s(16),
        line: s(20),
        bar: s(8),
        button: (s(120), s(36)),
        max_body: (area.bottom - area.top) * 3 / 5,
    }
}

fn fonts(a: &mut App, h: HWND) -> (HFONT, notes::Fonts) {
    let s = |v| scale(h, v);
    let f = notes::Fonts { section: a.font(s(12), 600), title: a.font(s(13), 600), desc: a.font(s(13), 400), icon: a.icon_font(s(13)) };
    (f.desc, f)
}

fn text(h: HWND, width: i32) -> Rc<notes::Placed> {
    let key = (width, scale(h, 96));
    let Some(found) = with(|a| {
        let (font, f) = fonts(a, h);
        a.dialog.as_ref().map(|d| match &d.measured {
            Some((k, m)) if *k == key => Ok(m.clone()),
            _ => Err((font, f, d.spec.body.clone(), d.spec.notes.clone())),
        })
    })
    .flatten() else {
        return Default::default();
    };
    let (font, f, body, blocks) = match found {
        Ok(m) => return m,
        Err(x) => x,
    };
    let top = if body.is_empty() { 0 } else { paint::measure(font, &body, width) + scale(h, 14) };
    let mut placed = notes::place(&blocks, f, width, |v| scale(h, v));
    placed.shift(top);
    let m = Rc::new(placed);
    with(|a| a.dialog.as_mut().map(|d| d.measured = Some((key, m.clone()))));
    m
}

fn current(h: HWND) -> Layout {
    let m = metrics(h);
    let font = with(|a| fonts(a, h).0).unwrap_or_default();
    let (progress, labels) = with(|a| {
        let d = a.dialog.as_ref()?;
        Some((d.spec.progress.is_some(), d.spec.buttons.iter().map(|b| b.label.encode_utf16().collect::<Vec<_>>()).collect::<Vec<_>>()))
    })
    .flatten()
    .unwrap_or_default();
    let bold = with(|a| a.font(scale(h, 13), 600)).unwrap_or_default();
    let widest = labels.iter().map(|l| crate::layered::line_width(bold, l)).max().unwrap_or(0);
    let wide = button_w(widest, (m.button.0, scale(h, 28), m.gap / 2), m.width - 2 * m.pad, labels.len());
    let line = paint::measure(font, "X", m.width).max(1);
    let m = Metrics { max_body: (m.max_body / line).max(1) * line, button: (wide, m.button.1), ..m };
    layout(&m, text(h, m.width - 2 * m.pad).height, progress, labels.len())
}

fn scroll_by(h: HWND, delta: i32) {
    scrolled(h, &current(h), delta);
}

fn scrolled(h: HWND, l: &Layout, delta: i32) {
    let max = (l.text - (l.body.3 - l.body.1)).max(0);
    with(|a| a.dialog.as_mut().map(|d| d.scroll = (d.scroll - delta).clamp(0, max)));
    paint::render(h, l);
}

fn refresh(h: HWND) {
    let l = current(h);
    let r = window_rect(h);
    if r.bottom - r.top != l.height {
        let area = work_area(&r);
        popup::resize(h, (r.right - r.left, l.height), Some((r.left, area.top + (area.bottom - area.top - l.height) / 2)));
    }
    scrolled(h, &l, 0);
}

pub fn show(spec: Spec) {
    crate::visibility::end_peek();
    if let Some(h) = hwnd() {
        with(|a| a.dialog.as_mut().map(|d| (d.spec, d.scroll, d.hover, d.measured) = (spec, 0, None, None)));
        let _ = unsafe { KillTimer(Some(h), ANIM) };
        refresh(h);
        popup::offer(h);
        return;
    }
    let ex = WS_EX_LAYERED | WS_EX_APPWINDOW | WS_EX_TOPMOST;
    let Some(h) = popup::open(CLASS, ex, WIDTH, |a| a.top + sys_scale(120)) else { return };
    with(|a| {
        a.dialog =
            Some(Dialog { hwnd: h, spec, hover: None, close_hot: false, scroll: 0, phase: 0, pressed: false, measured: None, base: None })
    });
    refresh(h);
    popup::offer(h);
}

pub fn progress(value: Option<f32>, text: String) {
    let Some(h) = hwnd() else { return };
    with(|a| {
        a.dialog.as_mut().map(|d| {
            d.spec.buttons.clear();
            d.spec.progress = Some(Progress { value, text });
        })
    });
    unsafe {
        if value.is_none() {
            SetTimer(Some(h), ANIM, 30, None);
        } else {
            let _ = KillTimer(Some(h), ANIM);
        }
    }
    refresh(h);
}

fn track(h: HWND, p: (i32, i32)) {
    track_leave(h);
    let (buttons, close) = (current(h).buttons, popup::close_rect(h));
    let (over, hot) = (hit(&buttons, p), inside(&close, p));
    let changed = with(|a| {
        let d = a.dialog.as_mut()?;
        let changed = d.hover != over || d.close_hot != hot;
        (d.hover, d.close_hot) = (over, hot);
        Some(changed)
    });
    if changed.flatten() == Some(true) {
        paint::render(h, &current(h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_that_gets_shorter_text_never_stays_scrolled_past_its_end() {
        crate::app::fake(crate::domain::Config::default());
        register_class();
        let h = popup::open(CLASS, WS_EX_LAYERED | WS_EX_TOOLWINDOW, WIDTH, |a| a.top).unwrap();
        let body = "One line of the notes\n".repeat(200);
        let spec = Spec { title: "T".into(), body, buttons: vec![], progress: None, dismiss: || {}, notes: vec![], badge: None };
        let d = Dialog {
            hwnd: h,
            spec,
            hover: None,
            close_hot: false,
            scroll: i32::MAX / 4,
            phase: 0,
            pressed: false,
            measured: None,
            base: None,
        };
        with(|a| a.dialog = Some(d));
        refresh(h);
        let (l, scroll) = (current(h), with(|a| a.dialog.as_ref().map(|d| d.scroll)).flatten().unwrap());
        assert_eq!(scroll, l.text - (l.body.3 - l.body.1), "a screen of another scale left the popup blank");
        assert!(scroll > 0);
        let _ = unsafe { DestroyWindow(h) };
    }
}
