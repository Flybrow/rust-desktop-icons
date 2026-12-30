use super::border::Area;

pub fn within((x0, y0, x1, y1): Area, (x, y): (i32, i32)) -> bool {
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

pub fn arrows((x0, y0, x1, y1): Area, s: impl Fn(i32) -> i32) -> Option<[Area; 2]> {
    let (d, m) = (s(30), s(8));
    if x1 - x0 < 3 * d + 2 * m || y1 - y0 < d + 2 * m {
        return None;
    }
    let y = (y0 + y1 - d) / 2;
    Some([(x0 + m, y, x0 + m + d, y + d), (x1 - m - d, y, x1 - m, y + d)])
}

pub fn corner((x0, y0, x1, y1): Area, s: impl Fn(i32) -> i32) -> Option<Area> {
    let (d, m) = (s(26), s(8));
    (x1 - x0 >= 2 * (d + m) && y1 - y0 >= d + 2 * m).then_some((x1 - m - d, y0 + m, x1 - m, y0 + m + d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_arrows_stay_inside_the_picture_and_never_touch() {
        let area = (10, 40, 210, 180);
        let [a, b] = arrows(area, |v| v).unwrap();
        assert_eq!((a, b), ((18, 95, 48, 125), (172, 95, 202, 125)));
        assert!(within(a, (18, 95)) && !within(a, (48, 110)) && within(b, (201, 124)));
        assert!(arrows((0, 0, 105, 200), |v| v).is_none() && arrows((0, 0, 300, 40), |v| v).is_none(), "a tiny photo keeps no button");
        assert_eq!(corner(area, |v| v), Some((176, 48, 202, 74)));
        assert!(corner((0, 0, 60, 100), |v| v).is_none());
    }
}
