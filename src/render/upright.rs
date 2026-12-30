type Size = (i32, i32);

pub fn swaps(turn: u16) -> bool {
    (5..=8).contains(&turn)
}

pub fn before(turn: u16, (w, h): Size) -> Size {
    if swaps(turn) { (h, w) } else { (w, h) }
}

pub fn crop(turn: u16, [l, t, r, b]: [f32; 4]) -> [f32; 4] {
    match turn {
        2 => [1. - r, t, 1. - l, b],
        3 => [1. - r, 1. - b, 1. - l, 1. - t],
        4 => [l, 1. - b, r, 1. - t],
        5 => [t, l, b, r],
        6 => [t, 1. - r, b, 1. - l],
        7 => [1. - b, 1. - r, 1. - t, 1. - l],
        8 => [1. - b, l, 1. - t, r],
        _ => [l, t, r, b],
    }
}

pub fn upright(px: Vec<u32>, (w, h): Size, turn: u16) -> Vec<u32> {
    if !(2..=8).contains(&turn) {
        return px;
    }
    let (ow, oh) = before(turn, (w, h));
    let from = |x: i32, y: i32| match turn {
        2 => (w - 1 - x, y),
        3 => (w - 1 - x, h - 1 - y),
        4 => (x, h - 1 - y),
        5 => (y, x),
        6 => (y, h - 1 - x),
        7 => (w - 1 - y, h - 1 - x),
        _ => (w - 1 - y, x),
    };
    let at = |(x, y): (i32, i32)| px[(y * w + x) as usize];
    (0..oh).flat_map(|y| (0..ow).map(move |x| (x, y))).map(|(x, y)| at(from(x, y))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_hold_a_camera_gives_an_upright_photo() {
        let seen = [1, 2, 3, 4, 5, 6];
        for (turn, stored, size) in [
            (1, vec![1, 2, 3, 4, 5, 6], (3, 2)),
            (2, vec![3, 2, 1, 6, 5, 4], (3, 2)),
            (3, vec![6, 5, 4, 3, 2, 1], (3, 2)),
            (4, vec![4, 5, 6, 1, 2, 3], (3, 2)),
            (5, vec![1, 4, 2, 5, 3, 6], (2, 3)),
            (6, vec![3, 6, 2, 5, 1, 4], (2, 3)),
            (7, vec![6, 3, 5, 2, 4, 1], (2, 3)),
            (8, vec![4, 1, 5, 2, 6, 3], (2, 3)),
        ] {
            assert_eq!(before(turn, (3, 2)), size, "{turn}");
            assert_eq!(upright(stored, size, turn), seen, "{turn}");
        }
        assert_eq!(upright(vec![1, 2], (2, 1), 77), [1, 2], "an odd value is no turn");
    }

    #[test]
    fn the_part_that_shows_is_found_in_the_stored_picture() {
        let (w, h) = (8, 4);
        let part = [0.25, 0.5, 0.75, 1.];
        for turn in 0..=8u16 {
            let (sw, sh) = before(turn, (w, h));
            let stored: Vec<u32> = (0..sw * sh).map(|i| i as u32).collect();
            let whole = upright(stored.clone(), (sw, sh), turn);
            let want: Vec<u32> = (2..4).flat_map(|y| (2..6).map(move |x| (y * w + x) as usize)).map(|i| whole[i]).collect();
            let [l, t, r, b] = crop(turn, part);
            let (x0, y0, x1, y1) = ((l * sw as f32) as i32, (t * sh as f32) as i32, (r * sw as f32) as i32, (b * sh as f32) as i32);
            let cut: Vec<u32> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * sw + x) as usize)).map(|i| stored[i]).collect();
            assert_eq!(upright(cut, (x1 - x0, y1 - y0), turn), want, "{turn}");
        }
    }
}
