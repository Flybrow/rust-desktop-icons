use super::link::Event;
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Media::Audio::*,
        System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree},
    },
    core::*,
};

const LOOK: Duration = Duration::from_secs(1);
const FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xfffe;

pub struct Speaker {
    pub ready: Event,
    pub rate: u32,
    pub channels: usize,
    depth: u32,
    client: IAudioClient,
    out: IAudioRenderClient,
    all: IMMDeviceEnumerator,
    id: String,
    looked: Instant,
}

struct Opened {
    client: IAudioClient,
    period: u32,
    rate: u32,
    channels: u16,
}

impl Speaker {
    pub fn open() -> Result<Speaker> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let o = fast(&device).or_else(|_| usual(&device))?;
            let ready = Event::new().map_err(|_| Error::from(E_FAIL))?;
            o.client.SetEventHandle(ready.raw())?;
            let depth = (2 * o.period).max(o.rate / 100).min(o.client.GetBufferSize()?);
            let (out, id): (IAudioRenderClient, _) = (o.client.GetService()?, name(&device)?);
            out.GetBuffer(depth)?;
            out.ReleaseBuffer(depth, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
            o.client.Start()?;
            let (rate, channels, client) = (o.rate, o.channels as usize, o.client);
            Ok(Speaker { ready, rate, channels, depth, client, out, all, id, looked: Instant::now() })
        }
    }

    pub fn fill(&self, mix: impl FnOnce(&mut [f32])) -> Result<()> {
        unsafe {
            let free = self.depth.saturating_sub(self.client.GetCurrentPadding()?);
            if free > 0 {
                let p = self.out.GetBuffer(free)? as *mut f32;
                let all = std::slice::from_raw_parts_mut(p, free as usize * self.channels);
                mix(all);
                hush(all);
                self.out.ReleaseBuffer(free, 0)?;
            }
            Ok(())
        }
    }

    pub fn moved(&mut self) -> bool {
        if self.looked.elapsed() < LOOK {
            return false;
        }
        self.looked = Instant::now();
        unsafe { self.all.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| name(&d)) }.is_ok_and(|id| id != self.id)
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

fn hush(_all: &mut [f32]) {
    #[cfg(any(test, debug_assertions))]
    if let Some(to) = std::env::var_os("RDI_SILENT").or(cfg!(test).then(|| "1".into())) {
        use std::io::Write;
        if to != "1" {
            let bytes: Vec<u8> = _all.iter().flat_map(|v| v.to_le_bytes()).collect();
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(to).and_then(|mut f| f.write_all(&bytes));
        }
        _all.fill(0.);
    }
}

unsafe fn name(device: &IMMDevice) -> Result<String> {
    let id = device.GetId()?;
    let text = id.to_string().unwrap_or_default();
    CoTaskMemFree(Some(id.0 as _));
    Ok(text)
}

unsafe fn fast(device: &IMMDevice) -> Result<Opened> {
    let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
    let format = client.GetMixFormat()?;
    let f = *format;
    let float = match f.wFormatTag {
        EXTENSIBLE => (*(format as *const WAVEFORMATEXTENSIBLE)).SubFormat.data1 == FLOAT as u32,
        tag => tag == FLOAT,
    };
    let start = || {
        if !float || f.wBitsPerSample != 32 {
            return Err(Error::from(E_FAIL));
        }
        let (mut normal, mut step, mut least, mut most) = (0, 0, 0, 0);
        client.GetSharedModeEnginePeriod(format, &mut normal, &mut step, &mut least, &mut most)?;
        client.InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, least, format, None)?;
        Ok(least)
    };
    let period = start();
    CoTaskMemFree(Some(format as _));
    Ok(Opened { client: client.cast()?, period: period?, rate: f.nSamplesPerSec, channels: f.nChannels })
}

unsafe fn usual(device: &IMMDevice) -> Result<Opened> {
    let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
    let (rate, channels, mut wait) = (48_000, 2, 0);
    let f = WAVEFORMATEX {
        wFormatTag: FLOAT,
        nChannels: channels,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * channels as u32 * 4,
        nBlockAlign: channels * 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    let how = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 0, 0, &f, None)?;
    client.GetDevicePeriod(Some(&mut wait), None)?;
    Ok(Opened { client, period: (wait * rate as i64 / 10_000_000) as u32, rate, channels })
}

#[cfg(test)]
#[path = "speaker_tests.rs"]
pub mod tests;
