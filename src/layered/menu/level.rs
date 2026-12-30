use super::{
    CLASS, paint,
    place::{beside, fit, root, wide},
};
use crate::{
    layered::{line_width, popup::under},
    win::{Entry, entries, inst, scale, window_rect, work_area_at},
};
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::FW_NORMAL,
    UI::WindowsAndMessaging::*,
};

pub(super) const ROW: i32 = 26;
const TALL: i32 = 48;
const SEP: i32 = 7;
pub(super) const PAD: i32 = 4;

pub(super) fn edges(items: &[Entry]) -> (i32, i32) {
    let any = |f: fn(&Entry) -> bool| items.iter().any(f);
    if any(Entry::tall) {
        (54, 20)
    } else if any(|e| e.glyph.is_some() || e.bitmap.is_some()) {
        (36, 30)
    } else {
        (14, 30)
    }
}

pub(super) struct Level {
    pub win: HWND,
    pub items: Vec<Entry>,
    pub ys: Vec<(i32, i32)>,
    pub hot: Option<usize>,
    pub anchor: Option<usize>,
    pub scroll: i32,
    pub view: i32,
    pub full: i32,
    pub labels: Option<[crate::layered::Labels; 3]>,
    pub home: (i32, i32),
    pub born: Option<f64>,
}

impl Level {
    pub fn rect(&self) -> RECT {
        let r = window_rect(self.win);
        let (x, y) = self.home;
        RECT { left: x, top: y, right: x + r.right - r.left, bottom: y + r.bottom - r.top }
    }
}

pub(super) const FADE: usize = 1;

#[derive(Default)]
pub(super) struct Levels {
    pub levels: Vec<Level>,
    pub rtl: bool,
}

thread_local! {
    pub(super) static LEVELS: RefCell<Levels> = RefCell::new(Levels::default());
}

pub(super) enum Spot {
    Point((i32, i32), bool),
    Under(RECT, bool),
    Beside(usize, usize),
}

pub(super) fn rows(items: &[Entry], s: impl Fn(i32) -> i32) -> Vec<(i32, i32)> {
    let mut y = s(PAD);
    items
        .iter()
        .map(|e| {
            let h = s(match e.sep {
                true => SEP,
                false if e.tall() => TALL,
                false => ROW,
            });
            y += h;
            (y - h, y)
        })
        .collect()
}

pub(super) fn open(owner: HWND, m: HMENU, at: Spot) -> Option<HWND> {
    let items = entries(m);
    if items.is_empty() {
        return None;
    }
    let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    let probe = match at {
        Spot::Point(p, _) => p,
        Spot::Under(r, _) => (r.left, r.top),
        Spot::Beside(l, _) => LEVELS.with_borrow(|s| s.levels.get(l).map(|lv| lv.rect())).map_or((0, 0), |r| (r.right, r.top)),
    };
    let win = unsafe { CreateWindowExW(ex, CLASS, None, WS_POPUP, probe.0, probe.1, 1, 1, Some(owner), None, Some(inst()), None) }.ok()?;
    let s = |v| scale(win, v);
    let fonts = crate::app::with(|a| (a.font(s(13), FW_NORMAL.0), a.font(s(12), FW_NORMAL.0))).unwrap_or_default();
    let long = |f, text: &str| line_width(f, &text.encode_utf16().collect::<Vec<u16>>());
    let widest = items.iter().map(|e| long(fonts.0, &e.text).max(long(fonts.1, &e.note))).max().unwrap_or(0);
    let (ys, (left, right)) = (rows(&items, s), edges(&items));
    let (wanted, full) = ((widest + s(left.max(36) + right + 10)).max(s(180)), ys.last().map_or(0, |y| y.1) + s(PAD));
    let area = work_area_at(probe);
    let (w, h) = (wide(wanted, area), fit(full, area));
    let (x, y) = match at {
        Spot::Point(p, rtl) => root(p, (w, h), area, rtl),
        Spot::Under(r, rtl) => under(r, (w, h), area, rtl, s(PAD)),
        Spot::Beside(l, i) => {
            let (parent, top, rtl) = LEVELS.with_borrow(|s| {
                let lv = &s.levels[l];
                let r = lv.rect();
                (r, r.top + lv.ys[i].0 - lv.scroll, s.rtl)
            });
            beside(parent, top - s(PAD), (w, h), area, (s(4), rtl))
        }
    };
    let _ = unsafe { SetWindowPos(win, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE) };
    let born = crate::app::moves(crate::domain::motions::Motion::Menus).then(crate::win::now_ms);
    let lv = Level { win, items, ys, hot: None, anchor: None, scroll: 0, view: h, full, labels: None, home: (x, y), born };
    LEVELS.with_borrow_mut(|s| s.levels.push(lv));
    paint::render(win);
    let _ = unsafe { ShowWindow(win, SW_SHOWNOACTIVATE) };
    if born.is_some() {
        unsafe { SetTimer(Some(win), FADE, 10, None) };
    }
    Some(win)
}

