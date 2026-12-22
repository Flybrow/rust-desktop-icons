pub const WIDTH: i32 = 440;
pub const HEAD: i32 = 56;
pub const TEXT_X: i32 = 72;
pub const PAD: i32 = 24;
pub const BUTTON_H: i32 = 32;
pub const FIELD_H: i32 = 36;
pub const CHIP_H: i32 = 28;
const GAP: i32 = 8;
pub const ROWS: usize = 5;
const MIN_W: i32 = 96;

pub type Rect = (i32, i32, i32, i32);

#[derive(Debug, Default, PartialEq)]
pub struct Block {
    pub line: i32,
    pub heading: Option<i32>,
    pub row: i32,
    pub chips: Vec<Rect>,
    pub rows: usize,
    pub first: usize,
    pub bar: Option<Rect>,
    pub label: Option<i32>,
    pub label_h: i32,
    pub field: Rect,
    pub height: i32,
}

pub fn text_w() -> i32 {
    WIDTH - TEXT_X - PAD
}

pub fn layout(s: impl Fn(i32) -> i32, (text_h, line): (i32, i32), labels: &[i32], room: i32, extra: i32) -> (i32, i32, Vec<Rect>, i32) {
    let (line, fixed) = (line.max(1), s(HEAD) + s(20) + extra + s(BUTTON_H) + s(20));
    let shown = text_h.min(((room - fixed) / line).max(1) * line);
    let top = s(HEAD) + shown.max(s(32)) + s(20);
    let y = top + extra;
    let mut x = s(WIDTH) - s(PAD);
    let mut out: Vec<Rect> = labels
        .iter()
        .rev()
        .map(|w| {
            let w = (w + s(40)).max(s(MIN_W));
            let r = (x - w, y, x, y + s(BUTTON_H));
            x -= w + s(GAP);
            r
        })
        .collect();
    out.reverse();
    (y + s(BUTTON_H) + s(20), shown, out, top)
}

pub fn spot((x, y): (i32, i32), (w, h): (i32, i32), (l, t, r, b): Rect, margin: i32) -> (i32, i32) {
    let top = t + margin;
    (x.clamp(l, (r - w).max(l)), y.clamp(top, (b - margin - h).max(top)))
}

pub fn most(s: impl Fn(i32) -> i32, room: i32) -> usize {
    ((room - s(380)) / s(CHIP_H + GAP)).clamp(2, ROWS as i32) as usize
}

pub fn block(
    s: impl Fn(i32) -> i32,
    line: i32,
    chips: Option<&[i32]>,
    label: Option<i32>,
    (x0, x1): (i32, i32),
    (most, first): (usize, usize),
) -> Block {
    let (mut y, mut b) = (0, Block { line, ..Block::default() });
    if let Some(widths) = chips {
        b.heading = Some(0);
        y = line + s(6);
        b.row = y;
        let (mut x, mut row, h, step) = (x0, 0, s(CHIP_H), s(CHIP_H) + s(GAP));
        for &w in widths {
            let w = w.min(x1 - x0);
            if x > x0 && x + w > x1 {
                (x, row) = (x0, row + 1);
            }
            b.chips.push((x, row, x + w, row));
            x += w + s(GAP);
        }
        b.rows = row as usize + 1;
        b.first = first.min(b.rows.saturating_sub(most));
        let (first, seen) = (b.first as i32, b.rows.min(most) as i32);
        b.chips.iter_mut().for_each(|c| {
            let top = y + (c.1 - first) * step;
            *c = if (first..first + seen).contains(&c.1) { (c.0, top, c.2, top + h) } else { Rect::default() };
        });
        let view = seen * step - s(GAP);
        let thumb = crate::domain::scroll::thumb(view, b.rows as i32 * step - s(GAP), first * step, s(16));
        b.bar = thumb.map(|(at, len)| (x1 + s(8), y + at, x1 + s(12), y + at + len));
        y += view + s(16);
    }
    if let Some(h) = label {
        (b.label, b.label_h) = (Some(y), h);
        y += h + s(6);
    }
    b.field = (x0, y, x1, y + s(FIELD_H));
    b.height = y + s(FIELD_H) + s(4);
    b
}

