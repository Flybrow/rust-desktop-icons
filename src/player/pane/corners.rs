use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
};

pub(super) fn clip(h: HWND, (w, height): (i32, i32), radii: [i32; 4]) {
    if radii == [0; 4] {
        unsafe { SetWindowRgn(h, None, true) };
        return;
    }
    let rows = rows(w, height, radii);
    let bounds = RECT { left: 0, top: 0, right: w, bottom: height };
    let head = RGNDATAHEADER {
        dwSize: size_of::<RGNDATAHEADER>() as u32,
        iType: RDH_RECTANGLES,
        nCount: rows.len() as u32,
        nRgnSize: 0,
        rcBound: bounds,
    };
    unsafe {
        let mut data = std::slice::from_raw_parts(&raw const head as *const u8, size_of_val(&head)).to_vec();
        data.extend_from_slice(std::slice::from_raw_parts(rows.as_ptr() as *const u8, size_of_val(&rows[..])));
        SetWindowRgn(h, Some(ExtCreateRegion(None, data.len() as u32, data.as_ptr() as *const RGNDATA)), true);
    }
}

fn inset(r: i32, y: i32) -> i32 {
    let (up, r) = ((r - y).max(0) as f64, r as f64);
    (r - (r * r - up * up).max(0.).sqrt()).ceil() as i32
}

fn rows(w: i32, h: i32, radii: [i32; 4]) -> Vec<RECT> {
    let [tl, tr, br, bl] = radii.map(|r| r.clamp(0, w.min(h).max(0) / 2));
    let mut out: Vec<RECT> = Vec::new();
    for y in 0..h {
        let left = inset(tl, y).max(inset(bl, h - 1 - y));
        let right = w - inset(tr, y).max(inset(br, h - 1 - y));
        match out.last_mut() {
            Some(r) if (r.left, r.right, r.bottom) == (left, right, y) => r.bottom = y + 1,
            _ if left < right => out.push(RECT { left, top: y, right, bottom: y + 1 }),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(w: i32, h: i32, radii: [i32; 4]) -> Vec<(i32, i32, i32, i32)> {
        rows(w, h, radii).iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect()
    }

    fn holds(rows: &[(i32, i32, i32, i32)], x: i32, y: i32) -> bool {
        rows.iter().any(|r| (r.0..r.2).contains(&x) && (r.1..r.3).contains(&y))
    }

    #[test]
    fn a_square_stage_is_one_piece() {
        assert_eq!(seen(40, 30, [0; 4]), [(0, 0, 40, 30)]);
        assert!(seen(0, 0, [8; 4]).is_empty() && seen(-5, 10, [8; 4]).is_empty());
    }

    #[test]
    fn each_corner_has_its_own_radius() {
        let all = seen(60, 40, [12, 0, 8, 0]);
        assert!(!holds(&all, 0, 0) && holds(&all, 59, 0) && !holds(&all, 59, 39) && holds(&all, 0, 39));
        assert!(holds(&all, 0, 12) && holds(&all, 12, 0) && holds(&all, 59, 31) && holds(&all, 51, 39));
    }

    #[test]
    fn no_pixel_sticks_out_of_the_curve() {
        for r in [4, 6, 8, 12, 16] {
            let all = seen(100, 100, [r; 4]);
            let area: i32 = all.iter().map(|r| (r.2 - r.0) * (r.3 - r.1)).sum();
            let curve = 100. * 100. - (4. - std::f64::consts::PI) * (r * r) as f64;
            assert!((curve - area as f64) >= 0. && (curve - area as f64) < 4. * 2. * r as f64, "{r}: {area} of {curve}");
            for (x, y) in (0..r).flat_map(|x| (0..r).map(move |y| (x, y))) {
                let far = (((r - x) * (r - x) + (r - y) * (r - y)) as f64).sqrt();
                assert!(!holds(&all, x, y) || far <= r as f64, "{r}: {x},{y}");
                assert_eq!(holds(&all, x, y), holds(&all, 99 - x, 99 - y), "the corners mirror each other");
            }
        }
    }

    #[test]
    fn a_radius_never_passes_half_the_stage() {
        assert_eq!(seen(20, 10, [500; 4]), seen(20, 10, [5; 4]));
        assert_eq!(seen(20, 10, [-3; 4]), seen(20, 10, [0; 4]));
    }
}
