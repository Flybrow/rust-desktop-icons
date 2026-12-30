use super::*;

const SPS: &[u8] = &[0x67, 1, 2];
const PPS: &[u8] = &[0x68, 3];
const IDR: &[u8] = &[0x65, 0x88, 4, 5, 6, 7];
const P: &[u8] = &[0x41, 0x9a, 8, 9, 10];
const SPARE: &[u8] = &[0x01, 0x9b, 11, 12];

struct Feed {
    unpack: Unpack,
    seq: u16,
    out: Vec<Vec<u8>>,
}

fn feed(codec: Codec) -> Feed {
    Feed { unpack: Unpack::new(codec, 96, vec![]), seq: 65_530, out: vec![] }
}

fn packet(seq: u16, stamp: u32, last: bool, body: &[u8]) -> Vec<u8> {
    [&[0x80, 96 | (last as u8) << 7][..], &seq.to_be_bytes(), &stamp.to_be_bytes(), &[0; 4], body].concat()
}

impl Feed {
    fn send(&mut self, stamp: u32, last: bool, body: &[u8]) -> usize {
        let p = packet(self.seq, stamp, last, body);
        self.seq = self.seq.wrapping_add(1);
        self.unpack.push(&p, &mut |u| self.out.push(u.to_vec()));
        self.out.len()
    }

    fn lose(&mut self) {
        self.seq = self.seq.wrapping_add(1);
    }

    fn key(&mut self, stamp: u32) -> usize {
        self.send(stamp, false, SPS);
        self.send(stamp, false, PPS);
        self.send(stamp, true, IDR)
    }
}

fn unit(nals: &[&[u8]]) -> Vec<u8> {
    nals.iter().flat_map(|n| [&START, *n].concat()).collect()
}

fn pieces(nal: &[u8], head: usize, kind: u8, size: usize) -> Vec<Vec<u8>> {
    let real = if head == 1 { nal[0] & 31 } else { nal[0] >> 1 & 63 };
    let data: Vec<&[u8]> = nal[head..].chunks(size).collect();
    let front = if head == 1 { vec![nal[0] & 0xe0 | kind] } else { vec![nal[0] & 0x81 | kind << 1, nal[1]] };
    let flag = |i: usize| if i == 0 { 0x80 } else { 0 } | if i + 1 == data.len() { 0x40 } else { 0 };
    data.iter().enumerate().map(|(i, d)| [&front[..], &[flag(i) | real], d].concat()).collect()
}

#[test]
fn packets_become_whole_pictures() {
    let mut f = feed(Codec::H264);
    assert_eq!(f.key(1000), 1);
    let parts = pieces(P, 1, 28, 2);
    assert_eq!(parts.len(), 2);
    assert_eq!(f.send(4000, false, &parts[0]), 1);
    assert_eq!(f.send(4000, true, &parts[1]), 2, "given as soon as the last packet is there");
    let mut both = vec![0x78];
    for n in [SPS, PPS] {
        both.extend([&(n.len() as u16).to_be_bytes()[..], n].concat());
    }
    f.send(7000, false, &both);
    f.send(7000, true, IDR);
    assert_eq!(f.out, [unit(&[SPS, PPS, IDR]), unit(&[P]), unit(&[SPS, PPS, IDR])]);
}

#[test]
fn an_h265_picture_is_put_together_the_same_way() {
    let (vps, sps, pps, idr, p) = ([0x40, 1, 1], [0x42, 1, 2], [0x44, 1, 3], [0x26, 1, 0xaf, 4, 5, 6], [0x02, 1, 0xd0, 7, 8]);
    let mut f = feed(Codec::H265);
    let sets: Vec<u8> = [&vps, &sps, &pps].iter().flat_map(|n| [&3u16.to_be_bytes()[..], &n[..]].concat()).collect();
    f.send(0, false, &[&[0x60, 1], &sets[..]].concat());
    let parts = pieces(&idr, 2, 49, 3);
    f.send(0, false, &parts[0]);
    f.send(0, true, &parts[1]);
    f.send(3000, true, &p);
    assert_eq!(f.out, [unit(&[&vps, &sps, &pps, &idr]), unit(&[&p])]);
}

#[test]
fn a_lost_packet_drops_the_damaged_picture_and_waits_for_a_key_frame() {
    let mut f = feed(Codec::H264);
    f.key(0);
    let parts = pieces(P, 1, 28, 1);
    f.send(1, false, &parts[0]);
    f.lose();
    f.send(1, false, &parts[2]);
    assert_eq!(f.send(1, true, &parts[3]), 1, "the damaged picture is not given");
    assert_eq!(f.send(2, true, P), 1, "nor the ones built on it");
    assert_eq!(f.key(3), 2);
    assert_eq!(f.send(4, true, P), 3);
    f.lose();
    assert_eq!(f.send(5, true, P), 3, "a whole picture is missing");
    assert_eq!(f.key(6), 4);
}

#[test]
fn a_key_frame_right_after_a_loss_is_shown() {
    let mut f = feed(Codec::H264);
    f.key(0);
    f.send(1, false, &pieces(P, 1, 28, 1)[0]);
    f.lose();
    assert_eq!(f.key(2), 2);
    let parts = pieces(IDR, 1, 28, 2);
    f.lose();
    f.send(3, false, &parts[1]);
    assert_eq!(f.send(3, true, &parts[2]), 2, "but not when its own beginning is missing");
}

