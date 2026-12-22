use super::{Block, Doc, Line, MAX, Style};
use crate::domain::cluster;
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

const HISTORY: usize = 200;
type Snap = (String, Pos, Pos);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Run {
    Type,
    Back,
    Delete,
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub doc: Doc,
    pub caret: Pos,
    pub anchor: Pos,
    pub pending: Option<Style>,
    history: Vec<Snap>,
    future: Vec<Snap>,
    run: Option<Run>,
}

pub(super) fn class(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() {
        1
    } else {
        2
    }
}

impl Editor {
    pub fn new(doc: Doc) -> Self {
        let mut e =
            Editor { doc, caret: Pos::default(), anchor: Pos::default(), pending: None, history: vec![], future: vec![], run: None };
        e.go(e.end(), false);
        e
    }

    pub fn end(&self) -> Pos {
        let line = self.doc.lines.len() - 1;
        Pos { line, col: self.doc.lines[line].len() }
    }

    fn line(&self, p: Pos) -> &Line {
        &self.doc.lines[p.line]
    }

    pub fn range(&self) -> (Pos, Pos) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selecting(&self) -> bool {
        self.caret != self.anchor
    }

    fn parts(&self, (a, b): (Pos, Pos)) -> Vec<(usize, Range<usize>)> {
        let to = |i: usize| if i == b.line { b.col } else { self.doc.lines[i].len() };
        (a.line..=b.line).map(|i| (i, if i == a.line { a.col } else { 0 }..to(i))).collect()
    }

    pub fn go(&mut self, p: Pos, extend: bool) {
        let line = p.line.min(self.doc.lines.len() - 1);
        self.caret = Pos { line, col: cluster::floor(&self.doc.lines[line].text, p.col) };
        if !extend {
            self.anchor = self.caret;
        }
        (self.pending, self.run) = (None, None);
    }

    fn apply(&mut self, run: Option<Run>, f: impl FnOnce(&mut Self)) -> bool {
        self.attempt(run, f) == Some(true)
    }

    fn attempt(&mut self, run: Option<Run>, f: impl FnOnce(&mut Self)) -> Option<bool> {
        let (text, kept) = (self.doc.text(), (self.doc.clone(), self.caret, self.anchor, self.pending));
        f(self);
        if self.doc == kept.0 {
            return Some(false);
        }
        let grown = self.doc.text().chars().count();
        if grown > MAX && grown > text.chars().count() {
            (self.doc, self.caret, self.anchor, self.pending) = kept;
            return None;
        }
        if run.is_none() || run != self.run {
            self.history.push((text, kept.1, kept.2));
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
        }
        (self.run, self.future) = (run, vec![]);
        Some(true)
    }

    fn restore(&mut self, from_undo: bool) -> bool {
        let (from, to) = if from_undo { (&mut self.history, &mut self.future) } else { (&mut self.future, &mut self.history) };
        let Some((text, caret, anchor)) = from.pop() else { return false };
        to.push((self.doc.text(), self.caret, self.anchor));
        self.doc = Doc::parse(&text);
        (self.caret, self.anchor, self.pending, self.run) = (caret, anchor, None, None);
        true
    }

    pub fn undo(&mut self) -> bool {
        self.restore(true)
    }

    pub fn redo(&mut self) -> bool {
        self.restore(false)
    }

    fn remove(&mut self, a: Pos, b: Pos) {
        if a.line == b.line {
            let l = &mut self.doc.lines[a.line];
            l.text.drain(a.col..b.col);
            l.styles.drain(a.col..b.col);
        } else {
            let tail = self.doc.lines[b.line].clone();
            let l = &mut self.doc.lines[a.line];
            l.text.truncate(a.col);
            l.styles.truncate(a.col);
            l.text.extend(&tail.text[b.col..]);
            l.styles.extend(&tail.styles[b.col..]);
            self.doc.lines.drain(a.line + 1..=b.line);
        }
        (self.caret, self.anchor) = (a, a);
    }

    fn clear(&mut self) -> bool {
        let (a, b) = self.range();
        self.remove(a, b);
        a != b
    }

