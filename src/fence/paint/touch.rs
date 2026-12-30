use super::super::{anim, fade, fence_of, layout, slide, view};
use super::{draw_fence, render, store};
use crate::{
    domain::part::{Area, join, overlap},
    layered::Frame,
    win::window_rect,
};
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;

pub(super) type Kept<'a> = Option<(Frame, &'a Due)>;

#[derive(Default)]
pub struct Due {
    pub bar: bool,
    pub items: Vec<PathBuf>,
}

impl Due {
    pub(in crate::fence) fn none(&self) -> bool {
        !self.bar && self.items.is_empty()
    }

    fn add(&mut self, more: Due) {
        self.bar |= more.bar;
        self.items.extend(more.items);
    }

    pub(super) fn area<'a>(&self, bar: Area, cells: impl Iterator<Item = (&'a PathBuf, Area)>) -> Area {
        let icons = cells.filter(|(p, _)| self.items.contains(p)).map(|(_, a)| a);
        let all = icons.chain(self.bar.then_some(bar)).reduce(join).unwrap_or_default();
        if overlap(all, bar).is_some() { join(all, bar) } else { all }
    }
}

pub(in crate::fence) fn touch(h: HWND, due: Due) {
    if anim::animating(h) {
        return view(h, |v| v.due.add(due)).unwrap_or_default();
    }
    if crate::perf::span("touch", h.0 as isize, || again(h, &due)).is_none() {
        render(h);
    }
}