pub(super) fn close_after(l: usize) {
    let (gone, parent): (Vec<HWND>, Option<HWND>) = LEVELS.with_borrow_mut(|s| {
        let gone: Vec<HWND> = s.levels.drain(l.min(s.levels.len())..).map(|lv| lv.win).collect();
        let parent = l.checked_sub(1).and_then(|p| s.levels.get_mut(p)).filter(|_| !gone.is_empty()).map(|lv| {
            lv.anchor = None;
            lv.win
        });
        (gone, parent)
    });
    for w in &gone {
        let _ = unsafe { DestroyWindow(*w) };
    }
    parent.into_iter().for_each(|w| _ = paint::render(w));
    #[cfg(debug_assertions)]
    if !gone.is_empty() {
        map();
    }
}

pub(super) fn hit((x, y): (i32, i32)) -> Option<(usize, Option<usize>)> {
    LEVELS.with_borrow(|s| {
        s.levels.iter().enumerate().rev().find_map(|(l, lv)| {
            let r = lv.rect();
            let inside = (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y);
            inside.then(|| (l, lv.ys.iter().position(|&(a, b)| (a..b).contains(&(y - r.top + lv.scroll)))))
        })
    })
}

#[cfg(debug_assertions)]
pub(super) fn map() {
    let lines = LEVELS.with_borrow(|s| {
        let mut out = vec![];
        for (l, lv) in s.levels.iter().enumerate() {
            let r = lv.rect();
            let seen = |&(a, b): &(i32, i32)| a >= lv.scroll && b <= lv.scroll + lv.view;
            for (i, (e, &(a, b))) in lv.items.iter().zip(&lv.ys).enumerate().filter(|(_, (e, y))| !e.sep && seen(y)) {
                let (a, b) = (a - lv.scroll, b - lv.scroll);
                let lit = lv.hot == Some(i) || (lv.hot.is_none() && lv.anchor == Some(i));
                let flags = [(e.sub.is_some(), 's'), (e.check, 'c'), (lit, 'h'), (e.glyph.is_none() && e.bitmap.is_some(), 'i')]
                    .map(|(on, c)| if on { c } else { '-' })
                    .iter()
                    .collect::<String>();
                out.push(format!("{l}\t{}\t{}\t{}\t{}\t{flags}\t{}", r.left, r.top + a, r.right, r.top + b, e.text));
            }
        }
        out.join("\n")
    });
    let _ = std::fs::write(crate::store::root().join("menu.items"), lines);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separators_are_thin_rows_and_choices_tall_ones() {
        let e = |sep, note: &str| Entry { text: "a".into(), note: note.into(), sep, ..Entry::default() };
        let heights = |items: &[Entry]| rows(items, |v| v).iter().map(|(a, b)| b - a).collect::<Vec<_>>();
        assert_eq!(
            rows(&[e(false, ""), e(true, ""), e(false, "")], |v| v),
            [(PAD, PAD + ROW), (PAD + ROW, PAD + ROW + SEP), (PAD + ROW + SEP, PAD + 2 * ROW + SEP)]
        );
        assert_eq!(heights(&[e(false, "why"), e(true, ""), e(false, "")]), [TALL, SEP, ROW]);
    }

    #[test]
    fn every_text_of_a_menu_starts_at_the_same_place() {
        let (plain, choice) = (Entry::default(), Entry { note: "why".into(), ..Entry::default() });
        let marked = Entry { glyph: Some('x'), ..Entry::default() };
        let starts = [vec![plain.clone()], vec![plain.clone(), marked], vec![plain, choice]].map(|m| edges(&m).0);
        assert!(starts[0] < starts[1] && starts[1] < starts[2], "{starts:?}");
    }
}
