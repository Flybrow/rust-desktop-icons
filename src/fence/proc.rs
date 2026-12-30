use super::*;

pub unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => return LRESULT(layout::hit(h, lp) as isize),
        WM_MOUSEACTIVATE if media::shy(h) => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEACTIVATE if (lp.0 & 0xFFFF) as u32 == HTCLIENT => {
            press::focused(h, (lp.0 >> 16) as u32 & 0xFFFF == WM_LBUTTONDOWN);
            untie(h);
            owner::settle();
            return LRESULT(MA_ACTIVATE as isize);
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETFOCUS | WM_KILLFOCUS if loose() => {}
        WM_KEYDOWN if note::key(h, wp.0 as u16) => {}
        WM_KEYDOWN if crate::undo::shortcut(wp.0 as u16) => crate::undo::undo(),
        WM_CHAR if note::typed(h, wp) || filter::typed(h, wp) => {}
        WM_SETFOCUS => {
            tie();
            filter::focus(h);
            note::focus(h);
        }
        WM_KILLFOCUS => {
            press::cancel(h);
            note::finish(h);
            filter::left(h);
            select::away(h, HWND(wp.0 as _));
            owner::settle();
        }
        WM_KEYDOWN if crate::undo::step(|| keys::handle(h, wp.0 as u16)) => {}
        WM_SIZE if !layout::sizing(h) => render(h),
        WM_WINDOWPOSCHANGING if !top() && !crate::visibility::peeking() && !media::afloat(h) => keep_bottom(h, lp),
        WM_GETMINMAXINFO => {
            let i = unsafe { &mut *(lp.0 as *mut MINMAXINFO) };
            let (len, bar) = (scale(h, Fence::MIN.0), layout::bar(h));
            i.ptMinTrackSize = if read(h, |f| f.vertical) == Some(true) { POINT { x: bar, y: len } } else { POINT { x: len, y: bar } };
            if let Some((x, y)) = media::floor(h) {
                i.ptMinTrackSize = POINT { x, y };
            }
        }
        WM_WINDOWPOSCHANGED if media::paned(h) => {
            unsafe { DefWindowProcW(h, m, wp, lp) };
            media::sync(h);
        }
        WM_ENTERSIZEMOVE => snap::begin(h),
        WM_EXITSIZEMOVE => crate::undo::step(|| {
            snap::end(h);
            layout::persist(h);
            wallpaper::moved(h);
        }),
        WM_DPICHANGED if view(h, |v| v.drag.is_some()) == Some(true) => crate::layered::popup::follow_dpi(h, lp),
        WM_DPICHANGED => {
            layout::apply(h);
            loader::thumbs(h);
        }
        WM_MOVING => {
            if snap::fixed(h) {
                unsafe { *(lp.0 as *mut RECT) = window_rect(h) };
            } else {
                snap::moving(h, lp);
            }
            return LRESULT(1);
        }
        WM_SIZING => {
            snap::sizing(h, wp, lp);
            return LRESULT(1);
        }
        WM_NCLBUTTONDOWN
            if wp.0 as u32 == HTCAPTION
                && (filter::bar_click(h, xy(lp))
                    || browse::bar_click(h, xy(lp))
                    || media::bar_click(h, xy(lp))
                    || tabs::click(h, xy(lp))) => {}
        WM_NCLBUTTONDOWN => return snap::press(h, xy(lp), || unsafe { DefWindowProcW(h, m, wp, lp) }),
        WM_NCLBUTTONDBLCLK
            if wp.0 as u32 == HTCAPTION
                && (filter::on_loupe(h, xy(lp)) || filter::active(h) || media::on_bar(h, xy(lp)) || media::filled(h)) => {}
        WM_NCLBUTTONDBLCLK if wp.0 as u32 == HTCAPTION && !browse::bar_double(h, xy(lp)) => crate::undo::step(|| peek::toggle(h)),
        WM_NCMOUSEMOVE => {
            track_nc_leave(h);
            peek::enter(h);
            peek::reveal(h, to_client(h, xy(lp)));
            tabs::hover(h, xy(lp));
        }
        WM_NCRBUTTONUP if wp.0 as u32 == HTCAPTION => {
            super::settle_edits();
            peek::keep_open(h, || crate::undo::step(|| menu::context(h, Some(xy(lp)))))
        }
        WM_LBUTTONDBLCLK if crate::undo::step(|| columns::down(h, xy(lp))) => {}
        WM_LBUTTONDBLCLK if note::double(h, xy(lp)) || media::double(h, xy(lp)) => {}
        WM_LBUTTONDBLCLK if !press::double(h, wp.0 & (MK_CONTROL | MK_SHIFT) != 0) => {}
        WM_LBUTTONDBLCLK => items::item_at(h, xy(lp)).iter().for_each(|p| browse::open(h, p, wp.0 & MK_CONTROL != 0)),
        WM_LBUTTONDOWN if media::down(h, xy(lp)) => {}
        WM_LBUTTONDOWN => crate::undo::step(|| {
            if !note::down(h, xy(lp), wp.0 & MK_SHIFT != 0) && !columns::down(h, xy(lp)) {
                select::down(h, xy(lp), wp.0 & MK_CONTROL != 0, wp.0 & MK_SHIFT != 0);
            }
        }),
        WM_LBUTTONUP | WM_CAPTURECHANGED if note::up(h) || media::up(h) => {}
        WM_CAPTURECHANGED if select::drop_gap(h) => {}
        WM_LBUTTONUP | WM_CAPTURECHANGED if !columns::up(h) => crate::undo::step(|| select::up(h, xy(lp))),
        WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT && (note::cursor(h) || columns::cursor(h)) => return LRESULT(1),
        WM_CONTEXTMENU => {
            super::settle_edits();
            if lp.0 != -1 || !crate::undo::step(|| keys::handle(h, windows::Win32::UI::Input::KeyboardAndMouse::VK_APPS.0)) {
                peek::keep_open(h, || crate::undo::step(|| menu::context(h, (lp.0 != -1).then(|| xy(lp)))));
            }
        }
        WM_MOUSEMOVE => {
            track_leave(h);
            tabs::off_bar(h);
            peek::enter(h);
            peek::reveal(h, xy(lp));
            if !note::track(h, xy(lp)) && !media::track(h, Some(xy(lp))) && !columns::track(h, xy(lp)) && !select::track(h, xy(lp)) {
                items::hover(h, items::index_at(h, xy(lp)));
            }
        }
        WM_MOUSELEAVE => {
            media::track(h, None);
            items::hover(h, None);
            peek::check(h);
        }
        WM_NCMOUSELEAVE => peek::check(h),
        WM_MOUSEWHEEL if note::pick_wheel(wheel(wp)) => {}
        WM_MOUSEWHEEL if wp.0 & MK_CONTROL != 0 => {
            let turned = view(h, |v| crate::domain::pick::notches(&mut v.zoom, wheel(wp), 120)).unwrap_or(0);
            if let Some(f) = fence_of(h).filter(|f| turned != 0 && f.zooms()) {
                let px = (0..turned.abs()).fold(f.look.icon, |px, _| icons::step(px, turned > 0));
                crate::undo::step(|| items::set_icon(h, px));
            }
        }
        WM_MOUSEWHEEL if media::wheel(h, wheel(wp)) => {}
        WM_MOUSEWHEEL => {
            let step = wheel_px(wp, metrics(h).0) * if layout::side(h).scrolls_up(note::active(h)) { -1 } else { 1 };
            let moved = view(h, |v| {
                let to = (v.scroll - step).clamp(0, v.max_scroll);
                std::mem::replace(&mut v.scroll, to) != to
            });
            if moved == Some(true) {
                render(h);
            }
        }
        WM_CLOSE => {}
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_CLOSE as usize => {}
        WM_DESTROY => {
            pacer::leave(h);
            target::revoke(h);
            loader::discard(h);
            media::discard(h);
            backdrop::discard(h);
            crate::settings::gone();
        }
        m if (WM_CHANGED..WM_CHANGED + TABS as u32).contains(&m) => {
            let i = (m - WM_CHANGED) as usize;
            let touched = crate::shell::touched_only(lp.0);
            let wait = view(h, |v| {
                if !v.dirty.contains(&i) {
                    v.dirty.push(i);
                }
                v.pace.next(touched, now_ms())
            });
            if let Some(ms) = wait.flatten() {
                unsafe { SetTimer(Some(h), RELOAD, ms, None) };
            }
        }
        loader::WM_LOADED => loader::receive(h, lp),
        media::WM_SHOWN => media::receive(h, lp),
        backdrop::WM_BACK => backdrop::receive(h, lp),
        WM_TIMER if wp.0 == RELOAD => {
            let _ = unsafe { KillTimer(Some(h), RELOAD) };
            view(h, |v| v.pace.fired());
            items::refresh(h);
        }
        WM_TIMER if wp.0 == PEEK => peek::check(h),
        WM_TIMER if wp.0 == peek::REVEAL => peek::armed(h),
        pacer::WM_FRAME => {
            crate::perf::mark("frame", h.0 as isize, 0.);
            slide::tick(h);
            fx::tick(h);
            fade::tick(h);
            media::tick(h);
            anim::tick(h)
        }
        WM_TIMER if wp.0 == PREPARE => paint::prepare(h),
        WM_TIMER if wp.0 == CARET && !note::blink(h) => filter::blink(h),
        WM_TIMER if wp.0 == note::SAVE => note::save(h),
        WM_TIMER if wp.0 == MISSING => loader::retry(h),
        WM_TIMER if wp.0 == media::SLIDE => media::due(h),
        WM_TIMER if wp.0 == media::DECK => media::rest(h),
        WM_TIMER if wp.0 == backdrop::BACK => backdrop::due(h),
        WM_TIMER if wp.0 == fade::MELT => fade::melted(h),
        WM_TIMER if wp.0 == press::RENAME => press::fire(h),
        WM_TIMER if wp.0 == POLL => items::poll(h),
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_KILLFOCUS && !loose() => edit::finish(h, true),
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}
