use super::{
    Config, Fence,
    layouts::{Layout, last, place},
};
use serde::{Deserialize, Serialize};

pub type Rect = [i32; 4];
pub(super) const KEPT: usize = 8;
const MONITORS: usize = 16;
const EDGE: i32 = 50_000;
const DOCK: i32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Adapt {
    Keep,
    Scale,
    #[default]
    Remember,
}

impl Adapt {
    pub const ALL: [Adapt; 3] = [Adapt::Keep, Adapt::Scale, Adapt::Remember];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    pub full: Rect,
    pub work: Rect,
    #[serde(default)]
    pub dpi: u32,
}

impl Screen {
    fn sanitized(self) -> Self {
        let edges = |[l, t, r, b]: Rect| {
            let (l, t) = (l.clamp(-EDGE, EDGE), t.clamp(-EDGE, EDGE));
            [l, t, r.clamp(l, EDGE), b.clamp(t, EDGE)]
        };
        Screen { full: edges(self.full), work: edges(self.work), dpi: self.dpi.min(960) }
    }

    fn px(&self, v: i32, twin: &Screen) -> i32 {
        let dpi = if self.dpi > 0 { self.dpi } else { twin.dpi };
        v * dpi.max(96) as i32 / 96
    }
}

pub(super) fn sanitized(mut screens: Vec<Screen>) -> Vec<Screen> {
    screens.truncate(MONITORS);
    screens.into_iter().map(Screen::sanitized).collect()
}

pub fn same(a: &[Screen], b: &[Screen]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.full == y.full)
}

fn overlap(a: Rect, b: Rect) -> i64 {
    let (w, h) = (a[2].min(b[2]) - a[0].max(b[0]), a[3].min(b[3]) - a[1].max(b[1]));
    if w > 0 && h > 0 { w as i64 * h as i64 } else { 0 }
}

fn center(r: Rect) -> (i64, i64) {
    (((r[0] + r[2]) / 2) as i64, ((r[1] + r[3]) / 2) as i64)
}

fn distance(a: Rect, b: Rect) -> i64 {
    let ((ax, ay), (bx, by)) = (center(a), center(b));
    (ax - bx).pow(2) + (ay - by).pow(2)
}

fn closest(r: Rect, screens: &[Screen]) -> Option<usize> {
    let best = (0..screens.len()).max_by_key(|&i| overlap(r, screens[i].full)).filter(|&i| overlap(r, screens[i].full) > 0);
    best.or_else(|| (0..screens.len()).min_by_key(|&i| distance(r, screens[i].full)))
}

fn counterpart(i: usize, old: &[Screen], now: &[Screen]) -> Option<usize> {
    let primary = |s: &Screen| s.full[0] == 0 && s.full[1] == 0;
    let sure = |o: &Screen| {
        let same = now.iter().position(|s| s.full == o.full);
        same.or_else(|| primary(o).then(|| now.iter().position(primary)).flatten())
    };
    let mut pairs: Vec<Option<usize>> = old.iter().map(sure).collect();
    for k in 0..=i {
        if pairs[k].is_none() {
            let free: Vec<usize> = (0..now.len()).filter(|n| !pairs.contains(&Some(*n))).collect();
            let screens: Vec<Screen> = free.iter().map(|&n| now[n]).collect();
            pairs[k] = closest(old[k].full, &screens).map(|n| free[n]).or_else(|| closest(old[k].full, now));
        }
    }
    pairs[i]
}

fn span(v: i32, len: i32, (a0, a1): (i32, i32), (b0, b1): (i32, i32)) -> (i32, i32) {
    let (wa, wb) = ((a1 - a0).max(1) as i64, (b1 - b0) as i64);
    let size = ((len as i64 * wb / wa) as i32).min(b1 - b0);
    let start = b0 + ((v - a0) as i64 * wb / wa) as i32;
    (start.clamp(b0, (b1 - size).max(b0)), size)
}

fn docked(v: i32, len: i32, (a0, a1, bar_a): (i32, i32, i32), (b0, b1, bar_b): (i32, i32, i32)) -> (i32, i32) {
    let (start, size) = span(v, len, (a0, a1), (b0, b1));
    if v + len <= a1 {
        return (start, size);
    }
    let gap = (a1 - v - bar_a).max(0) as i64 * (b1 - b0) as i64 / (a1 - a0).max(1) as i64;
    let last = (b1 - bar_b).max(b0);
    ((last - gap as i32).clamp(b0, last), size)
}

