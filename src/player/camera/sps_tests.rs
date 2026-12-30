use super::{
    super::{decode::Codec, rtp::Unpack},
    *,
};
use crate::domain::codes::{hex, unhex};

const SILENT: &str = "6764001fac2cac05005b90";
const LATE: &str = "6764001fac2cac05005bb0110000030001000003003c0da0884538";

fn nal(bits: &str) -> Vec<u8> {
    let bits: Vec<u8> = bits.bytes().filter(|b| *b != b' ').map(|b| b - b'0').collect();
    let whole = bits.chunks(8).map(|c| c.iter().chain(&[0; 8]).take(8).fold(0, |v, b| v << 1 | b));
    std::iter::once(0x67).chain(whole).collect()
}

#[test]
fn a_stream_that_says_nothing_about_order_is_told_not_to_wait() {
    for (from, to) in [
        (SILENT, "6764001fac2cac05005ba01b41108dc0"),
        ("6764001fac2cac05005bb0110000030001000003003c04", "6764001fac2cac05005bb0110000030001000003003c0da08846e0"),
        (LATE, "6764001fac2cac05005bb0110000030001000003003c0da08846e0"),
    ] {
        let new = prompt(&unhex(from)).unwrap();
        assert_eq!(hex(&new), to);
        assert_eq!(prompt(&new), None);
    }
}

#[test]
fn one_that_says_it_is_in_order_is_left_alone() {
    assert_eq!(prompt(&unhex("6764001fac2b402802dd8088000003000800000301e06d044235")), None);
    assert_eq!(prompt(&unhex("6742c01f95b014016ec044000003000400000300f03682211b80")), None);
}

#[test]
fn every_optional_part_is_passed_over() {
    let ones = |n: usize| "1".repeat(n);
    let lists = format!("1 1{} 1000010001 0000000000", ones(16));
    let head = format!("01100100 01000000 00101000 1 00100 0 1 1 0 {lists} 1 010 0 1 1 011 1 1 00100 0 00100 00100 0 1 1 1 1111");
    let hints = format!("1 1{} 10 11011 1{} 1 1 1 1{}", ones(40), ones(24), ones(65));
    let buffers = format!("1 010 {} 110 110 {} 0 0 1", ones(8), ones(20));
    let all = format!("{head} {hints} {buffers}");
    assert_eq!(prompt(&nal(&format!("{all} 0 1"))), Some(nal(&format!("{all} 1 1 011 010 000010001 000010001 1 00100 1"))));
}

#[test]
fn the_size_of_the_picture_is_read() {
    for (codec, set, whole) in [
        (Codec::H264, "674d401695a0280bfe5c0440000003004000000783682211a8", Some((640, 368))),
        (Codec::H264, "674d401e95a02c049b011000000300100000030320da08846a", Some((704, 576))),
        (Codec::H264, SILENT, Some((1280, 720))),
        (Codec::H265, "420101014000000300b0000003000003005da00280802d172a4edcb9808080000032000005dc04", Some((1280, 720))),
        (Codec::H265, "420101014000000300b0000003000003005da00280", None),
        (Codec::H265, "4401c071844526c8", None),
        (Codec::H264, "68ee3c80", None),
        (Codec::H264, "", None),
    ] {
        assert_eq!(size(codec, &unhex(set)), whole, "{set}");
    }
}

#[test]
fn the_layers_of_an_h265_stream_are_passed_over() {
    let some = |n: usize| "01".repeat(n / 2);
    let number = |v: u32| format!("{}{v:b}", "0".repeat(v.ilog2() as usize));
    let layers = format!("11 01 {} {} {}", "00".repeat(6), some(96), some(8));
    let bits = format!("0000 010 1 {} {layers} 1 {} 0 {} {}", some(96), number(4), number(641), number(353));
    assert_eq!(size(Codec::H265, &[&[0x42, 1], &nal(&bits)[1..]].concat()), Some((640, 352)));
}

#[test]
fn nonsense_is_left_alone() {
    let whole = unhex(LATE);
    for n in 0..whole.len() - 6 {
        assert_eq!(prompt(&whole[..n]), None);
    }
    let mut x = 1u32;
    for n in 0..30_000 {
        let mut b: Vec<u8> = whole[..4 + n % 9].to_vec();
        b.extend((0..n % 40).map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (x >> 16) as u8 & (x >> 24) as u8
        }));
        if let Some(new) = prompt(&b) {
            assert_eq!(prompt(&new), None);
        }
    }
}

#[test]
fn pictures_sent_out_of_order_bring_the_first_settings_back() {
    let (sps, key, next, between) = (unhex(SILENT), [0x65, 0x88, 1], [0x41, 0x9a, 2], [0x01, 0x9e, 3]);
    let (new, mut out) = (prompt(&sps).unwrap(), vec![]);
    let mut u = Unpack::new(Codec::H264, 96, vec![sps.clone()]);
    for (n, b) in (0u8..).zip([&key[..], &next, &between, &next, &key, &between, &sps, &key]) {
        let last = 0x80 * (b != &sps[..]) as u8;
        u.push(&[&[0x80, 96 | last, 0, n, 0, 0, 0, if n > 6 { 6 } else { n }, 0, 0, 0, 0], b].concat(), &mut |unit| {
            out.push(unit.to_vec())
        });
    }
    let unit = |nals: &[&[u8]]| nals.iter().flat_map(|n| [&[0, 0, 0, 1], *n].concat()).collect::<Vec<u8>>();
    let whole = [unit(&[&new, &key]), unit(&[&next]), unit(&[&next]), unit(&[&sps, &key]), unit(&[&between]), unit(&[&sps, &key])];
    assert_eq!(out, whole);
}
