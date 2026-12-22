mod paint;

use super::{Kind, Msg, OPEN, layout, with_msg};
use crate::{app::with, domain::matching::patterns, i18n::T, layered::chrome, win::*};
pub(super) use paint::{dims, measure, shapes, texts};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::{EM_LIMITTEXT, EM_SETSEL},
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

const HELD: isize = 1 << 30;

pub struct Input<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub glyph: char,
    pub initial: &'a str,
    pub label: Option<&'a str>,
    pub list: Option<(&'a str, &'a str)>,
}

pub(super) struct List {
    heading: String,
    none: String,
    items: Vec<String>,
}

pub(super) struct Form {
    edit: HWND,
    brush: HBRUSH,
    initial: String,
    list: Option<List>,
    label: Option<String>,
    typed: String,
    pub(super) block: layout::Block,
    hot: Option<usize>,
    first: usize,
    rest: i32,
}

fn brush() -> HBRUSH {
    unsafe { CreateSolidBrush(COLORREF(chrome::palette().card)) }
}

pub(super) fn recolor(h: HWND) {
    let Some((edit, old)) = with_msg(h, |m| m.form.as_mut().map(|f| (f.edit, std::mem::replace(&mut f.brush, brush())))).flatten() else {
        return;
    };
    unsafe {
        let _ = InvalidateRect(Some(edit), None, true);
        let _ = DeleteObject(old.into());
    }
}

pub fn input(i: Input) -> Option<String> {
    let labels = with(|a| vec![a.t(T::Ok).to_string(), a.t(T::Cancel).to_string()])?;
    let list = i.list.map(|(heading, none)| List { heading: heading.into(), none: none.into(), items: patterns(i.initial) });
    let initial = if list.is_some() { String::new() } else { i.initial.into() };
    let brush = brush();
    let label = i.label.map(Into::into);
    let form = Form {
        edit: HWND::default(),
        brush,
        initial,
        list,
        label,
        typed: String::new(),
        block: Default::default(),
        hot: None,
        first: 0,
        rest: 0,
    };
    let (answer, form) = super::run(i.text, Kind::Edit(i.glyph), Some(i.title.into()), labels, 1, Some(form));
    let form = form?;
    let _ = unsafe { DeleteObject(form.brush.into()) };
    (answer == 0).then(|| match form.list {
        Some(l) => l.items.into_iter().chain(patterns(&form.typed)).collect::<Vec<_>>().join(";"),
        None => form.typed,
    })
}

impl Form {
    pub(super) fn scrolled(&mut self, b: layout::Block) {
        self.first = b.first;
        self.block = b;
    }
}

pub(super) fn keep(h: HWND) -> Option<HWND> {
    let e = edit(h)?;
    let typed = text_of(e);
    with_msg(h, |m| m.form.as_mut().map(|f| f.typed = typed));
    Some(e)
}

pub(super) fn open(h: HWND) {
    let Some(initial) = with_msg(h, |m| m.form.as_ref().map(|f| f.initial.clone())).flatten() else { return };
    let style = WS_POPUP | WINDOW_STYLE((ES_LEFT | ES_AUTOHSCROLL) as u32);
    let Ok(e) = (unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW, w!("EDIT"), PCWSTR(wide(&initial).as_ptr()), style, 0, 0, 1, 1, Some(h), None, Some(inst()), None)
    }) else {
        return;
    };
    unsafe {
        SendMessageW(e, EM_LIMITTEXT, Some(WPARAM(255)), None);
        SendMessageW(e, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    }
    with_msg(h, |m| m.form.as_mut().map(|f| f.edit = e));
    font(h);
}

pub(super) fn font(h: HWND) {
    let Some(e) = edit(h) else { return };
    if let Some(f) = with(|a| a.font(scale(h, 14), FW_NORMAL.0)) {
        unsafe { SendMessageW(e, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1))) };
    }
}

fn edit(h: HWND) -> Option<HWND> {
    with_msg(h, |m| m.form.as_ref().map(|f| f.edit)).flatten()
}

