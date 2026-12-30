use super::orders::Place;
use crate::win::register_with;
use corners::clip;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Once,
};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
    core::*,
};

mod corners;

#[derive(Default)]
struct Inner {
    radii: Cell<[i32; 4]>,
    ready: Cell<bool>,
    away: Cell<bool>,
    changed: RefCell<Option<Rc<dyn Fn()>>>,
    gone: Cell<bool>,
}

pub struct Pane {
    h: HWND,
    inner: Box<Inner>,
}

const CLASS: PCWSTR = w!("RustDesktopIcons.Pane");
const MOVED: u32 = WM_APP;
const READY: u32 = WM_APP + 1;

pub fn show(pane: isize, on: bool) {
    let _ = unsafe { PostMessageW(Some(HWND(pane as _)), READY, WPARAM(on as usize), LPARAM(0)) };
}

fn known((w, h): (i32, i32)) -> (i32, i32) {
    (w.max(1), h.max(1))
}

impl Pane {
    pub fn new(owner: isize, at: &Place, through: bool) -> Result<Self> {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| register_with(CLASS, Some(proc), HBRUSH(unsafe { GetStockObject(BLACK_BRUSH) }.0)));
        let inner = Box::new(Inner { radii: Cell::new(at.radii), away: Cell::new(!at.shown), ..Default::default() });
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if through { WS_EX_LAYERED | WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) };
        let (me, owner, (x, y), (w, h)): (*const Inner, _, _, _) = (&*inner, HWND(owner as _), at.at, known(at.size));
        let style = WS_POPUP | WS_CLIPCHILDREN;
        let inst = Some(crate::win::inst());
        let window = unsafe { CreateWindowExW(ex, CLASS, w!(""), style, x, y, w, h, Some(owner), None, inst, Some(me as _))? };
        let pane = Self { h: window, inner };
        if through {
            unsafe { SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)? };
        }
        clip(window, (w, h), at.radii);
        Ok(pane)
    }

    pub fn hwnd(&self) -> HWND {
        self.h
    }

    pub fn size(&self) -> (i32, i32) {
        let r = crate::win::client_rect(self.h);
        (r.right, r.bottom)
    }

    pub fn put(&self, to: &Place) {
        let ((x, y), size) = (to.at, known(to.size));
        let (cut, same) = (self.inner.radii.replace(to.radii) != to.radii, self.size() == size);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER;
        let _ = unsafe { SetWindowPos(self.h, None, x, y, size.0, size.1, flags) };
        if cut && same {
            clip(self.h, size, to.radii);
        }
        self.inner.away.set(!to.shown);
        reveal(self.h, &self.inner);
    }

    pub fn show(&self, on: bool) {
        self.inner.ready.set(on);
        reveal(self.h, &self.inner);
    }

    pub fn under(&self, other: &Self) {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER;
        let _ = unsafe { SetWindowPos(self.h, Some(other.h), 0, 0, 0, 0, flags) };
    }

    pub fn changed(&self, f: impl Fn() + 'static) {
        *self.inner.changed.borrow_mut() = Some(Rc::new(f));
    }
}

fn reveal(h: HWND, inner: &Inner) {
    let on = inner.ready.get() && !inner.away.get();
    if on != crate::win::visible(h) {
        let _ = unsafe { ShowWindow(h, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }
}

fn above(h: HWND, zone: HWND) {
    let topmost = |h| unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0;
    let next = unsafe { GetWindow(zone, GW_HWNDPREV) }.ok();
    if next != Some(h) || topmost(h) != topmost(zone) {
        let top = if topmost(zone) { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let after = next.filter(|n| *n != h && topmost(*n) == topmost(zone)).unwrap_or(top);
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER;
        let _ = unsafe { SetWindowPos(h, Some(after), 0, 0, 0, 0, flags) };
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.inner.changed.take();
        if !self.inner.gone.get() {
            let _ = unsafe { DestroyWindow(self.h) };
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_NCCREATE {
            SetWindowLongPtrW(h, GWLP_USERDATA, (*(l.0 as *const CREATESTRUCTW)).lpCreateParams as isize);
        }
        if let Some(inner) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Inner).as_ref() {
            match m {
                WM_WINDOWPOSCHANGING => {
                    let p = &mut *(l.0 as *mut WINDOWPOS);
                    if !p.flags.contains(SWP_NOACTIVATE) {
                        p.flags |= SWP_NOZORDER;
                    }
                }
                WM_WINDOWPOSCHANGED if !(*(l.0 as *const WINDOWPOS)).flags.contains(SWP_NOZORDER) => {
                    _ = PostMessageW(Some(h), MOVED, WPARAM(0), LPARAM(0))
                }
                MOVED => _ = GetWindow(h, GW_OWNER).map(|zone| above(h, zone)),
                WM_SIZE => clip(h, (l.0 as u16 as i32, (l.0 >> 16) as u16 as i32), inner.radii.get()),
                READY => {
                    inner.ready.set(w.0 != 0);
                    reveal(h, inner);
                }
                WM_NCDESTROY => {
                    inner.gone.set(true);
                    SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                }
                _ => {}
            }
            let told = inner.changed.borrow().clone().filter(|_| matches!(m, WM_SIZE | WM_MOVE));
            if let Some(f) = told {
                f();
            }
        }
        if m == WM_MOUSEACTIVATE { LRESULT(MA_NOACTIVATE as isize) } else { DefWindowProcW(h, m, w, l) }
    }
}
