use std::{
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        mpsc,
    },
    thread,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_WARP,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

static COLOR: AtomicU32 = AtomicU32::new(0);
const SPAWN: u32 = 0x052C;

pub struct Engine(HWND);

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_APP => return unsafe { DestroyWindow(h) }.map_or(LRESULT(0), |_| LRESULT(1)),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

struct Screen {
    context: ID3D11DeviceContext,
    chain: IDXGISwapChain1,
    device: ID3D11Device,
}

impl Screen {
    unsafe fn new(h: HWND, (w, ht): (i32, i32)) -> windows::core::Result<Self> {
        unsafe {
            let (mut device, mut context) = (None, None);
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
            let (out, all) = (Some(&mut device as *mut _), Some(&mut context as *mut _));
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, Default::default(), flags, None, D3D11_SDK_VERSION, out, None, all)?;
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w as u32,
                Height: ht as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let chain = CreateDXGIFactory1::<IDXGIFactory2>()?.CreateSwapChainForHwnd(&device, h, &desc, None, None)?;
            Ok(Self { context, chain, device })
        }
    }

    unsafe fn draw(&self, c: u32) -> windows::core::Result<()> {
        unsafe {
            let (back, mut view): (ID3D11Texture2D, _) = (self.chain.GetBuffer(0)?, None);
            self.device.CreateRenderTargetView(&back, None, Some(&mut view))?;
            let of = |s: u32| (c >> s & 0xFF) as f32 / 255.;
            self.context.ClearRenderTargetView(view.as_ref().unwrap(), &[of(16), of(8), of(0), 1.]);
            self.chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}

fn behind_the_icons() -> Option<HWND> {
    unsafe {
        let desk = FindWindowW(w!("Progman"), None).ok()?;
        SendMessageTimeoutW(desk, SPAWN, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
        if let Ok(h) = FindWindowExW(Some(desk), None, w!("WorkerW"), None) {
            return Some(h);
        }
        let mut at = None;
        loop {
            let h = FindWindowExW(None, at, w!("WorkerW"), None).ok()?;
            if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                return FindWindowExW(None, Some(h), w!("WorkerW"), None).ok();
            }
            at = Some(h);
        }
    }
}

impl Engine {
    pub fn start(rgb: u32) -> Option<Self> {
        let host = behind_the_icons()?.0 as isize;
        paint(rgb);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("RdiE2E.Engine"), ..Default::default() };
            RegisterClassW(&class);
            let (cx, cy) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let (ex, name) = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("engine"));
            let h = CreateWindowExW(ex, w!("RdiE2E.Engine"), name, WS_POPUP, 0, 0, cx, cy, None, None, None, None).unwrap();
            let there = SetParent(h, Some(HWND(host as _))).is_ok();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let screen = Screen::new(h, (cx, cy)).unwrap();
            SetTimer(Some(h), 1, 50, None);
            tx.send(there.then_some(h.0 as isize)).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                if m.message == WM_TIMER {
                    let _ = screen.draw(COLOR.load(Relaxed));
                }
                DispatchMessageW(&m);
            }
        });
        rx.recv().ok()?.map(|h| Self(HWND(h as _)))
    }

    pub fn show(&self, rgb: u32) {
        paint(rgb);
    }

    pub fn told(&self) -> String {
        let mut class = [0u16; 32];
        let (host, mut r) = (unsafe { GetAncestor(self.0, GA_PARENT) }, RECT::default());
        let _ = unsafe { GetWindowRect(self.0, &mut r) };
        let n = unsafe { GetClassNameW(host, &mut class) } as usize;
        let seen = unsafe { IsWindowVisible(self.0) }.as_bool();
        format!("under {}, visible {seen}, {},{} to {},{}", String::from_utf16_lossy(&class[..n]), r.left, r.top, r.right, r.bottom)
    }

    pub fn stop(self) {
        let _ = unsafe { SendMessageW(self.0, WM_APP, None, None) };
    }
}

fn paint(rgb: u32) {
    COLOR.store(rgb, Relaxed);
}