fn text_of(e: HWND) -> String {
    let mut buf = vec![0u16; unsafe { GetWindowTextLengthW(e) }.max(0) as usize + 1];
    let n = unsafe { GetWindowTextW(e, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

#[cfg(debug_assertions)]
pub(super) fn dump(h: HWND) {
    let w = window_rect(h);
    let line = |t: &String, &(l, top, r, b): &layout::Rect| format!("{}\t{}\t{}\t{}\t{t}", w.left + l, w.top + top, w.left + r, w.top + b);
    let items = with_msg(h, |m| {
        m.form.as_ref().and_then(|f| {
            Some(f.list.as_ref()?.items.iter().zip(&f.block.chips).filter(|(_, r)| r.0 < r.2).map(|(t, r)| line(t, r)).collect())
        })
    });
    let items: Vec<String> = items.flatten().unwrap_or_default();
    let _ = std::fs::write(crate::store::root().join("message.items"), items.join("\n"));
}

pub(super) fn place(h: HWND) {
    if !visible(h) {
        return;
    }
    let Some((e, (l, t, r, b))) = with_msg(h, |m| m.form.as_ref().map(|f| (f.edit, f.block.field))).flatten() else { return };
    let (w, s) = (window_rect(h), |v| scale(h, v));
    let eh = s(22);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    let _ = unsafe { SetWindowPos(e, None, w.left + l + s(12), w.top + t + (b - t - eh) / 2, r - l - s(24), eh, flags) };
}

pub(super) fn focus(h: HWND) -> bool {
    edit(h).is_some_and(|e| unsafe { SetFocus(Some(e)) }.is_ok())
}

pub(super) fn colors(h: HWND, dc: HDC) -> Option<LRESULT> {
    let brush = with_msg(h, |m| m.form.as_ref().map(|f| f.brush)).flatten()?;
    let ui = chrome::palette();
    unsafe {
        SetTextColor(dc, COLORREF(ui.text));
        SetBkColor(dc, COLORREF(ui.card));
    }
    Some(LRESULT(brush.0 as isize))
}

pub(super) fn of(e: HWND) -> Option<HWND> {
    let holds = |m: &&Msg| m.form.as_ref().is_some_and(|f| f.edit == e && !e.is_invalid());
    OPEN.with_borrow(|o| o.iter().find(holds).map(|m| m.hwnd))
}

pub(super) fn key(msg: &MSG) -> bool {
    let e = msg.hwnd;
    let Some(h) = of(e) else { return false };
    match (msg.message, VIRTUAL_KEY(msg.wParam.0 as u16)) {
        (WM_KEYDOWN, VK_RETURN) => enter(h, e),
        (WM_KEYDOWN, VK_ESCAPE) | (WM_SYSKEYDOWN, VK_F4) => super::answer(h, None),
        (WM_KEYDOWN, VK_BACK) if msg.lParam.0 & HELD == 0 && text_of(e).is_empty() => drop_last(h),
        (WM_MOUSEWHEEL, _) => wheel(h, crate::win::wheel(msg.wParam)),
        _ => return false,
    }
    true
}

fn drop_last(h: HWND) {
    let gone = with_msg(h, |m| {
        let f = m.form.as_mut()?;
        f.first = usize::MAX;
        f.list.as_mut()?.items.pop()
    });
    if gone.flatten().is_some() {
        refit(h);
    }
}

pub(super) fn wheel(h: HWND, delta: i32) {
    let moved = with_msg(h, |m| {
        let f = m.form.as_mut()?;
        let by = crate::domain::pick::notches(&mut f.rest, delta, 120);
        let to = f.block.first.saturating_add_signed(-by as isize).min(f.block.rows.saturating_sub(1));
        (std::mem::replace(&mut f.first, to) != to).then_some(())
    });
    if moved.flatten().is_some() {
        refit(h);
    }
}

fn enter(h: HWND, e: HWND) {
    let typed = text_of(e);
    let listed = with_msg(h, |m| {
        let f = m.form.as_mut()?;
        f.first = usize::MAX;
        let l = f.list.as_mut()?;
        l.items = patterns(&format!("{};{typed}", l.items.join(";")));
        Some(!patterns(&typed).is_empty())
    })
    .flatten();
    match listed {
        Some(true) => {
            let _ = unsafe { SetWindowTextW(e, w!("")) };
            refit(h);
        }
        _ => super::answer(h, Some(0)),
    }
}

pub(super) fn refit(h: HWND) {
    super::fit(h);
    super::paint::render(h);
    place(h);
}

pub(super) fn hover(m: &mut Msg, p: (i32, i32)) -> bool {
    let Some(f) = m.form.as_mut() else { return false };
    let hot = layout::hit(&f.block.chips, p);
    std::mem::replace(&mut f.hot, hot) != hot
}

pub(super) fn click(h: HWND, p: (i32, i32)) -> bool {
    let gone = with_msg(h, |m| {
        let f = m.form.as_mut()?;
        let i = layout::hit(&f.block.chips, p)?;
        f.list.as_mut()?.items.remove(i);
        f.hot = None;
        Some(())
    });
    if gone.flatten().is_none() {
        return false;
    }
    refit(h);
    focus(h);
    true
}