pub fn scale(f: &Fence, r: Rect, old: &[Screen], now: &[Screen]) -> Rect {
    let Some((a, b)) = closest(f.strip(r, f.bar()), old).and_then(|i| Some((old[i], now[counterpart(i, old, now)?]))) else { return r };
    let bars = (a.px(f.bar(), &b), b.px(f.bar(), &a));
    if a.work == b.work && bars.0 == bars.1 {
        return r;
    }
    let ([x, y, w, h], wa, wb) = (r, a.work, b.work);
    let along = |v, len, i: usize, dock: bool| match dock {
        true => docked(v, len, (wa[i], wa[i + 2], bars.0), (wb[i], wb[i + 2], bars.1)),
        false => span(v, len, (wa[i], wa[i + 2]), (wb[i], wb[i + 2])),
    };
    let ((nx, nw), (ny, nh)) = (along(x, w, 0, f.vertical), along(y, h, 1, f.rolled && !f.vertical));
    [nx, ny, nw, nh]
}

pub fn settle(f: &Fence, r: Rect, old: &[Screen], now: &[Screen]) -> Rect {
    let i = if f.vertical { 0 } else { 1 };
    let Some((a, b)) = closest(f.strip(r, f.bar()), old).and_then(|k| Some((old[k], now.get(k)?))) else { return r };
    let (bar_a, bar_b) = (a.px(f.bar(), b), b.px(f.bar(), &a));
    let gap = a.work[i + 2] - r[i] - bar_a;
    let far = (f.vertical || f.rolled) && r[i] + r[i + 2] > a.work[i + 2];
    let mut out = r;
    if far && (a.work, bar_a) != (b.work, bar_b) && (-bar_a..=a.px(DOCK, b)).contains(&gap) {
        out[i] = (b.work[i + 2] - bar_b - gap.max(0)).max(b.work[i]);
    }
    out
}

fn shown(f: &Fence, now: &[Screen]) -> Option<(Rect, Rect)> {
    let near = &now[closest(f.strip(f.rect(), f.bar()), now)?];
    Some((f.strip(f.rect(), near.px(f.bar(), near)), near.work))
}

fn lost(f: &Fence, now: &[Screen]) -> bool {
    let Some((s, _)) = shown(f, now) else { return false };
    let seen: i64 = now.iter().map(|m| overlap(s, m.work)).sum();
    if f.vertical || f.rolled { seen * 2 < overlap(s, s) } else { seen == 0 }
}

impl Config {
    pub fn stranded(&self, now: &[Screen]) -> bool {
        self.fences.iter().any(|f| lost(f, now))
    }

    pub fn reach(&mut self, now: &[Screen]) {
        for f in self.fences.iter_mut().filter(|f| lost(f, now)) {
            let Some((s, [l, t, r, b])) = shown(f, now) else { continue };
            let (bw, bh) = ((s[2] - s[0]).min(r - l), (s[3] - s[1]).min(b - t));
            let (x, y) = (f.x.clamp(l, (r - bw).max(l)), f.y.clamp(t, (b - bh).max(t)));
            place(f, [x, y, f.w.min(r - l), f.h.min(b - t)]);
        }
    }

    pub fn adapt(&mut self, now: &[Screen]) -> Option<bool> {
        if now.is_empty() || self.screens == now {
            return None;
        }
        let old = std::mem::replace(&mut self.screens, now.to_vec());
        if old.is_empty() || self.screen_adapt == Adapt::Keep {
            return Some(false);
        }
        if same(&old, now) {
            let mut moved = false;
            for f in &mut self.fences {
                let r = settle(f, f.rect(), &old, now);
                moved |= r != f.rect();
                place(f, r);
            }
            return Some(moved);
        }
        let remember = self.screen_adapt == Adapt::Remember;
        let saved = remember.then(|| self.layouts.iter().position(|l| same(&l.screens, now))).flatten().map(|i| self.layouts.remove(i));
        if remember {
            self.layouts.retain(|l| !same(&l.screens, &old));
            self.layouts.push(Layout { screens: old.clone(), ..self.layout() });
            last(&mut self.layouts, KEPT);
        }
        for f in &mut self.fences {
            let known = saved.as_ref().and_then(|l| Some(settle(f, l.rect(f.id)?, &l.screens, now)));
            let r = known.unwrap_or_else(|| scale(f, f.rect(), &old, now));
            place(f, r);
        }
        Some(true)
    }
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