fn again(h: HWND, due: &Due) -> Option<()> {
    let (f, r, (dx, dy)) = (fence_of(h)?, window_rect(h), layout::shift(h));
    let size = (r.right - r.left, r.bottom - r.top);
    let kept = view(h, |v| v.frame.take_if(|fr| (fr.w, fr.h) == size && v.unroll == 1.)).flatten()?;
    if fade::running(h) || slide::active(h) {
        return None;
    }
    let sizes = (size, layout::open_size(h, &f));
    let (mut frame, alpha) = draw_fence(h, &f, sizes, (false, (r.left - dx, r.top - dy)), Some((kept, due)))?;
    let area = frame.redrawn();
    frame.present_in(h, None, Some(area), alpha);
    store(h, Some(frame));
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{super::super::read, *};
    use crate::{
        app::{self, Item, with},
        domain::{Config, Fence, Look, Tab, columns::Mode, part::wider, privacy::Privacy, privacy::Reveal, side::Side},
        shell::thumb::Thumb,
    };
    use std::{collections::HashSet, sync::Arc};

    fn item(i: usize) -> Item {
        let px = (0..48 * 48).map(|p| 0xFF00_0000 | (p * 97 + i * 4099) as u32 & 0xFF_FFFF).collect();
        Item {
            path: PathBuf::from(format!(r"C:\shown\{i}.png")),
            name: format!("Picture {i} of a day").encode_utf16().collect(),
            icon: 0,
            thumb: Some(Arc::new(Thumb { w: 48, h: 48, px, stamp: (0, 0, 0) })),
            info: None,
        }
    }

    fn redrawn(n: isize, name: &str, (f, side): (Fence, Side), privacy: Privacy) {
        const SIZE: (i32, i32) = (380, 300);
        let h = HWND((0x7ffe_f000 + n) as _);
        app::fake(Config { fences: vec![f], privacy, ..Config::default() });
        app::fake_view(h);
        view(h, |v| {
            v.items = (0..14).map(item).collect();
            (v.side, v.inside, v.reveal, v.scroll, v.hover) = (side, true, true, 37, Some(1));
            v.selected = HashSet::from([item(4).path]);
        });
        let draw = |kept: Kept| draw_fence(h, &fence_of(h).unwrap(), (SIZE, SIZE), (false, (0, 0)), kept).map(|(f, _)| f);
        let first = |bar: bool, items: &[usize]| {
            let due = Due { bar, items: items.iter().map(|i| item(*i).path).collect() };
            (draw(None).unwrap(), due)
        };
        let check = |what: &str, (mut kept, due): (Frame, Due), change: &dyn Fn()| {
            let before = kept.canvas.px().to_vec();
            kept.compact();
            change();
            let mut part = draw(Some((kept, &due))).unwrap_or_else(|| panic!("{name}, {what}: drawn whole"));
            let mut whole = draw(None).unwrap();
            assert!(before != whole.canvas.px(), "{name}, {what}: something moved");
            assert!(part.canvas.px() == whole.canvas.px(), "{name}, {what}: not the same picture");
        };
        let hidden = read(h, |f| !f.look.labels) == Some(true);
        check("another icon pointed at", first(hidden, &[1, 7]), &|| _ = view(h, |v| v.hover = Some(7)));
        check("two icons selected", first(false, &[4, 2, 6]), &|| {
            view(h, |v| v.selected = HashSet::from([item(2).path, item(6).path]));
        });
        view(h, |v| v.hover = None);
        check("another tab", first(true, &[]), &|| _ = with(|a| a.cfg.fences[0].tab = 1));
    }

    #[test]
    fn a_part_drawn_again_makes_the_picture_a_whole_drawing_makes() {
        let fence = |look: Look, view: Option<Mode>, vertical: bool| {
            let mut f = Fence::new(1, "First", (60, 80, 380, 300), Look { auto_height: false, ..look });
            (f.vertical, f.tabs[0].view) = (vertical, view);
            _ = f.add_tab(Tab { id: 2, title: "Second".into(), view, ..Tab::default() });
            f.tab = 0;
            f
        };
        let (plain, glass) = (Look::default(), Look { glass: true, ..Look::default() });
        let open = Privacy::default();
        let cases = [
            ("icons", fence(plain.clone(), None, false), Side::Top, open),
            ("bar below", fence(plain.clone(), None, false), Side::Bottom, open),
            ("bar on the left", fence(plain.clone(), None, true), Side::Left, open),
            ("glass, bar on the right", fence(glass.clone(), None, true), Side::Right, open),
            ("glass", fence(glass, None, false), Side::Top, open),
            ("no names", fence(Look { labels: false, ..plain.clone() }, None, false), Side::Top, open),
            ("no title area", fence(Look { borderless: true, ..plain.clone() }, None, false), Side::Top, open),
            ("list", fence(plain.clone(), Some(Mode::List), false), Side::Top, open),
            ("details", fence(plain.clone(), Some(Mode::Details), false), Side::Top, open),
            ("private", fence(plain, None, false), Side::Top, Privacy { on: true, icons: false, reveal: Reveal::Never, ..open }),
        ];
        for (n, (name, f, side, privacy)) in cases.into_iter().enumerate() {
            redrawn(n as isize * 16, name, (f, side), privacy);
        }
    }

    #[test]
    fn only_what_moved_is_drawn_again() {
        let (bar, a, b, c) = ((0, 0, 300, 34), PathBuf::from("a"), PathBuf::from("b"), PathBuf::from("c"));
        let cells = [(&a, (0, 40, 100, 140)), (&b, (100, 40, 200, 140)), (&c, (0, 140, 100, 240))];
        let area = |bar_too: bool, items: &[&PathBuf]| {
            Due { bar: bar_too, items: items.iter().map(|p| p.to_path_buf()).collect() }.area(bar, cells.into_iter())
        };
        assert_eq!((area(true, &[]), area(false, &[&b])), (bar, (100, 40, 200, 140)));
        assert_eq!(area(false, &[&a, &c]), (0, 40, 100, 240), "an icon left and the one entered");
        assert_eq!(area(true, &[&b]), (0, 0, 300, 140));
        assert_eq!(area(false, &[&PathBuf::from("gone")]), (0, 0, 0, 0), "nothing to draw");
        let near = Due { bar: false, items: vec![b.clone()] }.area(bar, [(&b, wider((100, 40, 200, 140), 10))].into_iter());
        assert_eq!(near, (0, 0, 300, 150), "the bar is drawn whole or not at all");
    }
}
