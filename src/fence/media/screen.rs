use super::{
    super::{fence_of, layout, paint::ground, view},
    page, tab,
};
use crate::{
    app::with,
    domain::{
        anim,
        media::{
            Fill,
            border::{Area, Border},
            fit::{cut, fit, part},
        },
        side::Geo,
    },
    player::{Place, Size, Spot, Stage},
    win::*,
};
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::{HANDLE, HWND};

pub(super) struct Aim {
    spot: Spot,
    surface: Place,
    pane: Place,
    pub area: Area,
}

impl Aim {
    pub fn place(&self, pane: bool) -> Place {
        if pane { self.pane } else { self.surface }
    }
}

fn moved((x0, y0, x1, y1): Area, (dx, dy): (i32, i32)) -> Area {
    (x0 - dx, y0 - dy, x1 - dx, y1 - dy)
}

fn size((x0, y0, x1, y1): Area) -> Size {
    (x1 - x0, y1 - y0)
}

pub(super) fn aim(h: HWND, of: Size) -> Option<Aim> {
    let f = fence_of(h)?;
    let f = f.on_screen().unwrap_or(f);
    let m = f.active().media.as_ref()?;
    let (inside, unroll, glow) = view(h, |v| (v.inside, v.unroll, v.glow))?;
    let (open, now) = layout::sizes(h, &f);
    let (g, off, s) = (layout::geo(h, open), layout::crop(h, open, now), |v| scale(h, v));
    let border = super::border(h, m);
    let fit = fit(m.fill != Fill::Cover && !page(h), of, border.hole(g.body(), s));
    let bar = ground::barred(&f, &g, inside);
    let round = ground::corners(&f, &g, bar).1;
    let radii = match border {
        _ if page(h) => [0; 4],
        Border::None => round.map(s),
        Border::Glass => [s(5); 4],
        _ => [0; 4],
    };
    let (clip, radii) = cut(fit.to, Geo { over: false, ..g }.body(), radii);
    let (to, clip) = (moved(fit.to, off), moved(clip, off));
    let shown = unroll > 0. && !super::super::masked(h);
    let r = window_rect(h);
    let spot = Spot { at: (to.0, to.1), clip, radii, alpha: if shown { anim::opacity(glow) } else { 0 } };
    let surface = Place { crop: fit.crop, size: size(to), at: (0, 0), radii: [0; 4], shown: true };
    let whole = shown && unroll >= 1. && visible(h);
    let pane = Place { crop: part(fit.crop, to, clip), size: size(clip), at: (r.left + clip.0, r.top + clip.1), radii, shown: whole };
    Some(Aim { spot, surface, pane, area: clip })
}

struct Now {
    id: u64,
    size: Size,
    surface: Option<isize>,
    pane: bool,
}

fn now(h: HWND) -> Option<Now> {
    let (id, _) = tab(h)?;
    with(|a| {
        let s = a.shows.get(&id)?;
        let r = s.reel.as_ref().filter(|r| !r.failed())?;
        let surface = r.surface.as_ref().map(|s| s.as_raw_handle() as isize);
        Some(Now { id: r.id, size: r.size.or(s.pic.as_ref().map(|p| p.size))?, surface, pane: r.owner.is_some() })
    })
    .flatten()
    .filter(|n| n.surface.is_some() || n.pane)
}

fn put(id: u64, place: Place) {
    with(|a| a.shows.values_mut().filter_map(|s| s.reel.as_mut()).find(|r| r.id == id).map(|r| r.put(place)));
}

fn hush(h: HWND) {
    let front = tab(h).map(|t| t.0);
    with(|a| {
        let behind = a.shows.iter_mut().filter(|(id, _)| Some(**id) != front).filter_map(|(_, s)| s.reel.as_mut());
        behind.filter(|r| r.owner == Some(h.0 as isize)).for_each(|r| r.put(Place { shown: false, ..r.place }));
    });
}

pub(in crate::fence) fn sync(h: HWND) {
    hush(h);
    let now = now(h);
    let known = view(h, |v| v.stage.as_ref().map(|s| s.0)).flatten();
    if known.is_some() && known != now.as_ref().filter(|n| n.surface.is_some()).map(|n| n.id) {
        let old = view(h, |v| v.stage.take()).flatten();
        drop(old);
    }
    let Some(n) = now else { return };
    let Some(aim) = aim(h, n.size) else { return };
    put(n.id, aim.place(n.pane));
    let Some(surface) = n.surface else { return };
    let mut stage = match view(h, |v| v.stage.take()).flatten() {
        Some(s) => s.1,
        None => match Stage::new(h, HANDLE(surface as _)) {
            Ok(s) => s,
            Err(e) => return crate::report::log(&format!("media: no picture ({e})")),
        },
    };
    stage.place(aim.spot);
    view(h, |v| v.stage = Some((n.id, stage)));
}

pub(super) fn area(h: HWND) -> Option<Area> {
    let (id, _) = tab(h)?;
    let size = with(|a| a.shows.get(&id)?.pic.as_ref().map(|p| p.size)).flatten()?;
    aim(h, size).map(|a| a.area)
}

pub(super) fn pane(h: HWND) -> Option<HWND> {
    let (id, _) = tab(h)?;
    with(|a| a.shows.get(&id)?.reel.as_ref()?.window).flatten().map(|w| HWND(w as _))
}

pub(in crate::fence) fn engine_at(h: HWND, w: HWND) -> bool {
    pane(h) == Some(w)
}

pub fn engine(w: HWND) -> bool {
    with(|a| a.shows.values().filter_map(|s| s.reel.as_ref()).any(|r| r.window == Some(w.0 as isize))) == Some(true)
}

pub(in crate::fence) fn paned(h: HWND) -> bool {
    with(|a| a.shows.values().filter_map(|s| s.reel.as_ref()).any(|r| r.owner == Some(h.0 as isize))) == Some(true)
}
