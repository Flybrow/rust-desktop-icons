use super::{
    Res, Stop,
    gpu::Gpu,
    picture::{Format, Picture},
};
use windows::{
    Win32::{Graphics::Direct3D11::ID3D11Texture2D, Media::MediaFoundation::*, System::Com::CoTaskMemFree},
    core::*,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Codec {
    H264,
    H265,
}

impl Codec {
    pub fn name(self) -> &'static str {
        match self {
            Codec::H264 => "H.264",
            Codec::H265 => "H.265",
        }
    }
    fn guid(self) -> GUID {
        match self {
            Codec::H264 => MFVideoFormat_H264,
            Codec::H265 => MFVideoFormat_HEVC,
        }
    }
    fn end(self) -> &'static [u8] {
        match self {
            Codec::H264 => &[],
            Codec::H265 => &[0, 0, 0, 1, 0x46, 1, 0x50],
        }
    }
}

unsafe impl Send for Decoder {}

pub struct Decoder {
    codec: Codec,
    mft: IMFTransform,
    pub format: Format,
    clock: i64,
}

pub fn find(category: GUID, major: GUID, sub: GUID) -> Result<Vec<IMFActivate>> {
    unsafe {
        let kind = MFT_REGISTER_TYPE_INFO { guidMajorType: major, guidSubtype: sub };
        let (mut list, mut n) = (std::ptr::null_mut(), 0);
        MFTEnumEx(category, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&kind), None, &mut list, &mut n)?;
        let found = (0..n as usize).filter_map(|i| (*list.add(i)).take()).collect();
        CoTaskMemFree(Some(list as _));
        Ok(found)
    }
}

pub fn sample(parts: [&[u8]; 2], at: i64) -> Result<IMFSample> {
    unsafe {
        let size = parts[0].len() + parts[1].len();
        let b = MFCreateMemoryBuffer(size as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(parts[0].as_ptr(), p, parts[0].len());
        std::ptr::copy_nonoverlapping(parts[1].as_ptr(), p.add(parts[0].len()), parts[1].len());
        b.Unlock()?;
        b.SetCurrentLength(size as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(at)?;
        Ok(s)
    }
}

impl Decoder {
    pub fn new(codec: Codec, gpu: &Gpu, light: bool) -> Res<Decoder> {
        gpu.start();
        let manager = gpu.video.as_ref().map(|v| &v.manager);
        let found = find(MFT_CATEGORY_VIDEO_DECODER, MFMediaType_Video, codec.guid())?;
        let mft = found.iter().find_map(|a| open(a, codec, manager, light).ok()).ok_or(Stop::Unsupported(codec.name().into()))?;
        let mut d = Decoder { codec, mft, format: Format::default(), clock: 0 };
        d.settle()?;
        Ok(d)
    }

    fn settle(&mut self) -> Result<()> {
        unsafe {
            let all: Vec<IMFMediaType> = (0..32).map_while(|i| self.mft.GetOutputAvailableType(0, i).ok()).collect();
            let of = |g: GUID| all.iter().find(|t| t.GetGUID(&MF_MT_SUBTYPE) == Ok(g));
            let t = of(MFVideoFormat_NV12).or_else(|| of(MFVideoFormat_P010)).ok_or(Error::from(MF_E_INVALIDMEDIATYPE))?;
            self.mft.SetOutputType(0, t, 0)?;
            self.format = Format::of(t);
            Ok(())
        }
    }

    pub fn feed(&mut self, unit: &[u8]) -> Result<Option<Picture>> {
        self.clock += 333_333;
        let s = sample([unit, self.codec.end()], self.clock)?;
        let mut last = None;
        if let Err(e) = unsafe { self.mft.ProcessInput(0, &s, 0) } {
            if e.code() != MF_E_NOTACCEPTING {
                return Err(e);
            }
            last = self.drain()?;
            unsafe { self.mft.ProcessInput(0, &s, 0)? };
        }
        Ok(self.drain()?.or(last))
    }

    fn drain(&mut self) -> Result<Option<Picture>> {
        let mut last = None;
        for _ in 0..64 {
            match self.pull() {
                Ok(p) => last = p.or(last),
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.settle()?,
                Err(e) => return Err(e),
            }
        }
        Ok(last)
    }

    fn pull(&mut self) -> Result<Option<Picture>> {
        unsafe {
            let Some(s) = output(&self.mft)? else { return Ok(None) };
            let b = s.GetBufferByIndex(0)?;
            let Ok(d) = b.cast::<IMFDXGIBuffer>() else { return Ok(Some(Picture::Plain(b))) };
            let mut tex = None::<ID3D11Texture2D>;
            d.GetResource(&ID3D11Texture2D::IID, &mut tex as *mut _ as _)?;
            let slice = d.GetSubresourceIndex()?;
            Ok(tex.map(|tex| Picture::Card { tex, slice, _hold: Some(s) }))
        }
    }
}

pub fn output(mft: &IMFTransform) -> Result<Option<IMFSample>> {
    unsafe {
        let info = mft.GetOutputStreamInfo(0)?;
        let own = info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 == 0;
        let given = if own { Some(blank(info.cbSize)?) } else { None };
        let mut out = [MFT_OUTPUT_DATA_BUFFER { pSample: std::mem::ManuallyDrop::new(given), ..Default::default() }];
        let mut status = 0;
        let r = mft.ProcessOutput(0, &mut out, &mut status);
        let s = std::mem::ManuallyDrop::take(&mut out[0].pSample);
        drop(std::mem::ManuallyDrop::take(&mut out[0].pEvents));
        r.map(|_| s)
    }
}

fn blank(size: u32) -> Result<IMFSample> {
    unsafe {
        let s = MFCreateSample()?;
        s.AddBuffer(&MFCreateMemoryBuffer(size)?)?;
        Ok(s)
    }
}

fn open(a: &IMFActivate, codec: Codec, manager: Option<&IMFDXGIDeviceManager>, light: bool) -> Result<IMFTransform> {
    unsafe {
        let mft: IMFTransform = a.ActivateObject()?;
        if let Ok(at) = mft.GetAttributes() {
            let _ = at.SetUINT32(&MF_LOW_LATENCY, 1);
            if light {
                let _ = at.SetUINT32(&CODECAPI_AVDecNumWorkerThreads, 1);
            }
            if let Some(m) = manager.filter(|_| at.GetUINT32(&MF_SA_D3D11_AWARE).unwrap_or(0) != 0) {
                let _ = mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, m.as_raw() as usize);
            }
        }
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &codec.guid())?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, 1920 << 32 | 1080)?;
        mft.SetInputType(0, &t, 0)?;
        Ok(mft)
    }
}
