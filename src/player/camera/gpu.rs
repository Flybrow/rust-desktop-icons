use std::sync::{Arc, Mutex, Once, PoisonError, Weak};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HMODULE},
        Graphics::{Direct3D::*, Direct3D11::*},
        Media::MediaFoundation::*,
    },
    core::*,
};

pub struct Gpu {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub video: Option<Video>,
    media: Once,
}

pub struct Video {
    pub dev: ID3D11VideoDevice,
    pub ctx: ID3D11VideoContext1,
    pub manager: IMFDXGIDeviceManager,
}

unsafe impl Send for Gpu {}
unsafe impl Sync for Gpu {}

impl Gpu {
    pub fn shared(light: bool) -> Result<Arc<Gpu>> {
        static BOTH: [Mutex<Weak<Gpu>>; 2] = [const { Mutex::new(Weak::new()) }; 2];
        let light = light || cfg!(debug_assertions) && std::env::var_os("RDI_NO_GPU").is_some();
        let mut one = BOTH[light as usize].lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(g) = one.upgrade().filter(|g| unsafe { g.dev.GetDeviceRemovedReason() }.is_ok()) {
            return Ok(g);
        }
        let g = Arc::new(Gpu::new(light)?);
        *one = Arc::downgrade(&g);
        Ok(g)
    }

    pub fn start(&self) {
        self.media.call_once(|| _ = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) });
    }

    fn new(light: bool) -> Result<Gpu> {
        let plain = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
        let film = plain | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let ways = [(D3D_DRIVER_TYPE_HARDWARE, film), (D3D_DRIVER_TYPE_HARDWARE, plain), (D3D_DRIVER_TYPE_WARP, plain)];
        let mut last = Err(E_FAIL.into());
        for (kind, flags) in &ways[if light { 2 } else { 0 }..] {
            last = Gpu::open(*kind, *flags);
            if last.is_ok() {
                break;
            }
        }
        last
    }

    fn open(kind: D3D_DRIVER_TYPE, flags: D3D11_CREATE_DEVICE_FLAG) -> Result<Gpu> {
        unsafe {
            let (mut dev, mut ctx) = (None::<ID3D11Device>, None::<ID3D11DeviceContext>);
            D3D11CreateDevice(None, kind, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.ok_or(E_FAIL)?, ctx.ok_or(E_FAIL)?);
            let _ = dev.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let video = (flags.0 & D3D11_CREATE_DEVICE_VIDEO_SUPPORT.0 != 0).then(|| Video::of(&dev, &ctx)).transpose()?;
            Ok(Gpu { dev, ctx, video, media: Once::new() })
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        if self.media.is_completed() {
            let _ = unsafe { MFShutdown() };
        }
    }
}

impl Video {
    fn of(dev: &ID3D11Device, ctx: &ID3D11DeviceContext) -> Result<Video> {
        unsafe {
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or(E_FAIL)?;
            manager.ResetDevice(dev, token)?;
            Ok(Video { dev: dev.cast()?, ctx: ctx.cast()?, manager })
        }
    }
}
