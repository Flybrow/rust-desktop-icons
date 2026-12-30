pub type Area = (i32, i32, i32, i32);

pub fn overlap(a: Area, b: Area) -> Option<Area> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 < r.2 && r.1 < r.3).then_some(r)
}

pub fn join(a: Area, b: Area) -> Area {
    match (overlap(a, a), overlap(b, b)) {
        (Some(a), Some(b)) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
        (a, b) => a.or(b).unwrap_or_default(),
    }
}

pub fn wider((x0, y0, x1, y1): Area, by: i32) -> Area {
    (x0 - by, y0 - by, x1 + by, y1 + by)
}

pub fn strip(a: Area, b: Area) -> Option<Area> {
    let (a, b) = (overlap(a, a)?, overlap(b, b)?);
    let ends = |p: i32, q: i32| (p.min(q), p.max(q));
    let ((l, l2), (t, t2), (r, r2), (d, d2)) = (ends(a.0, b.0), ends(a.1, b.1), ends(a.2, b.2), ends(a.3, b.3));
    let mut moved = [(l, t, l2, d), (l, t, r, t2), (r, t, r2, d), (l, d, r, d2)].into_iter().filter_map(|m| overlap(m, m));
    let one = moved.next().unwrap_or_default();
    moved.next().is_none().then_some(one)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_that_moves_leaves_one_strip_behind() {
        let a = (0, 0, 300, 100);
        assert_eq!((strip(a, (0, 0, 300, 140)), strip((0, 0, 300, 140), a)), (Some((0, 100, 300, 140)), Some((0, 100, 300, 140))));
        assert_eq!(strip((0, 60, 300, 400), (0, 20, 300, 400)), Some((0, 20, 300, 60)), "a bar at the bottom");
        assert_eq!(strip((0, 0, 40, 200), (0, 0, 90, 200)), Some((40, 0, 90, 200)), "a bar on the left");
        assert_eq!(strip((260, 0, 300, 200), (210, 0, 300, 200)), Some((210, 0, 260, 200)), "a bar on the right");
        assert_eq!(strip(a, a), Some((0, 0, 0, 0)), "nothing moved");
        assert_eq!(strip(a, (0, 0, 280, 140)), None, "two edges: everything is shown again");
        assert_eq!((strip((0, 0, 0, 0), a), strip(a, (0, 0, 300, 0))), (None, None));
    }

    #[test]
    fn areas_join_without_the_empty_ones() {
        assert_eq!(join((0, 0, 300, 34), (0, 100, 300, 140)), (0, 0, 300, 140));
        assert_eq!((join((0, 0, 0, 0), (5, 5, 9, 9)), join((5, 5, 9, 9), (7, 7, 7, 20))), ((5, 5, 9, 9), (5, 5, 9, 9)));
        assert_eq!(join((3, 3, 3, 3), (9, 0, 2, 5)), (0, 0, 0, 0));
        assert_eq!((overlap((0, 0, 9, 9), (4, 5, 20, 7)), overlap((0, 0, 9, 9), (9, 0, 12, 9))), (Some((4, 5, 9, 7)), None));
        assert_eq!(wider((4, 5, 9, 7), 3), (1, 2, 12, 10));
    }
}
