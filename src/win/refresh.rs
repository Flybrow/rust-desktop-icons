use windows::{
    Wdk::Graphics::Direct3D::{
        D3DKMT_CLOSEADAPTER, D3DKMT_GETSCANLINE, D3DKMT_OPENADAPTERFROMGDIDISPLAYNAME, D3DKMTCloseAdapter, D3DKMTGetScanLine,
        D3DKMTOpenAdapterFromGdiDisplayName,
    },
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{
            DEVMODEW, DMDO_90, DMDO_270, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
            MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
        },
    },
    core::PCWSTR,
};

const BLANK: f64 = 1.04;

pub struct Refresh {
    pub ms: f64,
    lines: f64,
    line: Option<D3DKMT_GETSCANLINE>,
}

impl Refresh {
    pub fn of(h: HWND) -> Self {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let known =
            unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), (&raw mut i).cast::<MONITORINFO>()) }.as_bool();
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let _ = unsafe { EnumDisplaySettingsW(PCWSTR(i.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) };
        let turned = [DMDO_90, DMDO_270].contains(&unsafe { mode.Anonymous1.Anonymous2.dmDisplayOrientation });
        let mut a = D3DKMT_OPENADAPTERFROMGDIDISPLAYNAME { DeviceName: i.szDevice, ..Default::default() };
        let line = (known && unsafe { D3DKMTOpenAdapterFromGdiDisplayName(&mut a) }.is_ok()).then(|| D3DKMT_GETSCANLINE {
            hAdapter: a.hAdapter,
            VidPnSourceId: a.VidPnSourceId,
            ..Default::default()
        });
        let high = if turned { mode.dmPelsWidth } else { mode.dmPelsHeight };
        Refresh { ms: 1000. / mode.dmDisplayFrequency.max(60) as f64, lines: high.max(1) as f64 * BLANK, line }
    }

    pub fn beam(&self) -> Option<f64> {
        let mut at = self.line?;
        unsafe { D3DKMTGetScanLine(&mut at) }.is_ok().then_some(at.ScanLine as f64 / self.lines)
    }
}

impl Drop for Refresh {
    fn drop(&mut self) {
        if let Some(l) = self.line {
            let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: l.hAdapter }) };
        }
    }
}
