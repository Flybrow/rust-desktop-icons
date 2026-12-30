use super::now::Now;
use crate::{
    app::App,
    domain::media::{
        border::Area,
        deck::{Deck, Part, clock},
    },
    layered::{Frame, WHITE, glyph as g},
    render::{flat, premul},
};
use windows::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, FW_NORMAL};

const DARK: u32 = 0x20_1A18;

pub(in super::super) fn sign(part: Part, apart: bool, full: bool) -> char {
    match part {
        Part::Pin if apart => g::UNPIN,
        Part::Pin => g::PIN,
        Part::Shut => g::CLOSE,
        _ if full => g::SHRINK,
        _ => g::FULL,
    }
}

fn glyph(part: Part, n: &Now) -> char {
    match part {
        Part::Play if n.playing => g::PAUSE,
        Part::Play => g::PLAY,
        Part::Back => g::CHEVRON_LEFT,
        Part::On => g::CHEVRON_RIGHT,
        Part::Sound if n.muted => g::MUTE,
        Part::Sound if n.volume < 50 => g::SOUND_LOW,
        Part::Sound => g::SOUND,
        _ => sign(part, n.apart, n.full),
    }
}

pub(super) type Mood = (Option<Part>, Option<f64>, Option<String>);

pub(super) fn paint(frame: &mut Frame, a: &mut App, (d, n): (&Deck, &Now), (hot, drag, hint): Mood, s: &dyn Fn(i32) -> i32) {
    let off = |(x0, y0, x1, y1): Area| (x0 - d.bar.0, y0 - d.bar.1, x1 - d.bar.0, y1 - d.bar.1);
    let (all, rows, icons, plain) = ((0, 0, frame.w, frame.h), (0, frame.h), a.icon_font(s(14)), a.font(s(12), FW_NORMAL.0));
    let mut c = frame.canvas();
    c.rrect(all, s(10) as f32, flat(premul(DARK, 214)), rows, false);
    c.rrect(all, s(10) as f32, flat(premul(WHITE, 26)), rows, true);
    if let Some((_, area)) = d.keys.iter().find(|k| hot == Some(k.0)) {
        c.rrect(off(*area), s(6) as f32, flat(premul(WHITE, 34)), rows, false);
    }
    if let Some((x0, y0, x1, y1)) = d.line.map(off) {
        let (y, k) = ((y0 + y1) / 2, if hot == Some(Part::Line) || drag.is_some() { 2 } else { 1 });
        let done = drag.or(n.len.map(|l| n.time / l)).unwrap_or(0.).clamp(0., 1.);
        let (x, t) = (x0 + ((x1 - x0) as f64 * done).round() as i32, s(1) + s(k));
        c.rrect((x0, y - t / 2, x1, y - t / 2 + t), t as f32 / 2., flat(premul(WHITE, 70)), rows, false);
        c.rrect((x0, y - t / 2, x.max(x0 + t), y - t / 2 + t), t as f32 / 2., flat(premul(WHITE, 240)), rows, false);
        if k > 1 {
            c.rrect((x - s(5), y - s(5), x + s(5), y + s(5)), s(5) as f32, flat(premul(WHITE, 255)), rows, false);
        }
    }
    for (part, area) in &d.keys {
        frame.put((icons, &glyph(*part, n).to_string()), off(*area), DT_CENTER | DT_VCENTER | DT_SINGLELINE, (WHITE, (0, 0)));
    }
    let Some(area) = d.clock.map(off) else { return };
    let long = area.2 - area.0 > s(90);
    let text = match (hint, n.len) {
        (Some(t), _) => t,
        (_, Some(l)) => {
            let at = clock(drag.map_or(n.time, |r| r * l));
            if long { format!("{at} / {}", clock(l)) } else { at }
        }
        _ if n.kind.live => a.t(crate::i18n::T::Live).into(),
        _ => String::new(),
    };
    frame.put((plain, &text), area, DT_LEFT | DT_VCENTER | DT_SINGLELINE, (WHITE, (0, 0)));
}