#[test]
fn losing_a_picture_nothing_is_built_on_costs_only_that_picture() {
    let mut f = feed(Codec::H264);
    f.key(0);
    let parts = pieces(SPARE, 1, 28, 1);
    f.send(1, false, &parts[0]);
    f.lose();
    assert_eq!(f.send(1, true, &parts[2]), 1);
    assert_eq!(f.send(2, true, P), 2);
}

#[test]
fn without_a_marker_the_next_timestamp_ends_the_picture() {
    let mut f = feed(Codec::H264);
    for n in [SPS, PPS, IDR] {
        f.send(1, false, n);
    }
    assert_eq!(f.send(2, false, P), 1);
    assert_eq!(f.send(3, false, P), 2);
}

#[test]
fn a_marker_on_every_slice_is_no_longer_believed() {
    let (one, two) = ([0x41, 0x9a, 1], [0x41, 0x1a, 2]);
    let mut f = feed(Codec::H264);
    f.key(0);
    f.send(1, true, &one);
    f.send(1, true, &two);
    f.send(2, true, SPS);
    f.send(2, true, &[0x65, 0x88, 1]);
    f.send(2, true, &[0x65, 0x08, 2]);
    f.send(3, true, &one);
    f.send(3, true, &two);
    f.send(4, true, &one);
    assert_eq!(f.out[2..], [unit(&[SPS, &[0x65, 0x88, 1], &[0x65, 0x08, 2]]), unit(&[&one, &two])]);
}

#[test]
fn a_clock_that_stands_still_does_not_glue_pictures() {
    let mut f = feed(Codec::H264);
    f.key(0);
    f.send(0, false, P);
    f.send(0, false, P);
    assert_eq!(f.send(0, true, P), 4);
}

#[test]
fn a_marker_on_the_parameter_sets_does_not_cut_the_key_frame() {
    let mut f = feed(Codec::H264);
    f.send(1, true, SPS);
    f.send(2, true, PPS);
    f.send(3, true, IDR);
    assert_eq!(f.out, [unit(&[SPS, PPS, IDR])]);
}

#[test]
fn a_key_frame_without_parameter_sets_gets_those_of_the_description() {
    let mut f = feed(Codec::H264);
    f.unpack.sets = vec![SPS.to_vec(), PPS.to_vec()];
    f.send(1, true, IDR);
    f.send(2, true, P);
    f.key(3);
    assert_eq!(f.out, [unit(&[SPS, PPS, IDR]), unit(&[P]), unit(&[SPS, PPS, IDR])]);
}

#[test]
fn nothing_is_shown_before_a_key_frame_but_not_for_ever() {
    let mut f = feed(Codec::H264);
    for i in 0..PATIENCE {
        assert_eq!(f.send(i, true, P), 0);
    }
    assert_eq!(f.send(PATIENCE, true, P), 1, "a stream may never send one");
    let mut f = feed(Codec::H264);
    f.send(1, false, &[0x06, 6, 1, 0x80]);
    assert_eq!(f.send(1, true, P), 1, "a recovery point is as good");
}

#[test]
fn counters_that_never_follow_each_other_are_ignored() {
    let mut f = feed(Codec::H264);
    for i in 0..40 {
        for n in [SPS, PPS, IDR] {
            f.seq = f.seq.wrapping_add(7);
            f.send(i, n == IDR, n);
        }
    }
    assert_eq!(f.out.len(), 40 - 11, "the first jumps count as losses, then it is the camera that cannot count");
}

#[test]
fn padding_and_extensions_are_cut_off() {
    let head = [0xb1, 96, 0, 7, 0, 0, 0, 9, 0, 0, 0, 0, 1, 1, 1, 1, 0xbe, 0xde, 0, 1, 2, 2, 2, 2];
    let b = [&head[..], &[0x41, 5, 0, 0, 3]].concat();
    assert_eq!(Packet::parse(&b), Some(Packet { payload: 96, last: false, seq: 7, stamp: 9, body: &[0x41, 5] }));
    for n in 0..b.len() {
        Packet::parse(&b[..n]);
    }
    assert_eq!(Packet::parse(&[&head[..12], &[0; 4]].concat()), None, "an extension that is not there");
    assert_eq!(Packet::parse(&[&[0xa0], &head[1..12], &[200]].concat()), None, "more padding than packet");
    assert_eq!(Packet::parse(&[&[0x40], &head[1..12], &[1]].concat()), None, "not this version");
}

#[test]
fn start_codes_inside_packets_are_taken_away() {
    let mut f = feed(Codec::H264);
    f.send(1, false, &unit(&[SPS]));
    f.send(1, true, &unit(&[IDR])[1..]);
    assert_eq!(f.out, [unit(&[SPS, IDR])]);
}

#[test]
fn nonsense_never_harms() {
    for codec in [Codec::H264, Codec::H265] {
        let (mut f, mut x) = (feed(codec), 12345u32);
        for i in 0..60_000u32 {
            let body: Vec<u8> = (0..i % 9)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (x >> 16) as u8
                })
                .collect();
            if x & 0x1f00 == 0 {
                f.lose();
            }
            f.send(i / 5, x & 0x300_0000 == 0, &body);
        }
        f.out.clear();
    }
    let mut f = feed(Codec::H264);
    f.send(1, false, SPS);
    f.send(1, false, &pieces(&vec![0x65; 60_000], 1, 28, 59_999)[0]);
    for _ in 0..200 {
        f.send(1, false, &[&[0x7c, 5], &vec![1; 60_000][..]].concat());
    }
    assert!(f.unpack.unit.bytes.len() <= LARGEST);
    assert_eq!(f.send(1, true, &[0x7c, 0x45, 1]), 0, "a picture without end is dropped");
}
