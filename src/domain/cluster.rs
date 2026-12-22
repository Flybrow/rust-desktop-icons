use unicode_segmentation::UnicodeSegmentation;

pub fn of(text: &str) -> Vec<&str> {
    text.graphemes(true).collect()
}

fn single(text: &[char]) -> bool {
    text.iter().all(|c| (*c as u32) < 0x300)
}

pub fn starts(text: &[char]) -> Vec<usize> {
    if single(text) {
        return (0..text.len()).collect();
    }
    let mut at = 0;
    let step = |g: &str| {
        at += g.chars().count();
        at - g.chars().count()
    };
    of(&text.iter().collect::<String>()).into_iter().map(step).collect()
}

pub fn floor(text: &[char], col: usize) -> usize {
    if col >= text.len() || single(text) {
        return col.min(text.len());
    }
    starts(text).into_iter().rfind(|s| *s <= col).unwrap_or(0)
}

pub fn next(text: &[char], col: usize) -> usize {
    starts(text).into_iter().find(|s| *s > col).unwrap_or(text.len())
}

fn pictured(c: char) -> bool {
    matches!(c as u32, 0x200D | 0xFE0F | 0x20E3 | 0x1_F000..=0x1_FAFF | 0xE_0020..=0xE_007F)
}

pub fn erased(text: &[char], col: usize) -> usize {
    let from = floor(text, col.saturating_sub(1));
    if text[from..col].iter().copied().any(pictured) { from } else { col.saturating_sub(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn an_emoji_or_an_accented_letter_is_one_step() {
        let family = chars("a\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}b");
        assert_eq!(starts(&family), [0, 1, 6]);
        assert_eq!((next(&family, 1), floor(&family, 4), floor(&family, 6), next(&family, 6)), (6, 1, 6, 7));
        let accent = chars("e\u{301}t");
        assert_eq!((starts(&accent), next(&accent, 0), floor(&accent, 1)), (vec![0, 2], 2, 0));
        assert_eq!((starts(&chars("abc")), floor(&chars("abc"), 9), next(&chars("abc"), 3)), (vec![0, 1, 2], 3, 3));
        assert!(starts(&[]).is_empty());
    }

    #[test]
    fn backspace_takes_a_whole_emoji_but_only_the_last_mark_of_a_letter() {
        let flag = chars("x\u{1F1EB}\u{1F1F7}");
        assert_eq!(erased(&flag, 3), 1);
        assert_eq!(erased(&chars("\u{1F44D}\u{1F3FD}"), 2), 0, "with its skin tone");
        assert_eq!(erased(&chars("1\u{FE0F}\u{20E3}"), 3), 0);
        assert_eq!(erased(&chars("e\u{301}"), 2), 1);
        assert_eq!((erased(&chars("ab"), 2), erased(&chars("ab"), 0)), (1, 0));
    }
}
