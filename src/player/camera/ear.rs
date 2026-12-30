use super::{
    decode::{find, output, sample},
    rtp::Packet,
    voice::{Audio, Kind, Units, alaw, ulaw},
};
use windows::{Win32::Media::MediaFoundation::*, core::*};

const LOW: u8 = 2;

pub struct Ear {
    audio: Audio,
    units: Units,
    aac: Option<Aac>,
}

struct Aac {
    mft: IMFTransform,
    simple: bool,
    clock: i64,
    rate: u32,
    channels: u32,
    _running: Running,
}

struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        let _ = unsafe { MFShutdown() };
    }
}

impl Ear {
    pub fn new(audio: &Audio) -> Result<Ear> {
        let aac = match &audio.kind {
            Kind::Aac { config, .. } => Some(Aac::new(config, audio.rate, audio.channels as u32)?),
            _ => None,
        };
        Ok(Ear { audio: audio.clone(), units: Units::default(), aac })
    }

    pub fn hear(&mut self, packet: &[u8], give: &mut dyn FnMut(&[f32], u32, usize)) {
        let Some(p) = Packet::parse(packet).filter(|p| p.payload == self.audio.payload) else { return };
        let (rate, channels) = (self.audio.rate, self.audio.channels as usize);
        match (&self.audio.kind, &mut self.aac) {
            (Kind::Aac { bits, .. }, Some(aac)) => self.units.cut(&p, *bits, &mut |unit| {
                if let Ok(pcm) = aac.feed(unit) {
                    give(&pcm, aac.rate, aac.channels as usize);
                }
            }),
            (Kind::Ulaw, _) => give(&p.body.iter().map(|b| ulaw(*b)).collect::<Vec<f32>>(), rate, channels),
            _ => give(&p.body.iter().map(|b| alaw(*b)).collect::<Vec<f32>>(), rate, channels),
        }
    }
}

impl Aac {
    fn new(config: &[u8], rate: u32, channels: u32) -> Result<Aac> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
            let running = Running;
            let found = find(MFT_CATEGORY_AUDIO_DECODER, MFMediaType_Audio, MFAudioFormat_AAC)?;
            let mft: IMFTransform = found.first().ok_or(Error::from(MF_E_TOPO_CODEC_NOT_FOUND))?.ActivateObject()?;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels)?;
            t.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
            t.SetBlob(&MF_MT_USER_DATA, &[&[0; 12], config].concat())?;
            mft.SetInputType(0, &t, 0)?;
            let simple = config.first().is_some_and(|b| b >> 3 == LOW);
            let mut a = Aac { mft, simple, clock: 0, rate, channels, _running: running };
            a.settle()?;
            Ok(a)
        }
    }

    fn settle(&mut self) -> Result<()> {
        unsafe {
            let all = (0..32).map_while(|i| self.mft.GetOutputAvailableType(0, i).ok());
            let t = all.into_iter().find(|t| t.GetGUID(&MF_MT_SUBTYPE) == Ok(MFAudioFormat_Float));
            let t = t.ok_or(Error::from(MF_E_INVALIDMEDIATYPE))?;
            self.mft.SetOutputType(0, &t, 0)?;
            (self.rate, self.channels) = (t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?);
            Ok(())
        }
    }

    fn feed(&mut self, unit: &[u8]) -> Result<Vec<f32>> {
        if self.simple {
            self.turn(unit)?;
        }
        self.turn(unit)
    }

    fn turn(&mut self, unit: &[u8]) -> Result<Vec<f32>> {
        let mut pcm = vec![];
        self.clock += 200_000;
        unsafe { self.mft.ProcessInput(0, &sample([unit, &[]], self.clock)?, 0)? };
        for _ in 0..8 {
            match output(&self.mft) {
                Ok(Some(s)) => unsafe {
                    let (b, mut p, mut n) = (s.ConvertToContiguousBuffer()?, std::ptr::null_mut(), 0);
                    b.Lock(&mut p, None, Some(&mut n))?;
                    pcm.extend(std::slice::from_raw_parts(p, n as usize).as_chunks().0.iter().map(|v| f32::from_le_bytes(*v)));
                    b.Unlock()?;
                },
                Ok(None) => {}
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.settle()?,
                Err(e) => return Err(e),
            }
        }
        Ok(pcm)
    }
}

#[cfg(test)]
#[path = "ear_tests.rs"]
mod tests;
