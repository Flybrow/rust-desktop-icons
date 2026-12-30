use std::sync::{Arc, Mutex, PoisonError, Weak};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HMODULE},
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*},
        Media::MediaFoundation::*,
    },
    core::*,
};

pub struct Gpu {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub manager: IMFDXGIDeviceManager,
}

unsafe impl Send for Gpu {}
unsafe impl Sync for Gpu {}

impl Gpu {
    pub fn shared() -> Result<Arc<Gpu>> {
        static ONE: Mutex<Weak<Gpu>> = Mutex::new(Weak::new());
        let mut one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(g) = one.upgrade().filter(|g| unsafe { g.dev.GetDeviceRemovedReason() }.is_ok()) {
            return Ok(g);
        }
        let g = Arc::new(Gpu::new()?);
        *one = Arc::downgrade(&g);
        Ok(g)
    }

    fn new() -> Result<Gpu> {
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL)? };
        let plain = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
        let film = plain | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let ways = [(D3D_DRIVER_TYPE_HARDWARE, film), (D3D_DRIVER_TYPE_HARDWARE, plain), (D3D_DRIVER_TYPE_WARP, plain)];
        let plainest = cfg!(debug_assertions) && std::env::var_os("RDI_NO_GPU").is_some();
        let mut last = Err(E_FAIL.into());
        for (kind, flags) in ways.into_iter().skip(if plainest { 2 } else { 0 }) {
            last = Gpu::open(kind, flags);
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
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or(E_FAIL)?;
            manager.ResetDevice(&dev, token)?;
            Ok(Gpu { dev, ctx, manager })
        }
    }

    fn texture(&self, (w, h): (i32, i32), read: bool) -> Result<ID3D11Texture2D> {
        let (usage, bind, access) = match read {
            true => (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32),
            false => (D3D11_USAGE_DEFAULT, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, 0),
        };
        let d = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: access,
            MiscFlags: 0,
        };
        let mut t = None;
        unsafe { self.dev.CreateTexture2D(&d, None, Some(&mut t))? };
        t.ok_or(E_FAIL.into())
    }

    pub fn drawn(&self, (w, h): (i32, i32), draw: impl FnOnce(&ID3D11Texture2D) -> Result<()>) -> Result<Vec<u32>> {
        let (from, to) = (self.texture((w, h), false)?, self.texture((w, h), true)?);
        draw(&from)?;
        unsafe {
            self.ctx.CopyResource(&to, &from);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&to, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let row =
                |y: usize| std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize) as *const u32, w as usize);
            let px = (0..h as usize).flat_map(|y| row(y).iter().map(|p| p | 0xFF00_0000)).collect();
            self.ctx.Unmap(&to, 0);
            Ok(px)
        }
    }
}
