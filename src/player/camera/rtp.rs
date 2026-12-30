use super::{
    decode::Codec,
    nal::{Nal, START, bare},
    sps,
};

const LARGEST: usize = 8 << 20;
const PATIENCE: u32 = 300;

pub type Give<'a> = &'a mut dyn FnMut(&[u8]);

#[derive(Debug, PartialEq)]
pub struct Packet<'a> {
    pub payload: u8,
    pub last: bool,
    pub seq: u16,
    pub stamp: u32,
    pub body: &'a [u8],
}

impl<'a> Packet<'a> {
    pub fn parse(b: &'a [u8]) -> Option<Packet<'a>> {
        let [first, second, s0, s1, t0, t1, t2, t3, ..] = *b else { return None };
        let mut from = 12 + 4 * (first & 15) as usize;
        if first >> 6 != 2 {
            return None;
        }
        if first & 0x10 != 0 {
            let words = b.get(from + 2..from + 4)?;
            from += 4 + 4 * u16::from_be_bytes([words[0], words[1]]) as usize;
        }
        let padding = if first & 0x20 != 0 { *b.last()? as usize } else { 0 };
        let body = b.get(from..b.len().checked_sub(padding)?)?;
        let (seq, stamp) = (u16::from_be_bytes([s0, s1]), u32::from_be_bytes([t0, t1, t2, t3]));
        Some(Packet { payload: second & 0x7f, last: second & 0x80 != 0, seq, stamp, body })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Order {
    AsSent,
    Mixed,
    AsSaid,
}

pub struct Unpack {
    codec: Codec,
    payload: u8,
    sets: Vec<Vec<u8>>,
    order: Order,
    unit: Unit,
    seq: Option<u16>,
    jumps: u8,
    stamp: Option<u32>,
    ended: Option<u32>,
    marks: bool,
    open: bool,
    waiting: u32,
}

#[derive(Default)]
struct Unit {
    bytes: Vec<u8>,
    slices: bool,
    kept: bool,
    key: bool,
    sets: bool,
    broken: bool,
}

impl Unpack {
    pub fn new(codec: Codec, payload: u8, sets: Vec<Vec<u8>>) -> Unpack {
        let unit = Unit::default();
        Unpack {
            codec,
            payload,
            sets,
            order: Order::AsSent,
            unit,
            seq: None,
            jumps: 0,
            stamp: None,
            ended: None,
            marks: true,
            open: false,
            waiting: PATIENCE,
        }
    }

    pub fn wait(&mut self) {
        self.waiting = PATIENCE;
    }

    pub fn push(&mut self, packet: &[u8], give: Give) {
        let Some(p) = Packet::parse(packet).filter(|p| p.payload == self.payload) else { return };
        let jump = self.seq.replace(p.seq).is_some_and(|s| s.wrapping_add(1) != p.seq);
        self.jumps = if jump { self.jumps.saturating_add(1) } else { 0 };
        let new = self.stamp.replace(p.stamp) != Some(p.stamp);
        if jump && self.jumps < 32 {
            self.spoil();
            if new {
                self.wait();
            }
        }
        if new {
            self.end(give);
            self.open = false;
        }
        self.add(bare(p.body), give);
        if p.last && self.marks && self.unit.slices {
            self.ended = Some(p.stamp);
            self.end(give);
        }
    }

    fn spoil(&mut self) {
        self.unit.broken = true;
        self.open = false;
        if self.unit.kept || !self.unit.slices {
            self.wait();
        }
    }

    fn add(&mut self, b: &[u8], give: Give) {
        match (self.codec, b) {
            (Codec::H264, [h, rest @ ..]) => match (h & 31, rest) {
                (24, _) => self.several(rest, give),
                (28, [f, data @ ..]) => self.piece(f & 0x80 != 0, &[h & 0xe0 | f & 31], data, give),
                (28, _) => self.spoil(),
                (0 | 25..=27 | 29.., _) => {}
                _ => self.whole(b, give),
            },
            (Codec::H265, [h, layer, rest @ ..]) => match (h >> 1 & 63, rest) {
                (48, _) => self.several(rest, give),
                (49, [f, data @ ..]) => self.piece(f & 0x80 != 0, &[h & 0x81 | (f & 63) << 1, *layer], data, give),
                (49, _) => self.spoil(),
                (50.., _) => {}
                _ => self.whole(b, give),
            },
            _ => {}
        }
    }

    fn several(&mut self, mut b: &[u8], give: Give) {
        while let [a, c, rest @ ..] = b {
            let Some((nal, rest)) = rest.split_at_checked(u16::from_be_bytes([*a, *c]) as usize) else { return self.spoil() };
            if !nal.is_empty() {
                self.whole(nal, give);
            }
            b = rest;
        }
    }

    fn whole(&mut self, nal: &[u8], give: Give) {
        let n = self.begin(nal, give);
        self.append(&START);
        match self.prompt(nal) {
            Some(own) => self.append(&own),
            None => self.append(nal),
        }
        if n.sets && self.order == Order::Mixed {
            self.order = Order::AsSaid;
        }
        self.open = false;
    }

    fn prompt(&self, nal: &[u8]) -> Option<Vec<u8>> {
        let ours = self.codec == Codec::H264 && self.order == Order::AsSent && nal[0] & 31 == 7;
        if ours { sps::prompt(nal) } else { None }
    }

    fn piece(&mut self, start: bool, head: &[u8], data: &[u8], give: Give) {
        if start {
            self.begin(&[head, &data[..data.len().min(1)]].concat(), give);
            self.append(&START);
            self.append(head);
            self.open = true;
        }
        if self.open {
            self.append(data);
        } else {
            self.spoil();
        }
    }

    fn begin(&mut self, nal: &[u8], give: Give) -> Nal {
        let n = Nal::of(self.codec, nal);
        if n.slice && n.first && self.unit.slices {
            self.end(give);
        }
        if n.slice && !n.first && !self.unit.slices {
            self.marks &= self.ended != self.stamp;
            self.spoil();
        }
        self.unit.slices |= n.slice;
        self.unit.kept |= n.slice && n.kept;
        self.unit.key |= n.key;
        self.unit.sets |= n.sets;
        if n.between && self.order == Order::AsSent {
            self.order = Order::Mixed;
        }
        n
    }

    fn append(&mut self, bytes: &[u8]) {
        if self.unit.bytes.len() + bytes.len() > LARGEST {
            self.unit.bytes = vec![];
            self.spoil();
        }
        self.unit.bytes.extend_from_slice(bytes);
    }

    fn end(&mut self, give: Give) {
        if !self.unit.slices && !self.unit.broken {
            return;
        }
        let mut u = std::mem::take(&mut self.unit);
        let key = u.key || u.sets;
        let early = self.order == Order::Mixed && !u.kept;
        if u.slices && !u.broken && !early && (key || self.waiting == 0) {
            self.waiting = 0;
            if key && !u.sets && !self.sets.is_empty() {
                let sets = self.sets.iter().flat_map(|s| [&START[..], &self.prompt(s).unwrap_or(s.clone())].concat());
                give(&sets.chain(u.bytes.iter().copied()).collect::<Vec<u8>>());
                self.order = if self.order == Order::Mixed { Order::AsSaid } else { self.order };
            } else {
                give(&u.bytes);
            }
        }
        self.waiting = self.waiting.saturating_sub(1);
        u.bytes.clear();
        self.unit.bytes = u.bytes;
    }
}

#[cfg(test)]
#[path = "rtp_tests.rs"]
mod tests;
