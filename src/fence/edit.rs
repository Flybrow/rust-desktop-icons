use super::{cell, label_font, layout, metrics, reload, title_font, update_tab, view};
use crate::domain::side::Side;
use crate::{
    app::{Rename, View, with},
    domain::names,
    i18n::T,
    report, shell, store,
    win::*,
};
use std::path::PathBuf;
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::HFONT,
    UI::{
        Input::KeyboardAndMouse::{GetFocus, VK_ESCAPE, VK_F4, VK_RETURN},
        WindowsAndMessaging::*,
    },
};

pub fn key(msg: &MSG) -> bool {
    let k = msg.wParam.0 as u16;
    let closes = msg.message == WM_SYSKEYDOWN && k == VK_F4.0;
    let undoes = msg.message == WM_KEYDOWN && crate::undo::shortcut(k);
    if !closes && !undoes && (msg.message != WM_KEYDOWN || (k != VK_RETURN.0 && k != VK_ESCAPE.0)) {
        return false;
    }
    let of = |v: &View| v.edit.as_ref().filter(|e| e.0 == msg.hwnd).map(|e| (v.hwnd, matches!(e.1, Rename::Title(_, true))));
    let Some((parent, new)) = with(|a| a.views.iter().find_map(of)).flatten() else { return false };
    if undoes && !(new && untouched(msg.hwnd)) {
        return false;
    }
    finish(parent, k == VK_RETURN.0);
    crate::message::front();
    if undoes {
        crate::undo::undo();
    }
    true
}

pub fn renaming() -> bool {
    let focus = unsafe { GetFocus() };
    !focus.is_invalid() && with(|a| a.views.iter().any(|v| v.edit.as_ref().is_some_and(|e| e.0 == focus))) == Some(true)
}

fn open(h: HWND, r: RECT, text: &str, font: HFONT, target: Rename) {
    let (x, y) = super::to_screen(h, (r.left, r.top));
    let at = RECT { left: x, top: y, right: x + r.right - r.left, bottom: y + r.bottom - r.top };
    if let Some(e) = edit_popup(h, at, text, font) {
        view(h, |v| v.edit = Some((e, target)));
    }
}

pub fn name_new(fence: u64) {
    super::window(fence).filter(|h| in_sight(*h)).into_iter().for_each(|h| name(h, true));
}

fn in_sight(h: HWND) -> bool {
    let r = window_rect(h);
    ours(root_at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)))
}

pub(super) fn title(h: HWND) {
    name(h, false);
}

fn name(h: HWND, new: bool) {
    if super::mask(h).is_some_and(|m| m.titles) {
        return;
    }
    let Some((text, tab, font)) = with(|a| {
        let t = a.fence_of(h)?.active();
        let (text, tab) = (t.title.clone(), t.id);
        Some((text, tab, title_font(a, h)))
    })
    .flatten() else {
        return;
    };
    if layout::borderless(h) && view(h, |v| !std::mem::replace(&mut v.reveal, true)) == Some(true) {
        super::render(h);
    }
    let (g, pad, wide) = (layout::geo_now(h), scale(h, 5), scale(h, 220));
    let (x0, y0, x1, _) = g.bar_rect();
    let (left, right) = match g.side {
        Side::Left => (x0 + pad, x0 + wide),
        Side::Right => (x1 - wide, x1 - pad),
        _ => (x0 + pad, x1 - pad),
    };
    open(h, RECT { left, top: y0 + pad, right, bottom: y0 + g.bar - pad }, &text, font, Rename::Title(tab, new));
}

pub(super) fn label(h: HWND, path: &PathBuf) -> Option<(RECT, String)> {
    let icon = metrics(h).1;
    let g = layout::geo_now(h);
    let shape = super::shape(h, g.grid_w());
    let (text, origin) = with(|a| {
        let flow = layout::flow(a, h, g.grid_w(), shape)?;
        let v = a.view(h)?;
        let i = v.items.iter().position(|it| &it.path == path)?;
        let (x, y) = flow.origin(i);
        Some((String::from_utf16_lossy(&v.items[i].name), g.cell((x, y - v.scroll), (shape.w, shape.h))))
    })
    .flatten()?;
    Some((cell::label_at(origin, shape, icon, |v| scale(h, v)), text))
}

pub(super) fn item(h: HWND, path: &PathBuf) {
    if crate::domain::system::Sys::of(path).is_some() || super::press::locked(h) || super::loader::gap(path) || super::masked(h) {
        return;
    }
    let s = |v| scale(h, v);
    let (Some((r, text)), Some(font)) = (label(h, path), with(|a| label_font(a, h))) else { return };
    open(
        h,
        RECT { top: r.top - s(2), bottom: r.top + s(22), left: r.left - s(10), right: r.right + s(10) },
        &text,
        font,
        Rename::Item(path.clone(), text.clone()),
    );
}

pub(super) fn leave(h: HWND) {
    if view(h, |v| v.edit.is_some()) == Some(true) {
        finish(h, true);
    }
}

pub(super) fn finish(h: HWND, commit: bool) {
    crate::undo::step(|| commit_edit(h, commit));
    if view(h, |v| !v.inside && std::mem::take(&mut v.reveal)) == Some(true) {
        super::render(h);
    }
}

fn commit_edit(h: HWND, commit: bool) {
    let Some((e, target)) = with(|a| a.view(h)?.edit.take()).flatten() else {
        return;
    };
    let text = take_text(e);
    if !commit {
        return;
    }
    match target {
        Rename::Title(tab, _) if !text.trim().is_empty() => {
            update_tab(h, tab, |t| t.title = text.trim().chars().filter(|c| !c.is_control()).take(64).collect())
        }
        Rename::Item(path, shown) => {
            let file = store::name(&path);
            if let Some(name) = names::renamed(&file, &shown, &text) {
                let dest = path.with_file_name(&name);
                let result = if names::reserved(&name) {
                    Err(std::io::Error::from(std::io::ErrorKind::InvalidFilename))
                } else if dest.exists() && !shell::same_path(&dest, &path) {
                    Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists))
                } else {
                    store::rename_new(&path, &dest)
                };
                match result {
                    Ok(()) => {
                        crate::undo::moved(&path, &dest);
                        view(h, |v| v.selected.remove(&path) && v.selected.insert(dest.clone()));
                        if crate::app::edit(|a| a.cfg.renamed(&path, &dest, store::tab_dir)) == Some(true) {
                            crate::keep::soon();
                        }
                        reload(h)
                    }
                    Err(err) => report::alert(T::ErrRename, &format!("{file} → {name} ({err})")),
                }
            }
        }
        Rename::Title(..) => {}
    }
}
