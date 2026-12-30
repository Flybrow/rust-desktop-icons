use super::Source;
use std::{
    cmp::Ordering,
    hash::{DefaultHasher, Hash, Hasher},
    iter::Peekable,
};

fn number(it: &mut Peekable<impl Iterator<Item = char>>) -> String {
    let mut n = String::new();
    while let Some(c) = it.next_if(char::is_ascii_digit) {
        if c != '0' || !n.is_empty() {
            n.push(c);
        }
    }
    n
}

pub fn natural(a: &str, b: &str) -> Ordering {
    let low = |s: &str| s.chars().flat_map(char::to_lowercase).collect::<Vec<_>>().into_iter().peekable();
    let (mut a, mut b) = (low(a), low(b));
    loop {
        let same = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (n, m) = (number(&mut a), number(&mut b));
                n.len().cmp(&m.len()).then(n.cmp(&m))
            }
            _ => a.next().cmp(&b.next()),
        };
        if same != Ordering::Equal {
            return same;
        }
    }
}

pub fn order(mut all: Vec<Source>, seed: Option<u64>) -> Vec<Source> {
    if let Some(seed) = seed {
        all.sort_by_cached_key(|s| {
            let mut h = DefaultHasher::new();
            (seed, s.key()).hash(&mut h);
            h.finish()
        });
    }
    all
}

pub fn step(all: &[Source], at: &str, index: usize, by: i32) -> Option<usize> {
    let n = all.len() as i64;
    if n == 0 {
        return None;
    }
    let here = all.iter().position(|s| s.name() == at).map(|i| i as i64);
    let to = match here {
        Some(i) => i + by as i64,
        None => (index as i64).min(if by == 0 { n - 1 } else { n }) + (by as i64).min(0),
    };
    Some(to.rem_euclid(n) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<Source> {
        names.iter().map(|n| Source::File(n.into())).collect()
    }

    #[test]
    fn numbers_in_names_are_counted_like_explorer_does() {
        let mut v = ["IMG_10.jpg", "img_2.jpg", "IMG_002b.jpg", "IMG_1.jpg", "Zoo", "a", "IMG_12345678901234567890.jpg"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["a", "IMG_1.jpg", "img_2.jpg", "IMG_002b.jpg", "IMG_10.jpg", "IMG_12345678901234567890.jpg", "Zoo"]);
        assert_eq!(natural("a01", "A1"), Ordering::Equal);
        assert_eq!((natural("a", "a1"), natural("", "")), (Ordering::Less, Ordering::Equal));
    }

    #[test]
    fn a_shuffle_keeps_every_picture_and_the_same_order_all_session() {
        let all = files(&["1", "2", "3", "4", "5", "6", "7", "8"]);
        let (a, b) = (order(all.clone(), Some(7)), order(all.clone(), Some(7)));
        assert_eq!(a, b);
        assert!(a != all && a.len() == 8 && all.iter().all(|s| a.contains(s)));
        assert_ne!(a, order(all.clone(), Some(8)));
        assert_eq!(order(all.clone(), None), all);
    }

    #[test]
    fn the_slides_go_round_in_both_directions() {
        let all = files(&["a", "b", "c"]);
        let to = |at: &str, i: usize, by: i32| step(&all, at, i, by);
        assert_eq!((to("a", 0, 1), to("c", 2, 1), to("a", 0, -1), to("b", 1, 0)), (Some(1), Some(0), Some(2), Some(1)));
        assert_eq!((step(&[], "a", 0, 1), to("b", 0, 7)), (None, Some(2)));
    }

    #[test]
    fn a_picture_that_is_gone_gives_its_place_to_the_next_one() {
        let all = files(&["a", "c", "d"]);
        let to = |i: usize, by: i32| step(&all, "b", i, by);
        assert_eq!((to(1, 0), to(1, 1), to(1, -1)), (Some(1), Some(1), Some(0)), "c took the place of b");
        assert_eq!((to(9, 0), to(9, 1), to(9, -1), to(0, -1)), (Some(2), Some(0), Some(2), Some(2)));
        assert_eq!(step(&all, "", 0, 0), Some(0), "a new zone starts with its first picture");
    }
}
