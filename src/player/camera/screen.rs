use super::{
    Still,
    gpu::{Gpu, Video},
    mill::{Mill, Size},
    picture::{Format, Picture},
};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HANDLE, RECT},
        Graphics::{
            Direct3D11::*,
            DirectComposition::DCompositionCreateSurfaceHandle,
            Dxgi::{Common::*, *},
        },
    },
    core::*,
};

const ALL_ACCESS: u32 = 3;
const FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;

pub struct Screen {
    crop: [f32; 4],
    size: Size,
    surface: Option<OwnedHandle>,
    stage: Option<Stage>,
    last: Option<(Picture, Format)>,
}

struct Stage {
    gpu: Arc<Gpu>,
    chain: IDXGISwapChain1,
    mill: Option<(Mill, ID3D11VideoProcessorOutputView)>,
}

unsafe impl Send for Screen {}

impl Screen {
    pub fn new(size: Size) -> Screen {
        Screen { crop: [0., 0., 1., 1.], size: sane(size), surface: None, stage: None, last: None }
    }

    pub fn open(&mut self, gpu: &Arc<Gpu>) -> Result<Option<isize>> {
        if self.stage.as_ref().is_some_and(|s| Arc::ptr_eq(&s.gpu, gpu)) {
            return Ok(None);
        }
        self.close();
        let new = self.surface.is_none();
        let surface = match self.surface.take() {
            Some(s) => s,
            None => unsafe { OwnedHandle::from_raw_handle(DCompositionCreateSurfaceHandle(ALL_ACCESS, None)?.0) },
        };
        let raw = surface.as_raw_handle();
        self.surface = Some(surface);
        self.stage = Some(Stage { gpu: gpu.clone(), chain: chain(gpu, HANDLE(raw), self.size)?, mill: None });
        Ok(new.then_some(raw as isize))
    }

    pub fn close(&mut self) {
        if let Some(old) = self.stage.take() {
            let gpu = old.gpu.clone();
            (self.last, _) = (None, drop(old));
            unsafe { gpu.ctx.Flush() };
        }
    }

    pub fn rest(&mut self) {
        if let (Some(s), Some((p, _))) = (&self.stage, &mut self.last) {
            let kept = p.keep(&s.gpu);
            unsafe { s.gpu.ctx.Flush() };
            if kept.is_err() {
                self.last = None;
            }
        }
    }

    pub fn shown(&self) -> Option<Size> {
        self.last.as_ref().map(|(_, f)| f.shown)
    }

    pub fn fit(&mut self, crop: [f32; 4], size: Size) {
        let size = sane(size);
        if (self.crop, self.size) == (crop, size) {
            return;
        }
        if let Some(s) = self.stage.as_mut().filter(|_| size != self.size) {
            s.mill = None;
            let _ = unsafe { s.chain.ResizeBuffers(0, size.0 as u32, size.1 as u32, DXGI_FORMAT_UNKNOWN, FLAGS) };
        }
        (self.crop, self.size) = (crop, size);
        let _ = self.draw();
    }

    pub fn show(&mut self, p: Picture, f: Format) -> Result<()> {
        self.last = Some((p, f));
        self.draw().inspect_err(|_| self.close())
    }

    fn draw(&mut self) -> Result<()> {
        let (Some(s), Some((p, f))) = (&mut self.stage, &self.last) else { return Ok(()) };
        unsafe {
            let back: ID3D11Texture2D = s.chain.GetBuffer(0)?;
            match (p, &s.gpu.video) {
                (Picture::Card { tex, slice, .. }, Some(v)) => {
                    if !s.mill.as_ref().is_some_and(|(m, _)| m.fits(f.wide, self.size)) {
                        let m = Mill::new(v, f.wide, self.size)?;
                        let out = m.target(v, &back)?;
                        s.mill = Some((m, out));
                    }
                    let (m, out) = s.mill.as_ref().ok_or(E_FAIL)?;
                    m.grind(v, (tex, *slice), f, &f.part(self.crop), out)?;
                }
                _ => {
                    let px = p.pixels(f, self.crop, self.size)?;
                    s.gpu.ctx.UpdateSubresource(&back, 0, None, px.as_ptr() as _, self.size.0 as u32 * 4, 0);
                }
            }
            s.chain.Present(0, DXGI_PRESENT(0)).ok()
        }
    }

    pub fn snap(&self) -> Option<Still> {
        let ((p, f), (w, h)) = (self.last.as_ref()?, self.size);
        let px = match (p, self.stage.as_ref().map(|s| (&s.gpu, &s.gpu.video))) {
            (Picture::Card { tex, slice, .. }, Some((gpu, Some(v)))) => read(gpu, v, (tex, *slice), f, &f.part(self.crop), self.size),
            _ => p.pixels(f, self.crop, self.size),
        };
        Some(Still { w, h, px: px.ok()? })
    }
}

fn sane((w, h): Size) -> Size {
    (w.clamp(1, 16_384), h.clamp(1, 16_384))
}

fn chain(gpu: &Gpu, surface: HANDLE, size: Size) -> Result<IDXGISwapChain1> {
    unsafe {
        let factory: IDXGIFactoryMedia = gpu.dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let d = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0 as u32,
            Height: size.1 as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: FLAGS.0 as u32,
            ..Default::default()
        };
        let c = factory.CreateSwapChainForCompositionSurfaceHandle(&gpu.dev, Some(surface), &d, None)?;
        c.cast::<IDXGISwapChain2>()?.SetMaximumFrameLatency(1)?;
        Ok(c)
    }
}

fn read(gpu: &Gpu, v: &Video, from: (&ID3D11Texture2D, u32), f: &Format, part: &RECT, (w, h): Size) -> Result<Vec<u32>> {
    unsafe {
        let make = |usage, bind, access| {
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
            gpu.dev.CreateTexture2D(&d, None, Some(&mut t)).and_then(|_| t.ok_or(E_FAIL.into()))
        };
        let (drawn, plain) = (
            make(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)?,
            make(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)?,
        );
        let m = Mill::new(v, f.wide, (w, h))?;
        m.grind(v, from, f, part, &m.target(v, &drawn)?)?;
        gpu.ctx.CopyResource(&plain, &drawn);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.ctx.Map(&plain, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let row = |y: usize| std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize) as *const u32, w as usize);
        let px = (0..h as usize).flat_map(|y| row(y).iter().map(|p| p | 0xFF00_0000)).collect();
        gpu.ctx.Unmap(&plain, 0);
        Ok(px)
    }
}
