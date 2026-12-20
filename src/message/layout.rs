pub const WIDTH: i32 = 440;
pub const HEAD: i32 = 56;
pub const TEXT_X: i32 = 72;
pub const PAD: i32 = 24;
pub const BUTTON_H: i32 = 32;
const GAP: i32 = 8;
const MIN_W: i32 = 96;

pub fn text_w() -> i32 {
    WIDTH - TEXT_X - PAD
}

pub fn layout(text_h: i32, labels: &[i32]) -> (i32, Vec<(i32, i32, i32, i32)>) {
    let y = HEAD + text_h.max(32) + 20;
    let widths: Vec<i32> = labels.iter().map(|w| (w + 40).max(MIN_W)).collect();
    let mut x = WIDTH - PAD;
    let mut out: Vec<(i32, i32, i32, i32)> = widths
        .iter()
        .rev()
        .map(|w| {
            let r = (x - w, y, x, y + BUTTON_H);
            x -= w + GAP;
            r
        })
        .collect();
    out.reverse();
    (y + BUTTON_H + 20, out)
}

pub fn hit(buttons: &[(i32, i32, i32, i32)], (x, y): (i32, i32)) -> Option<usize> {
    buttons.iter().position(|&(l, t, r, b)| (l..r).contains(&x) && (t..b).contains(&y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_sit_bottom_right_under_the_text_in_reading_order() {
        let (h, b) = layout(60, &[20, 80]);
        assert_eq!(
            b,
            [
                (WIDTH - PAD - 120 - GAP - MIN_W, HEAD + 80, WIDTH - PAD - 120 - GAP, HEAD + 112),
                (WIDTH - PAD - 120, HEAD + 80, WIDTH - PAD, HEAD + 112)
            ]
        );
        assert_eq!(h, HEAD + 80 + BUTTON_H + 20, "the window is as tall as its text");
        assert_eq!(layout(10, &[10]).0, HEAD + 52 + BUTTON_H + 20, "a short text still leaves room for its icon");
        assert_eq!((hit(&b, (WIDTH - PAD - 1, HEAD + 90)), hit(&b, (10, 10))), (Some(1), None));
    }
}
