mod layout;
mod paint;

use crate::{
    app::with,
    layered::{chrome::inside, line_width, popup},
    win::*,
};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{DT_LEFT, DT_SINGLELINE, DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Info,
    Warning,
    Question,
}

struct Msg {
    hwnd: HWND,
    text: String,
    kind: Kind,
    rtl: bool,
    labels: Vec<String>,
    buttons: Vec<(i32, i32, i32, i32)>,
    shown: i32,
    cancel: usize,
    hover: Option<usize>,
    close_hot: bool,
    pressed: bool,
    answer: Option<usize>,
}

thread_local! {
    static OPEN: RefCell<Vec<Msg>> = const { RefCell::new(Vec::new()) };
}

const CLASS: PCWSTR = w!("RustDesktopIcons.Message");

pub fn register_class() {
    register(CLASS, Some(proc));
}

fn with_msg<R>(h: HWND, f: impl FnOnce(&mut Msg) -> R) -> Option<R> {
    OPEN.with_borrow_mut(|o| o.iter_mut().find(|m| m.hwnd == h).map(f))
}

pub fn ask(text: &str, kind: Kind, labels: Vec<String>, cancel: usize) -> usize {
    crate::visibility::end_peek();
    let ex = WS_EX_LAYERED | WS_EX_APPWINDOW | WS_EX_TOPMOST;
    let Some(h) = popup::open(CLASS, ex, layout::WIDTH, |a| a.top + (a.bottom - a.top) / 4) else { return cancel };
    let rtl = with(|a| a.rtl()).unwrap_or_default();
    #[cfg(debug_assertions)]
    let _ = std::fs::write(crate::store::root().join("message.txt"), format!("{text}\n{}", labels.join("\t")));
    OPEN.with_borrow_mut(|o| {
        o.push(Msg {
            hwnd: h,
            text: text.into(),
            kind,
            rtl,
            labels,
            buttons: vec![],
            shown: 0,
            cancel,
            hover: None,
            close_hot: false,
            pressed: false,
            answer: None,
        })
    });
    fit(h);
    paint::render(h);
    popup::show(h);
    let mut msg = MSG::default();
    while with_msg(h, |m| m.answer.is_none()) == Some(true) {
        if !unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            unsafe { PostQuitMessage(msg.wParam.0 as i32) };
            break;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let answer = OPEN.with_borrow_mut(|o| o.iter().position(|m| m.hwnd == h).map(|i| o.remove(i))).and_then(|m| m.answer);
    let _ = unsafe { DestroyWindow(h) };
    answer.unwrap_or(cancel)
}

fn fit(h: HWND) {
    let s = |v| scale(h, v);
    let Some((text, labels)) = with_msg(h, |m| (m.text.clone(), m.labels.clone())) else { return };
    let Some((body, bold)) = with(|a| (a.font(s(13), FW_NORMAL.0), a.font(s(13), FW_SEMIBOLD.0))) else { return };
    let wide = |t: &str| t.encode_utf16().collect::<Vec<u16>>();
    let text_h = crate::layered::measure(body, &wide(text.as_str()), s(layout::text_w()), DT_LEFT | DT_WORDBREAK);
    let line = crate::layered::measure(body, &wide("Ag"), s(layout::text_w()), DT_LEFT | DT_SINGLELINE);
    let widths: Vec<i32> = labels.iter().map(|l| line_width(bold, &wide(l))).collect();
    let r = window_rect(h);
    let area = work_area_at((r.left, r.top));
    let (height, shown, buttons) = layout::layout(s, (text_h, line), &widths, area.bottom - area.top - s(40));
    with_msg(h, |m| (m.buttons, m.shown) = (buttons, shown));
    let w = s(layout::WIDTH);
    let x = r.left.clamp(area.left, (area.right - w).max(area.left));
    let y = r.top.clamp(area.top + s(20), (area.bottom - s(20) - height).max(area.top));
    popup::resize(h, (w, height), Some((x, y)));
}

fn answer(h: HWND, i: Option<usize>) {
    with_msg(h, |m| m.answer = Some(i.unwrap_or(m.cancel)));
}

fn key(h: HWND, vk: VIRTUAL_KEY) {
    let labels = with_msg(h, |m| m.labels.clone()).unwrap_or_default();
    match vk {
        VK_RETURN | VK_SPACE => answer(h, Some(0)),
        VK_ESCAPE => answer(h, None),
        k => {
            if let Some(i) = layout::initial(&labels, k.0) {
                answer(h, Some(i));
            }
        }
    }
}

fn track(h: HWND, p: (i32, i32)) {
    track_leave(h);
    let hot = inside(&popup::close_rect(h), p);
    let changed = with_msg(h, |m| {
        let over = layout::hit(&m.buttons, p);
        let changed = (m.hover, m.close_hot) != (over, hot);
        (m.hover, m.close_hot) = (over, hot);
        changed
    });
    if changed == Some(true) {
        paint::render(h);
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => return popup::hit(h, lp, layout::HEAD),
        WM_MOUSEMOVE => track(h, xy(lp)),
        WM_MOUSELEAVE => {
            if with_msg(h, |m| m.hover.take().is_some() || std::mem::take(&mut m.close_hot)) == Some(true) {
                paint::render(h);
            }
        }
        WM_LBUTTONDOWN => _ = with_msg(h, |m| m.pressed = true),
        WM_LBUTTONUP if with_msg(h, |m| std::mem::take(&mut m.pressed)) == Some(true) => {
            let p = xy(lp);
            if inside(&popup::close_rect(h), p) {
                answer(h, None);
            } else if let Some(i) = with_msg(h, |m| layout::hit(&m.buttons, p)).flatten() {
                answer(h, Some(i));
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => key(h, VIRTUAL_KEY(wp.0 as u16)),
        WM_CLOSE => answer(h, None),
        WM_DPICHANGED => {
            popup::follow_dpi(h, lp);
            fit(h);
            paint::render(h);
        }
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}
