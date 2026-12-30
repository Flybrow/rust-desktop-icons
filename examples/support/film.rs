use std::{io::Write, path::Path};
use windows::{
    Win32::{Graphics::Imaging::*, Media::MediaFoundation::*, System::Com::*, UI::Shell::SHCreateStreamOnFileEx},
    core::*,
};

pub const FPS: u32 = 10;

fn pair(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}

fn picture((w, h): (u32, u32), sub: GUID) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &sub)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
        t.SetUINT64(&MF_MT_FRAME_RATE, pair(FPS, 1))?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
        Ok(t)
    }
}

fn sample(px: &[u32], n: u32) -> Result<IMFSample> {
    unsafe {
        let len = size_of_val(px);
        let b = MFCreateMemoryBuffer(len as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(px.as_ptr() as *const u8, p, len);
        b.Unlock()?;
        b.SetCurrentLength(len as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(n as i64 * 10_000_000 / FPS as i64)?;
        s.SetSampleDuration(10_000_000 / FPS as i64)?;
        Ok(s)
    }
}

pub fn film(to: &Path, (w, h): (u32, u32), colors: &[u32], each: u32) -> Result<()> {
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let out = MFCreateSinkWriterFromURL(&HSTRING::from(to), None, None)?;
        let coded = picture((w, h), MFVideoFormat_H264)?;
        coded.SetUINT32(&MF_MT_AVG_BITRATE, 800_000)?;
        let video = out.AddStream(&coded)?;
        let plain = picture((w, h), MFVideoFormat_RGB32)?;
        plain.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)?;
        out.SetInputMediaType(video, &plain, None)?;
        out.BeginWriting()?;
        for n in 0..FPS * each * colors.len() as u32 {
            let px = vec![colors[(n / FPS / each) as usize]; (w * h) as usize];
            out.WriteSample(video, &sample(&px, n)?)?;
        }
        out.Finalize()
    }
}

pub fn odd(to: &Path, (w, h): (u32, u32), colors: &[u32], each: u32) -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
    writeln!(out, "YUV4MPEG2 W{w} H{h} F{FPS}:1 Ip A1:1 C420jpeg")?;
    for c in colors {
        let [r, g, b] = [c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF].map(|v| v as f32);
        let y = 0.299 * r + 0.587 * g + 0.114 * b;
        let [u, v] = [(b - y) * 0.564 + 128., (r - y) * 0.713 + 128.];
        let (all, part) = ((w * h) as usize, (w * h / 4) as usize);
        let frame = [&b"FRAME\n"[..], &vec![y as u8; all], &vec![u as u8; part], &vec![v as u8; part]].concat();
        (0..FPS * each).try_for_each(|_| out.write_all(&frame))?;
    }
    out.flush()
}

pub fn photo(to: &Path, (w, h): (u32, u32), color: u32) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let make: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let file = SHCreateStreamOnFileEx(&HSTRING::from(to), (STGM_CREATE | STGM_WRITE).0, 0x80, true, None::<&IStream>)?;
        let e = make.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        e.Initialize(&file, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        let mut kind = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut kind)?;
        let row = (w * 3).next_multiple_of(4);
        let line: Vec<u8> = (0..w).flat_map(|_| color.to_le_bytes()[..3].to_vec()).chain([0; 3]).take(row as usize).collect();
        frame.WritePixels(h, row, &line.repeat(h as usize))?;
        frame.Commit()?;
        e.Commit()
    }
}
