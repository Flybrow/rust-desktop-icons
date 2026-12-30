use std::{fs, path::Path};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub type Line = (f64, isize, String, f64);

pub fn ms(ticks: i64) -> f64 {
    let mut f = 0i64;
    let _ = unsafe { QueryPerformanceFrequency(&mut f) };
    ticks as f64 * 1000. / f as f64
}

pub fn now() -> f64 {
    let mut t = 0i64;
    let _ = unsafe { QueryPerformanceCounter(&mut t) };
    ms(t)
}

pub fn log(data: &Path) -> Vec<Line> {
    if let Some(dir) = std::env::var_os("SHOTS") {
        let _ = fs::copy(data.join("perf.log"), Path::new(&dir).join(format!("perf-{:.0}.log", now())));
    }
    fs::read_to_string(data.join("perf.log"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.split(' ');
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.to_string(), p.next()?.parse().ok()?))
        })
        .collect()
}

pub fn count(lines: &[Line], what: &str, h: Option<isize>, (t0, t1): (f64, f64)) -> usize {
    lines.iter().filter(|l| l.2 == what && h.is_none_or(|h| l.1 == h) && (t0..=t1).contains(&l.0)).count()
}

pub fn sum(lines: &[Line], what: &str, h: Option<isize>, (t0, t1): (f64, f64)) -> f64 {
    lines.iter().filter(|l| l.2 == what && h.is_none_or(|h| l.1 == h) && (t0..=t1).contains(&l.0)).map(|l| l.3).sum()
}
