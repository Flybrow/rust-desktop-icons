use super::rtp::Packet;
use crate::domain::codes::unhex;

const RATES: [u32; 13] = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8000, 7350];

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Ulaw,
    Alaw,
    Aac { config: Vec<u8>, bits: [u16; 3] },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Audio {
    pub kind: Kind,
    pub payload: u8,
    pub control: String,
    pub rate: u32,
    pub channels: u16,
}

impl Audio {
    pub fn of<'a>(name: &str, clock: u32, count: u16, setting: impl Fn(&str) -> Option<&'a str>) -> Option<(Kind, u32, u16)> {
        let (kind, rate, channels) = match name {
            "PCMU" => (Kind::Ulaw, clock, count),
            "PCMA" => (Kind::Alaw, clock, count),
            "MPEG4-GENERIC" => {
                let given = unhex(setting("config").unwrap_or_default());
                let config = if given.len() < 2 { plain(clock, count)? } else { given };
                let (rate, channels) = core(&config)?;
                let bits = ["sizelength", "indexlength", "indexdeltalength"].map(|k| setting(k).and_then(|v| v.parse().ok()).unwrap_or(0));
                (Kind::Aac { config, bits }, rate, channels)
            }
            _ => return None,
        };
        let odd = matches!(kind, Kind::Aac { bits: [size, index, delta], .. } if !(1..=16).contains(&size) || index.max(delta) > 16);
        (!odd && (4000..=96_000).contains(&rate) && (1..=2).contains(&channels)).then_some((kind, rate, channels))
    }
}

fn plain(rate: u32, channels: u16) -> Option<Vec<u8>> {
    let at = RATES.iter().position(|r| *r == rate)? as u8;
    Some(vec![2 << 3 | at >> 1, at << 7 | (channels as u8 & 15) << 3])
}

fn core(config: &[u8]) -> Option<(u32, u16)> {
    let read = |at: usize, n: usize| bits(config, at, n);
    let from = if read(0, 5) == 31 { 11 } else { 5 };
    let (rate, from) = match read(from, 4) {
        15 => (read(from + 4, 24) as u32, from + 28),
        i => (*RATES.get(i)?, from + 4),
    };
    Some((rate, read(from, 4) as u16))
}

fn bits(b: &[u8], from: usize, n: usize) -> usize {
    (from..from + n).fold(0, |v, i| v << 1 | (b.get(i / 8).copied().unwrap_or(0) >> (7 - i % 8) & 1) as usize)
}

pub fn ulaw(b: u8) -> f32 {
    let b = !b;
    let v = (((b & 15) as i32) << 3 | 132) << (b >> 4 & 7);
    (if b & 128 != 0 { 132 - v } else { v - 132 }) as f32 / 32_768.
}

pub fn alaw(b: u8) -> f32 {
    let b = b ^ 0x55;
    let (low, up) = (((b & 15) as i32) << 4 | 8, b >> 4 & 7);
    let v = if up == 0 { low } else { (low | 256) << (up - 1) };
    (if b & 128 != 0 { v } else { -v }) as f32 / 32_768.
}

#[derive(Default)]
pub struct Units {
    part: Vec<u8>,
    whole: usize,
    stamp: u32,
}

impl Units {
    pub fn cut(&mut self, p: &Packet, [size, index, delta]: [u16; 3], give: &mut dyn FnMut(&[u8])) {
        let Some((count, rest)) = p.body.split_first_chunk::<2>() else { return };
        let count = u16::from_be_bytes(*count) as usize;
        let Some((heads, mut data)) = rest.split_at_checked(count.div_ceil(8)) else { return };
        let (mut at, mut more) = (0, index);
        while at + size as usize <= count && !data.is_empty() {
            let whole = bits(heads, at, size as usize);
            at += (size + more) as usize;
            more = delta;
            let Some((unit, next)) = data.split_at_checked(whole) else { return self.piece(p.stamp, whole, data, give) };
            if whole > 0 {
                give(unit);
            }
            data = next;
        }
    }

    fn piece(&mut self, stamp: u32, whole: usize, data: &[u8], give: &mut dyn FnMut(&[u8])) {
        if (self.stamp, self.whole) != (stamp, whole) {
            (self.stamp, self.whole, self.part) = (stamp, whole, vec![]);
        }
        self.part.extend_from_slice(data);
        if self.part.len() >= whole {
            give(&self.part[..whole]);
            self.part.clear();
        }
    }
}

#[cfg(test)]
#[path = "voice_tests.rs"]
mod tests;
