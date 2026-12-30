use super::decode::Codec;

struct Bits {
    all: Vec<u8>,
    at: usize,
}

impl Bits {
    fn of(nal: &[u8]) -> Bits {
        let mut zeros = 0;
        let coded = nal.iter().filter(|b| {
            let extra = zeros >= 2 && **b == 3;
            zeros = if **b == 0 { zeros + 1 } else { 0 };
            !extra
        });
        Bits { all: coded.flat_map(|b| (0..8).rev().map(move |i| b >> i & 1)).collect(), at: 0 }
    }

    fn take(&mut self, n: usize) -> Option<u32> {
        let v = self.all.get(self.at..self.at + n)?.iter().fold(0, |v, b| v << 1 | *b as u32);
        self.at += n;
        Some(v)
    }

    fn number(&mut self) -> Option<u32> {
        let zeros = self.all.get(self.at..)?.iter().take(32).take_while(|b| **b == 0).count();
        self.at += zeros;
        if zeros < 32 { Some(self.take(zeros + 1)? - 1) } else { None }
    }

    fn numbers(&mut self, count: usize) -> Option<()> {
        (0..count).try_for_each(|_| self.number().map(|_| ()))
    }

    fn list(&mut self, count: usize) -> Option<()> {
        let (mut last, mut next) = (8, 8);
        for _ in 0..count {
            if next != 0 {
                let v = self.number()? as i64;
                next = (last + if v & 1 == 1 { (v + 1) / 2 } else { -v / 2 }).rem_euclid(256);
            }
            last = if next == 0 { last } else { next };
        }
        Some(())
    }

    fn buffering(&mut self) -> Option<bool> {
        if self.take(1)? == 0 {
            return Some(false);
        }
        let count = self.number()?.min(31);
        self.take(8)?;
        for _ in 0..=count {
            self.numbers(2)?;
            self.take(1)?;
        }
        self.take(20).map(|_| true)
    }

    fn head(&mut self) -> Option<(u32, (u32, u32))> {
        let profile = self.take(24)? >> 16;
        self.number()?;
        if matches!(profile, 100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 134 | 135 | 138 | 139) {
            let chroma = self.number()?;
            self.take((chroma == 3) as usize)?;
            self.numbers(2)?;
            self.take(1)?;
            for i in 0..if self.take(1)? == 0 { 0 } else { 8 + 4 * (chroma == 3) as usize } {
                if self.take(1)? == 1 {
                    self.list(if i < 6 { 16 } else { 64 })?;
                }
            }
        }
        self.number()?;
        match self.number()? {
            0 => self.numbers(1)?,
            1 => {
                self.take(1)?;
                self.numbers(2)?;
                let count = self.number()?.min(255);
                self.numbers(count as usize)?;
            }
            _ => {}
        }
        let kept = self.number()?;
        self.take(1)?;
        let (across, down, whole) = (self.number()?, self.number()?, self.take(1)?);
        self.take(1 - whole as usize)?;
        self.take(1)?;
        let cut = self.take(1)? as usize;
        self.numbers(4 * cut)?;
        let blocks = |n: u32, each: u32| n.saturating_add(1).saturating_mul(each);
        Some((kept, (blocks(across, 16), blocks(down, 32 - 16 * whole))))
    }

    fn hints(&mut self) -> Option<()> {
        if self.take(1)? == 1 && self.take(8)? == 255 {
            self.take(32)?;
        }
        if self.take(1)? == 1 {
            self.take(1)?;
        }
        if self.take(1)? == 1 && self.take(5)? & 1 == 1 {
            self.take(24)?;
        }
        if self.take(1)? == 1 {
            self.numbers(2)?;
        }
        if self.take(1)? == 1 {
            self.take(65)?;
        }
        if self.buffering()? | self.buffering()? {
            self.take(1)?;
        }
        self.take(1).map(|_| ())
    }
}

pub fn size(codec: Codec, nal: &[u8]) -> Option<(u32, u32)> {
    match (codec, nal) {
        (Codec::H264, [7 | 0x27 | 0x47 | 0x67, rest @ ..]) => Some(Bits::of(rest).head()?.1),
        (Codec::H265, [0x42, _, rest @ ..]) => {
            let mut b = Bits::of(rest);
            let layers = b.take(7)? as usize & 7;
            b.take(97)?;
            let given = if layers > 0 { b.take(16)? as usize } else { 0 };
            for i in 0..layers {
                b.take(88 * (given >> (15 - 2 * i) & 1) + 8 * (given >> (14 - 2 * i) & 1))?;
            }
            b.number()?;
            if b.number()? == 3 {
                b.take(1)?;
            }
            Some((b.number()?, b.number()?))
        }
        _ => None,
    }
}

pub fn prompt(nal: &[u8]) -> Option<Vec<u8>> {
    let mut b = Bits::of(nal.get(1..)?);
    let kept = b.head()?.0.max(1);
    let mut out = if b.take(1)? == 1 {
        b.hints()?;
        let at = b.at;
        if b.take(1)? == 1 {
            b.take(1)?;
            b.numbers(4)?;
            if b.number()? == 0 && b.number()? <= kept {
                return None;
            }
        }
        b.all[..at].to_vec()
    } else {
        [&b.all[..b.at - 1], &[1, 0, 0, 0, 0, 0, 0, 0, 0]].concat()
    };
    out.extend([1, 1]);
    for v in [2, 1, 16, 16, 0, kept] {
        let digits = 32 - (v + 1).leading_zeros();
        out.extend((0..2 * digits - 1).rev().map(|i| ((v + 1) as u64 >> i & 1) as u8));
    }
    out.push(1);
    out.resize(out.len().next_multiple_of(8), 0);
    let (mut coded, mut zeros) = (vec![nal[0]], 0);
    for b in out.chunks(8).map(|c| c.iter().fold(0, |v, b| v << 1 | b)) {
        if zeros >= 2 && b <= 3 {
            coded.push(3);
            zeros = 0;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        coded.push(b);
    }
    Some(coded)
}

#[cfg(test)]
#[path = "sps_tests.rs"]
mod tests;
