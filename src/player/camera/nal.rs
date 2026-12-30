use super::decode::Codec;

pub const START: [u8; 4] = [0, 0, 0, 1];

pub struct Nal {
    pub slice: bool,
    pub first: bool,
    pub kept: bool,
    pub between: bool,
    pub key: bool,
    pub sets: bool,
}

impl Nal {
    pub fn of(codec: Codec, b: &[u8]) -> Nal {
        let at = |i: usize| b.get(i).copied().unwrap_or(0);
        match codec {
            Codec::H264 => {
                let kind = at(0) & 31;
                let key = kind == 5 || kind == 6 && at(1) == 6;
                let slice = (1..=5).contains(&kind);
                let between = slice && (at(1) >> 4 == 0b1010 || at(1) >> 2 == 0b10_0111);
                Nal { slice, first: at(1) & 0x80 != 0, kept: at(0) & 0x60 != 0, between, key, sets: kind == 7 }
            }
            Codec::H265 => {
                let kind = at(0) >> 1 & 63;
                let key = (16..=23).contains(&kind);
                let kept = kind > 15 || kind & 1 == 1;
                Nal { slice: kind < 32, first: at(2) & 0x80 != 0, kept, between: false, key, sets: kind == 33 }
            }
        }
    }
}

pub fn bare(b: &[u8]) -> &[u8] {
    match b {
        [0, 0, 0, 1, rest @ ..] | [0, 0, 1, rest @ ..] => rest,
        _ => b,
    }
}
