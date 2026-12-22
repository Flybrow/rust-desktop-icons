use super::{Editor, Pos, class};
use crate::domain::{bidi, cluster};

fn classes(text: &[char]) -> Vec<u8> {
    let starts = cluster::starts(text);
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    starts.iter().zip(ends).flat_map(|(&a, z)| std::iter::repeat_n(class(text[a]), z - a)).collect()
}

impl Editor {
    pub fn select_all(&mut self) {
        let end = self.end();
        self.go(Pos::default(), false);
        self.go(end, true);
    }

    pub fn word(&mut self, p: Pos) {
        let of = classes(&self.line(p).text);
        let at = if p.col < of.len() { p.col } else { p.col.saturating_sub(1) };
        let Some(&k) = of.get(at) else { return self.go(p, false) };
        let start = (0..=at).rev().take_while(|&i| of[i] == k).last().unwrap_or(at);
        let end = (at..of.len()).take_while(|&i| of[i] == k).last().map_or(at, |i| i + 1);
        self.go(Pos { col: start, ..p }, false);
        self.go(Pos { col: end, ..p }, true);
    }

    pub(super) fn word_right(&self, p: Pos) -> Pos {
        let t = classes(&self.line(p).text);
        if p.col >= t.len() {
            return self.next(p);
        }
        let k = t[p.col];
        let mut col = (p.col..t.len()).find(|&i| t[i] != k).unwrap_or(t.len());
        col = (col..t.len()).find(|&i| t[i] != 0).unwrap_or(t.len());
        Pos { col, ..p }
    }

    pub(super) fn word_left(&self, p: Pos) -> Pos {
        let t = classes(&self.line(p).text);
        if p.col == 0 {
            return self.prev(p);
        }
        let mut col = (0..p.col).rev().find(|&i| t[i] != 0).map_or(0, |i| i + 1);
        if col > 0 {
            let k = t[col - 1];
            col = (0..col).rev().find(|&i| t[i] != k).map_or(0, |i| i + 1);
        }
        Pos { col, ..p }
    }

    pub(super) fn next(&self, p: Pos) -> Pos {
        match p {
            _ if p.col < self.line(p).len() => Pos { col: cluster::next(&self.line(p).text, p.col), ..p },
            _ if p.line + 1 < self.doc.lines.len() => Pos { line: p.line + 1, col: 0 },
            _ => p,
        }
    }

    fn prev(&self, p: Pos) -> Pos {
        match p {
            _ if p.col > 0 => Pos { col: cluster::floor(&self.line(p).text, p.col - 1), ..p },
            _ if p.line > 0 => Pos { line: p.line - 1, col: self.doc.lines[p.line - 1].len() },
            _ => p,
        }
    }

    pub fn arrow(&mut self, right: bool, word: bool, extend: bool) {
        self.step(right != bidi::rtl(&self.line(self.caret).text), word, extend);
    }

    pub fn step(&mut self, right: bool, word: bool, extend: bool) {
        if self.selecting() && !extend {
            let (a, b) = self.range();
            return self.go(if right { b } else { a }, false);
        }
        let p = match (right, word) {
            (true, true) => self.word_right(self.caret),
            (true, false) => self.next(self.caret),
            (false, true) => self.word_left(self.caret),
            (false, false) => self.prev(self.caret),
        };
        self.go(p, extend);
    }
}
