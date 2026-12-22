use unicode_bidi::{BidiInfo, Level};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    pub cells: Vec<(i32, i32)>,
    pub odd: Vec<bool>,
}

fn strong(c: char) -> bool {
    matches!(
        c as u32,
        0x0590..=0x08FF | 0x200F | 0x202B | 0x202E | 0x2067 | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFE | 0x1_0800..=0x1_0FFF | 0x1_E800..=0x1_EFFF
    )
}

pub fn levels(text: &[char]) -> Option<(bool, Vec<Level>)> {
    if !text.iter().copied().any(strong) {
        return None;
    }
    let s: String = text.iter().collect();
    let info = BidiInfo::new(&s, None);
    let rtl = info.paragraphs.first().is_some_and(|p| p.level.is_rtl());
    Some((rtl, s.char_indices().map(|(i, _)| info.levels[i]).collect()))
}

pub fn mixed(text: &[u16]) -> bool {
    char::decode_utf16(text.iter().copied()).flatten().any(strong)
}

pub fn rtl(text: &[char]) -> bool {
    levels(text).is_some_and(|l| l.0)
}

impl Order {
    pub fn new(adv: &[i32], text: &[char], rtl: bool, levels: &[Level]) -> Order {
        let mut levels = levels.to_vec();
        let blank = text.iter().rev().take_while(|c| c.is_whitespace()).count();
        let base = if rtl { Level::rtl() } else { Level::ltr() };
        levels[text.len() - blank..].fill(base);
        let (mut cells, mut x) = (vec![(0, 0); text.len()], 0);
        for i in BidiInfo::reorder_visual(&levels) {
            let w = (adv[i + 1] - adv[i]).max(0);
            cells[i] = (x, x + w);
            x += w;
        }
        Order { cells, odd: levels.iter().map(Level::is_rtl).collect() }
    }

    pub fn carets(&self) -> Vec<i32> {
        let lead = |i: usize| if self.odd[i] { self.cells[i].1 } else { self.cells[i].0 };
        let trail = |i: usize| if self.odd[i] { self.cells[i].0 } else { self.cells[i].1 };
        let n = self.cells.len();
        (0..n).map(lead).chain([n.checked_sub(1).map_or(0, trail)]).collect()
    }

    pub fn pieces(&self, a: usize, z: usize) -> Vec<(usize, usize, i32, bool)> {
        let mut out: Vec<(usize, usize, i32, bool)> = vec![];
        for i in a..z {
            let (odd, (x0, x1)) = (self.odd[i], self.cells[i]);
            let joins = |p: &(usize, usize, i32, bool)| p.3 == odd && if odd { x1 == p.2 } else { self.cells[i - 1].1 == x0 };
            match out.last_mut().filter(|p| joins(p)) {
                Some(p) => (p.1, p.2) = (i + 1, p.2.min(x0)),
                None => out.push((i, i + 1, x0, odd)),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALAM: &str = "\u{633}\u{644}\u{627}\u{645}";

    fn order(s: &str) -> (bool, Order) {
        let text: Vec<char> = s.chars().collect();
        let (rtl, l) = levels(&text).unwrap();
        let adv: Vec<i32> = (0..=text.len() as i32).map(|i| i * 10).collect();
        (rtl, Order::new(&adv, &text, rtl, &l))
    }

    #[test]
    fn an_arabic_word_runs_from_the_right() {
        let (rtl, o) = order(SALAM);
        assert!(rtl);
        assert_eq!(o.carets(), [40, 30, 20, 10, 0]);
        assert_eq!(o.pieces(0, 4), [(0, 4, 0, true)]);
        assert_eq!(levels(&"latin 12".chars().collect::<Vec<_>>()), None);
    }

    #[test]
    fn a_number_inside_arabic_and_arabic_inside_latin_keep_their_own_direction() {
        let (rtl, o) = order(&format!("{SALAM} 12"));
        assert_eq!((rtl, o.pieces(0, 7)), (true, vec![(0, 5, 20, true), (5, 7, 0, false)]));
        assert_eq!(o.carets(), [70, 60, 50, 40, 30, 0, 10, 20]);
        let (rtl, o) = order(&format!("ab {SALAM} cd"));
        assert_eq!((rtl, o.pieces(0, 10)), (false, vec![(0, 3, 0, false), (3, 7, 30, true), (7, 10, 70, false)]));
        let (_, o) = order(&format!("{SALAM} "));
        assert_eq!(o.cells[4], (0, 10), "a last space ends the line on the left");
    }
}