    pub fn style(&self) -> Style {
        if let Some(s) = self.pending {
            return s;
        }
        let p = if self.selecting() { Pos { col: self.range().0.col + 1, ..self.range().0 } } else { self.caret };
        let l = self.line(p);
        l.styles.get(p.col.saturating_sub(1).min(l.len().saturating_sub(1))).copied().unwrap_or_default()
    }

    pub fn block(&self) -> Block {
        self.line(self.caret).block
    }

    fn split(&mut self) {
        let p = self.caret;
        let l = &mut self.doc.lines[p.line];
        let block = if l.block.listed() { l.block.kind() } else { Block::Text };
        if p.col == 0 && !l.is_empty() {
            self.doc.lines.insert(p.line, Line { block, text: vec![], styles: vec![] });
        } else {
            let (text, styles) = (l.text.split_off(p.col), l.styles.split_off(p.col));
            self.doc.lines.insert(p.line + 1, Line { block, text, styles });
        }
        self.caret = Pos { line: p.line + 1, col: 0 };
    }

    pub fn insert(&mut self, s: &str) -> bool {
        let text = super::lines(s);
        let typing = text.chars().count() == 1 && text != " " && text != "\n" && !self.selecting();
        let done = self.attempt(typing.then_some(Run::Type), |e| {
            let st = e.style();
            e.clear();
            for (i, part) in text.split('\n').enumerate() {
                if i > 0 {
                    e.split();
                }
                let p = e.caret;
                let l = &mut e.doc.lines[p.line];
                let n = part.chars().count();
                l.text.splice(p.col..p.col, part.chars());
                l.styles.splice(p.col..p.col, std::iter::repeat_n(st, n));
                e.caret.col += n;
            }
            (e.anchor, e.pending) = (e.caret, None);
        });
        done.is_some_and(|changed| changed || !text.is_empty())
    }

    pub fn enter(&mut self) -> bool {
        self.apply(None, |e| {
            e.clear();
            let l = &mut e.doc.lines[e.caret.line];
            if l.block.listed() && l.is_empty() {
                l.block = Block::Text;
                return;
            }
            e.split();
            e.anchor = e.caret;
        })
    }

    fn join(&mut self, line: usize) {
        let next = self.doc.lines.remove(line + 1);
        let l = &mut self.doc.lines[line];
        let at = Pos { line, col: l.len() };
        l.text.extend(next.text);
        l.styles.extend(next.styles);
        (self.caret, self.anchor) = (at, at);
    }

    pub fn cut(&mut self) -> bool {
        self.apply(None, |e| {
            e.clear();
        })
    }

    pub fn backspace(&mut self, word: bool) -> bool {
        let run = (!word && !self.selecting()).then_some(Run::Back);
        self.apply(run, |e| {
            let p = e.caret;
            if e.clear() {
                return;
            }
            if p.col > 0 {
                e.remove(if word { e.word_left(p) } else { Pos { col: cluster::erased(&e.line(p).text, p.col), ..p } }, p);
            } else if e.line(p).block != Block::Text {
                e.doc.lines[p.line].block = Block::Text;
            } else if p.line > 0 {
                e.join(p.line - 1);
            }
        })
    }

    pub fn delete(&mut self, word: bool) -> bool {
        let run = (!word && !self.selecting()).then_some(Run::Delete);
        self.apply(run, |e| {
            let p = e.caret;
            if e.clear() {
                return;
            }
            if p.col < e.line(p).len() {
                e.remove(p, if word { e.word_right(p) } else { e.next(p) });
            } else if p.line + 1 < e.doc.lines.len() {
                e.join(p.line);
            }
        })
    }

    pub fn selected(&self) -> String {
        let lines = self.parts(self.range()).into_iter().map(|(i, r)| self.doc.lines[i].text[r].iter().collect::<String>());
        lines.collect::<Vec<_>>().join("\r\n")
    }
}

mod format;
pub use format::Flag;
mod moves;
#[cfg(test)]
mod tests;
