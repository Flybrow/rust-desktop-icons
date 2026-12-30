use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND},
        Graphics::DirectComposition::*,
    },
    core::{Interface, Result},
};

thread_local! {
    static DEVICE: RefCell<Option<IDCompositionDesktopDevice>> = const { RefCell::new(None) };
}

fn device() -> Result<IDCompositionDesktopDevice> {
    if let Some(d) = DEVICE.with_borrow(|d| d.clone()) {
        return Ok(d);
    }
    let d: IDCompositionDesktopDevice = unsafe { DCompositionCreateDevice2(None)? };
    DEVICE.set(Some(d.clone()));
    Ok(d)
}

pub struct Stage {
    device: IDCompositionDesktopDevice,
    target: IDCompositionTarget,
    visual: IDCompositionVisual2,
    clip: IDCompositionRectangleClip,
    last: Option<Spot>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: (i32, i32),
    pub clip: (i32, i32, i32, i32),
    pub radii: [i32; 4],
    pub alpha: u8,
}

impl Stage {
    pub fn new(h: HWND, surface: HANDLE) -> Result<Self> {
        let device = device()?;
        unsafe {
            let target = device.CreateTargetForHwnd(h, true)?;
            let (visual, clip) = (device.CreateVisual()?, device.CreateRectangleClip()?);
            visual.SetContent(&device.CreateSurfaceFromHandle(surface)?)?;
            visual.SetClip(&clip)?;
            Ok(Self { device, target, visual, clip, last: None })
        }
    }

    pub fn place(&mut self, to: Spot) {
        if self.last.replace(to) == Some(to) {
            return;
        }
        let _ = self.put(to);
    }

    fn put(&self, Spot { at, clip, radii, alpha }: Spot) -> Result<()> {
        let (v, c, [tl, tr, br, bl]) = (&self.visual, &self.clip, radii.map(|r| r as f32));
        unsafe {
            v.SetOffsetX2(at.0 as f32)?;
            v.SetOffsetY2(at.1 as f32)?;
            c.SetLeft2((clip.0 - at.0) as f32)?;
            c.SetTop2((clip.1 - at.1) as f32)?;
            c.SetRight2((clip.2 - at.0) as f32)?;
            c.SetBottom2((clip.3 - at.1) as f32)?;
            for (x, y, r) in [
                (
                    IDCompositionRectangleClip::SetTopLeftRadiusX2 as unsafe fn(&_, f32) -> _,
                    IDCompositionRectangleClip::SetTopLeftRadiusY2 as unsafe fn(&_, f32) -> _,
                    tl,
                ),
                (IDCompositionRectangleClip::SetTopRightRadiusX2, IDCompositionRectangleClip::SetTopRightRadiusY2, tr),
                (IDCompositionRectangleClip::SetBottomRightRadiusX2, IDCompositionRectangleClip::SetBottomRightRadiusY2, br),
                (IDCompositionRectangleClip::SetBottomLeftRadiusX2, IDCompositionRectangleClip::SetBottomLeftRadiusY2, bl),
            ] {
                x(c, r)?;
                y(c, r)?;
            }
            v.cast::<IDCompositionVisual3>()?.SetOpacity2(alpha as f32 / 255.)?;
            self.target.SetRoot(v)?;
            self.device.Commit()
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            let _ = self.target.SetRoot(None);
            let _ = self.device.Commit();
        }
    }
}
