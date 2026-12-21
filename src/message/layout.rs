pub const WIDTH: i32 = 440;
pub const HEAD: i32 = 56;
pub const TEXT_X: i32 = 72;
pub const PAD: i32 = 24;
pub const BUTTON_H: i32 = 32;
const GAP: i32 = 8;
const MIN_W: i32 = 96;

type Rect = (i32, i32, i32, i32);

pub fn text_w() -> i32 {
    WIDTH - TEXT_X - PAD
}

pub fn layout(s: impl Fn(i32) -> i32, (text_h, line): (i32, i32), labels: &[i32], room: i32) -> (i32, i32, Vec<Rect>) {
    let (line, fixed) = (line.max(1), s(HEAD) + s(20) + s(BUTTON_H) + s(20));
    let shown = text_h.min(((room - fixed) / line).max(1) * line);
    let y = s(HEAD) + shown.max(s(32)) + s(20);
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
    (y + s(BUTTON_H) + s(20), shown, out)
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
        let (h, shown, b) = layout(one, (60, 20), &[20, 80], 10_000);
        assert_eq!(shown, 60);
        assert_eq!(
            b,
            [
                (WIDTH - PAD - 120 - GAP - MIN_W, HEAD + 80, WIDTH - PAD - 120 - GAP, HEAD + 112),
                (WIDTH - PAD - 120, HEAD + 80, WIDTH - PAD, HEAD + 112)
            ]
        );
        assert_eq!(h, HEAD + 80 + BUTTON_H + 20, "the window is as tall as its text");
        assert_eq!(layout(one, (10, 10), &[10], 10_000).0, HEAD + 52 + BUTTON_H + 20, "a short text still leaves room for its icon");
        assert_eq!((hit(&b, (WIDTH - PAD - 1, HEAD + 90)), hit(&b, (10, 10))), (Some(1), None));
    }

    #[test]
    fn a_long_message_fits_the_screen_in_whole_lines() {
        let (h, shown, b) = layout(|v| v, (40 * 22, 22), &[60], 768 - 40);
        assert!(h <= 768 - 40 && b[0].3 <= h, "the buttons stay on screen ({h} px)");
        assert_eq!(shown % 22, 0, "no line is cut in half");
        let big = |v| v * 3 / 2;
        assert_eq!(layout(big, (66, 22), &[60], 10_000).2[0].0, big(WIDTH) - big(PAD) - big(MIN_W), "every length follows the scale");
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