impl Block {
    pub fn moved(mut self, dy: i32) -> Block {
        let down = |(l, t, r, b): Rect| (l, t + dy, r, b + dy);
        (self.heading, self.label, self.row) = (self.heading.map(|y| y + dy), self.label.map(|y| y + dy), self.row + dy);
        self.chips = self.chips.into_iter().map(|c| if c == Rect::default() { c } else { down(c) }).collect();
        self.bar = self.bar.map(down);
        self.field = down(self.field);
        self
    }
}

pub fn initial(labels: &[String], vk: u16) -> Option<usize> {
    let first = |l: &String| l.chars().next().map(|c| c.to_uppercase().next().unwrap_or(c) as u32);
    let key = char::from_u32(vk as u32).filter(char::is_ascii_alphanumeric)? as u32;
    let hits: Vec<usize> = (0..labels.len()).filter(|&i| first(&labels[i]) == Some(key)).collect();
    (labels.len() > 1 && hits.len() == 1).then(|| hits[0])
}

pub fn hit(buttons: &[(i32, i32, i32, i32)], (x, y): (i32, i32)) -> Option<usize> {
    buttons.iter().position(|&(l, t, r, b)| (l..r).contains(&x) && (t..b).contains(&y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_sit_bottom_right_under_the_text_in_reading_order() {
        let one = |v| v;
        let (h, shown, b, _) = layout(one, (60, 20), &[20, 80], 10_000, 0);
        assert_eq!(shown, 60);
        assert_eq!(
            b,
            [
                (WIDTH - PAD - 120 - GAP - MIN_W, HEAD + 80, WIDTH - PAD - 120 - GAP, HEAD + 112),
                (WIDTH - PAD - 120, HEAD + 80, WIDTH - PAD, HEAD + 112)
            ]
        );
        assert_eq!(h, HEAD + 80 + BUTTON_H + 20, "the window is as tall as its text");
        assert_eq!(layout(one, (10, 10), &[10], 10_000, 0).0, HEAD + 52 + BUTTON_H + 20, "a short text still leaves room for its icon");
        assert_eq!((hit(&b, (WIDTH - PAD - 1, HEAD + 90)), hit(&b, (10, 10))), (Some(1), None));
    }

    #[test]
    fn a_long_message_fits_the_screen_in_whole_lines() {
        let (h, shown, b, _) = layout(|v| v, (40 * 22, 22), &[60], 768 - 40, 0);
        assert!(h <= 768 - 40 && b[0].3 <= h, "the buttons stay on screen ({h} px)");
        assert_eq!(shown % 22, 0, "no line is cut in half");
        let big = |v| v * 3 / 2;
        assert_eq!(layout(big, (66, 22), &[60], 10_000, 0).2[0].0, big(WIDTH) - big(PAD) - big(MIN_W), "every length follows the scale");
    }

    #[test]
    fn a_text_field_sits_between_the_text_and_the_buttons() {
        let (h, _, b, top) = layout(|v| v, (60, 20), &[40, 40], 10_000, 100);
        assert_eq!((top, b[0].1, h), (HEAD + 80, HEAD + 180, HEAD + 180 + BUTTON_H + 20));
        let (h2, shown, ..) = layout(|v| v, (40 * 22, 22), &[60], 768 - 40, 200);
        assert!(h2 <= 768 - 40 && shown % 22 == 0, "the text gives way to the field ({h2} px)");
    }

    #[test]
    fn many_filters_scroll_instead_of_leaving_the_screen() {
        let widths = [130; 60];
        let at = |first| block(|v| v, 20, Some(&widths), Some(20), (0, 250), (3, first));
        let (top, end) = (at(0), at(usize::MAX));
        assert_eq!((top.rows, top.first, end.first, top.height), (60, 0, 57, at(12).height), "one filter per row, three rows shown");
        let seen = |b: &Block| b.chips.iter().filter(|c| **c != Rect::default()).copied().collect::<Vec<_>>();
        assert_eq!(seen(&top), [(0, 26, 130, 54), (0, 62, 130, 90), (0, 98, 130, 126)]);
        assert_eq!((seen(&end), end.chips[59]), (seen(&top), (0, 98, 130, 126)), "the filter just added is in view");
        assert!(top.bar.unwrap().1 == 26 && end.bar.unwrap().3 == 126 && at(0).moved(10).chips[59] == Rect::default());
        assert_eq!(hit(&top.chips, (0, 0)), None);
        assert_eq!((most(|v| v, 700), most(|v| v * 3 / 2, 700), most(|v| v, 2000)), (5, 2, 5));
        assert_eq!(block(|v| v, 20, Some(&[100]), None, (0, 250), (3, 0)).bar, None);
    }

    #[test]
    fn a_message_never_leaves_its_screen_even_taller_than_it() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(spot((500, 300), (440, 200), area, 20), (500, 300));
        assert_eq!(spot((1800, 1000), (440, 200), area, 20), (1480, 820));
        assert_eq!(spot((-50, -50), (440, 4000), area, 20), (0, 20), "its title and close button stay reachable");
        assert_eq!(spot((-900, 300), (440, 200), (-1920, 0, 0, 1040), 20), (-900, 300));
    }

    #[test]
    fn active_filters_wrap_into_rows_above_their_field() {
        let b = block(|v| v, 20, Some(&[100, 100, 100]), Some(20), (0, 250), (5, 0));
        assert_eq!(b.heading, Some(0));
        assert_eq!(b.chips, [(0, 26, 100, 54), (108, 26, 208, 54), (0, 62, 100, 90)], "the third filter starts a new row");
        assert_eq!((b.label, b.field), (Some(106), (0, 132, 250, 132 + FIELD_H)));
        assert_eq!(b.height, 132 + FIELD_H + 4);
        let two = block(|v| v, 20, None, Some(40), (0, 250), (5, 0));
        assert_eq!((two.label, two.label_h, two.field.1), (Some(0), 40, 46), "a hint on two lines pushes the field down");
        let none = block(|v| v, 20, Some(&[]), Some(20), (0, 250), (5, 0));
        assert_eq!((none.chips.len(), none.label), (0, Some(26 + CHIP_H + 16)), "no filter still keeps a row for \"none\"");
        let plain = block(|v| v, 20, None, None, (10, 250), (5, 0));
        assert_eq!((plain.heading, plain.label, plain.field), (None, None, (10, 0, 250, FIELD_H)));
        assert_eq!(block(|v| v, 20, Some(&[900]), None, (0, 250), (5, 0)).chips[0], (0, 26, 250, 54), "a long filter is cut to the width");
        let down = block(|v| v, 20, Some(&[100]), Some(20), (0, 250), (5, 0)).moved(50);
        assert_eq!((down.heading, down.row, down.chips[0].1, down.label, down.field.1), (Some(50), 76, 76, Some(120), 146));
    }

    #[test]
    fn a_button_answers_to_the_first_letter_of_its_own_label() {
        let l = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!((initial(&l(&["Yes", "No"]), b'Y' as u16), initial(&l(&["Yes", "No"]), b'N' as u16)), (Some(0), Some(1)));
        assert_eq!(initial(&l(&["Ndiyo", "Hapana"]), b'N' as u16), Some(0), "Swahili: N is Yes");
        assert_eq!(initial(&l(&["Oui", "Non"]), b'O' as u16), Some(0));
        assert_eq!(initial(&l(&["Да", "Нет"]), b'N' as u16), None, "no Latin letter, no shortcut");
        assert_eq!(initial(&l(&["OK"]), b'O' as u16), None, "a single button only takes Enter");
    }
}
