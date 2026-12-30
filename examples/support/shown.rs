use super::perf::ms;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HMODULE, POINT, RECT},
        Graphics::{Direct3D::D3D_DRIVER_TYPE_UNKNOWN, Direct3D11::*, Dxgi::*, Gdi::*},
    },
    core::{Interface, Result},
};

const ROLL_MS: f64 = 350.;

pub struct Seen {
    pub at: f64,
    pub merged: u32,
    pub areas: Vec<RECT>,
}

pub struct Screen {
    stop: Arc<AtomicBool>,
    run: JoinHandle<Result<Vec<Seen>>>,
}

fn output(at: (i32, i32)) -> Option<(IDXGIAdapter1, IDXGIOutput1, RECT)> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let screen = unsafe { MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST) };
    (0..).map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok()).find_map(|a| {
        (0..).map_while(|j| unsafe { a.EnumOutputs(j) }.ok()).find_map(|o| {
            let d = unsafe { o.GetDesc() }.ok().filter(|d| d.Monitor == screen)?;
            Some((a.clone(), o.cast().ok()?, d.DesktopCoordinates))
        })
    })
}

fn record(at: (i32, i32), stop: &AtomicBool) -> Result<Vec<Seen>> {
    let (adapter, output, desk) = output(at).ok_or(E_FAIL)?;
    let mut device = None;
    unsafe {
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
    }?;
    let copy = unsafe { output.DuplicateOutput(&device.ok_or(E_FAIL)?) }?;
    let mut out = vec![];
    while !stop.load(Ordering::Relaxed) {
        let (mut info, mut frame) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        match unsafe { copy.AcquireNextFrame(50, &mut info, &mut frame) } {
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
            r => r?,
        }
        if info.LastPresentTime != 0 {
            let (mut areas, mut used) = (vec![RECT::default(); 64], 0);
            let room = (areas.len() * size_of::<RECT>()) as u32;
            let _ = unsafe { copy.GetFrameDirtyRects(room, areas.as_mut_ptr(), &mut used) };
            areas.truncate(used as usize / size_of::<RECT>());
            let (x, y) = (desk.left, desk.top);
            let areas = areas.iter().map(|r| RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y });
            out.push(Seen { at: ms(info.LastPresentTime), merged: info.AccumulatedFrames, areas: areas.collect() });
        }
        unsafe { copy.ReleaseFrame() }?;
    }
    Ok(out)
}

pub fn areas(seen: &[Seen], r: &RECT, (t0, t1): (f64, f64)) -> Vec<(f64, (i32, i32))> {
    let fence = |a: &&RECT| a.left <= r.left + 2 && a.right >= r.right - 2 && a.top < r.bottom && a.bottom > r.top;
    let last = |s: &Seen| {
        s.areas.iter().filter(fence).max_by_key(|a| a.bottom).map(|a| (a.top.max(r.top) - r.top, a.bottom.min(r.bottom) - r.top))
    };
    seen.iter().filter(|s| (t0..t1).contains(&s.at)).filter_map(|s| Some((s.at, last(s)?))).collect()
}

pub fn pct(mut v: Vec<f64>, p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() { 0. } else { v[((v.len() - 1) as f64 * p).round() as usize] }
}

pub fn rolled(h: f64) -> f64 {
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let m = (lo + hi) / 2.;
        if m * m * (3. - 2. * m) < h { lo = m } else { hi = m }
    }
    1. - lo
}

pub fn pace(heights: &[(f64, i32)], (t0, period): (f64, f64), (bar, tall): (i32, i32), gone: impl Fn(f64) -> f64) -> String {
    let at = |h: i32| gone(((h - bar) as f64 / (tall - bar) as f64).clamp(0., 1.)) * ROLL_MS;
    let run: Vec<(f64, f64)> = heights.iter().map(|(t, h)| (*t, at(*h))).filter(|(_, p)| *p > 0. && *p < ROLL_MS - 0.01).collect();
    let gaps: Vec<f64> = run.windows(2).map(|p| p[1].0 - p[0].0).collect();
    let uneven: Vec<f64> = run.windows(2).map(|p| ((p[1].1 - p[0].1) - (p[1].0 - p[0].0)).abs()).collect();
    let lost: i64 = gaps.iter().map(|g| (g / period).round() as i64 - 1).filter(|n| *n > 0).sum();
    format!(
        "start {:5.1} ms, {:2} steps shown, {lost} lost, longest wait {:5.1}, uneven p50 {:4.1} max {:5.1}",
        run.first().map_or(0., |f| f.0 - t0),
        run.len(),
        gaps.iter().fold(0., |a, b| b.max(a)),
        pct(uneven.clone(), 0.5),
        pct(uneven, 1.),
    )
}

pub fn watch(at: (i32, i32)) -> Screen {
    let stop = Arc::new(AtomicBool::new(false));
    let over = stop.clone();
    Screen { stop, run: thread::spawn(move || record(at, &over)) }
}

impl Screen {
    pub fn end(self) -> Result<Vec<Seen>> {
        self.stop.store(true, Ordering::Relaxed);
        self.run.join().unwrap()
    }
}
