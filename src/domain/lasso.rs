use super::screens::Rect;

pub type Point = (i32, i32);

pub const LEAST: i32 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lasso {
    from: Option<Point>,
    to: Option<Point>,
    lost: bool,
}

impl Lasso {
    pub fn taken(self, list: bool, held: bool, at: Point) -> Self {
        let from = self.from.filter(|_| self.to.is_none()).or(Some(at));
        Self { from: from.filter(|_| list && held), ..Self::default() }
    }

    pub fn freed(self, list: bool, held: bool, at: Point) -> Self {
        match (held, list) {
            (true, _) => self,
            (false, true) => Self { to: self.from.map(|_| at), ..self },
            (false, false) => Self::default(),
        }
    }

    pub fn tick(self, held: bool) -> (Self, Option<[Point; 2]>) {
        match (self.from, self.to) {
            (Some(a), Some(b)) => (Self::default(), Some([a, b])),
            (Some(_), None) if held || !self.lost => (Self { lost: !held, ..self }, None),
            _ => (Self::default(), None),
        }
    }

    pub fn idle(self) -> bool {
        self.from.is_none()
    }

    pub fn ended(self) -> bool {
        self.to.is_some()
    }
}

pub fn kept([x, y, w, h]: Rect, [l, t, aw, ah]: Rect) -> Rect {
    let (w, h) = (w.min(aw), h.min(ah));
    [x.clamp(l, l + aw - w), y.clamp(t, t + ah - h), w, h]
}

pub fn zone([a, b]: [Point; 2], area: Rect, least: i32, min: (i32, i32)) -> Option<Rect> {
    let [l, t, w, h] = area;
    let cut = |(x, y): Point| (x.clamp(l, l + w), y.clamp(t, t + h));
    let ((x0, y0), (x1, y1)) = (cut(a), cut(b));
    let (w, h) = ((x1 - x0).abs(), (y1 - y0).abs());
    (w.min(h) >= least).then(|| kept([x0.min(x1), y0.min(y1), w.max(min.0), h.max(min.1)], area))
}

pub fn holding(n: usize, [x, y, w, h]: Rect, (cell, chrome): (i32, i32), least: (i32, i32), area: Rect) -> Rect {
    let (n, cell) = (n as i32, cell.max(1));
    let most = ((area[3] - chrome) / cell).max(1);
    let size = |cols: i32| {
        let rows = ((h - chrome + cell / 2) / cell).max((n + cols - 1) / cols).clamp(1, most);
        ((cols * cell).max(least.0), (chrome + rows * cell).max(least.1))
    };
    let far = |(a, b): &(i32, i32)| (a - w).abs() + (b - h).abs();
    let widest = (area[2] / cell).max(1);
    let (w, h) = (((n + most - 1) / most).clamp(1, widest)..=widest).map(size).min_by_key(far).unwrap_or((w, h));
    kept([x, y, w, h], area)
}

pub fn button([from, to]: [Point; 2], (w, h): (i32, i32), [l, t, aw, ah]: Rect, (under, over): (i32, i32)) -> Point {
    let (below, above) = (to.1 + under, to.1 - over - h);
    let fits = (below + h <= t + ah, above >= t);
    let y = if (to.1 >= from.1 && fits.0) || !fits.1 { below } else { above };
    ((to.0 - w / 2).clamp(l, (l + aw - w).max(l)), y.clamp(t, (t + ah - h).max(t)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Main,
    Others,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pill {
    pub w: i32,
    pub h: i32,
    pub arrow: i32,
    pub rtl: bool,
}

impl Pill {
    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    pub fn side(&self, (x0, x1): (i32, i32)) -> (i32, i32) {
        if self.rtl { (self.w - x1, self.w - x0) } else { (x0, x1) }
    }

    pub fn span(&self, part: Part) -> (i32, i32) {
        let split = self.w - self.arrow;
        self.side(if part == Part::Main { (0, split) } else { (split, self.w) })
    }

    pub fn hit(&self, (x, y): Point) -> Option<Part> {
        let on = |part: &Part| (self.span(*part).0..self.span(*part).1).contains(&x) && (0..self.h).contains(&y);
        [Part::Main, Part::Others].into_iter().find(on)
    }
}

#[cfg(test)]
#[path = "lasso_tests.rs"]
mod tests;
