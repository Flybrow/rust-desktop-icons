use super::{decode::Codec, voice::Audio};
use crate::domain::codes::{escape, unbase64};

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub codec: Codec,
    pub payload: u8,
    pub control: String,
    pub sets: Vec<Vec<u8>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Sdp {
    pub control: String,
    pub video: Option<Track>,
    pub audio: Option<Audio>,
    pub other: Option<String>,
}

pub fn parse(text: &str, base: &str) -> Sdp {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].starts_with("m=")).collect();
    let common = &lines[..starts.first().copied().unwrap_or(lines.len())];
    let mut out = Sdp { control: join(base, attribute(common, "control:").unwrap_or_default()), ..Default::default() };
    for (i, from) in starts.iter().enumerate() {
        let media = &lines[*from..starts.get(i + 1).copied().unwrap_or(lines.len())];
        let mut formats = media[0].split_whitespace().skip(3).filter_map(|p| p.parse().ok()).map(|p| format(media, p));
        if media[0].starts_with("m=audio") && out.audio.is_none() && !media.contains(&"a=sendonly") {
            out.audio = formats.clone().find_map(|f| f.audio(media, &out.control));
        }
        if !media[0].starts_with("m=video") {
            continue;
        }
        let name = formats.clone().next().map(|f| f.name);
        match formats.find_map(|f| f.track(media, &out.control)) {
            Some(t) => out.video = out.video.or(Some(t)),
            None => out.other = out.other.or(name),
        }
    }
    out
}

struct Format<'a> {
    payload: u8,
    name: String,
    clock: u32,
    channels: u16,
    settings: &'a str,
}

fn attribute<'a>(lines: &[&'a str], name: &str) -> Option<&'a str> {
    lines.iter().find_map(|l| l.strip_prefix("a=")?.strip_prefix(name)).map(str::trim)
}

fn format<'a>(media: &[&'a str], payload: u8) -> Format<'a> {
    let usual = match payload {
        0 => "PCMU/8000",
        8 => "PCMA/8000",
        26 => "JPEG/90000",
        32 => "MPV/90000",
        33 => "MP2T/90000",
        _ => "",
    };
    let mut parts = attribute(media, &format!("rtpmap:{payload} ")).unwrap_or(usual).split('/').map(str::trim);
    Format {
        payload,
        name: parts.next().unwrap_or_default().to_ascii_uppercase(),
        clock: parts.next().and_then(|c| c.parse().ok()).unwrap_or(8000),
        channels: parts.next().and_then(|c| c.parse().ok()).unwrap_or(1),
        settings: attribute(media, &format!("fmtp:{payload} ")).unwrap_or_default(),
    }
}

impl Format<'_> {
    fn setting(&self, name: &str) -> Option<&str> {
        self.settings
            .split(';')
            .filter_map(|s| s.trim().split_once('='))
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim())
    }

    fn sets(&self, names: &[&str]) -> Vec<Vec<u8>> {
        let all = names.iter().filter_map(|n| self.setting(n)).flat_map(|v| v.split(','));
        all.map(|v| unbase64(v.trim())).filter(|b| !b.is_empty()).collect()
    }

    fn audio(&self, media: &[&str], base: &str) -> Option<Audio> {
        let (kind, rate, channels) = Audio::of(&self.name, self.clock, self.channels, |k| self.setting(k))?;
        let control = join(base, attribute(media, "control:").unwrap_or_default());
        Some(Audio { kind, payload: self.payload, control, rate, channels })
    }

    fn track(&self, media: &[&str], base: &str) -> Option<Track> {
        let (codec, sets) = match self.name.as_str() {
            "H264" => (Codec::H264, self.sets(&["sprop-parameter-sets"])),
            "H265" | "HEVC" => (Codec::H265, self.sets(&["sprop-vps", "sprop-sps", "sprop-pps"])),
            _ => return None,
        };
        let control = join(base, attribute(media, "control:").unwrap_or_default());
        Some(Track { codec, payload: self.payload, control, sets })
    }
}

fn join(base: &str, to: &str) -> String {
    match to {
        "" | "*" => base.into(),
        _ if to.contains("://") => escape(to),
        _ if base.ends_with('/') || to.starts_with('/') => format!("{base}{}", escape(to)),
        _ => format!("{base}/{}", escape(to)),
    }
}

#[cfg(test)]
#[path = "sdp_tests.rs"]
mod tests;
