use super::*;

const HBR: [u16; 3] = [13, 3, 3];

fn cut(units: &mut Units, stamp: u32, bits: [u16; 3], body: &[u8]) -> Vec<Vec<u8>> {
    let mut all = vec![];
    units.cut(&Packet { payload: 97, last: true, seq: 0, stamp, body }, bits, &mut |u| all.push(u.to_vec()));
    all
}

fn body(sizes: &[u16], data: &[u8]) -> Vec<u8> {
    let heads = sizes.iter().flat_map(|s| (s << 3).to_be_bytes());
    (sizes.len() as u16 * 16).to_be_bytes().into_iter().chain(heads).chain(data.iter().copied()).collect()
}

fn read(name: &str, clock: u32, count: u16, set: &[(&str, &'static str)]) -> Option<(Kind, u32, u16)> {
    Audio::of(name, clock, count, |k| set.iter().find(|(n, _)| *n == k).map(|(_, v)| *v))
}

#[test]
fn telephone_sound_is_read_as_the_tables_say() {
    let all = [(0x00, -32_124), (0x80, 32_124), (0xff, 0), (0x7f, 0), (0xfe, 8), (0x7e, -8), (0xf0, 120), (0xef, 132), (0xe0, 372)];
    for (b, v) in all {
        assert_eq!((ulaw(b) * 32_768.) as i32, v, "{b:02x}");
    }
    let all = [(0xd5, 8), (0x55, -8), (0xd4, 24), (0xaa, 32_256), (0x2a, -32_256), (0x80, 5504), (0x00, -5504), (0x81, 5248)];
    for (b, v) in all {
        assert_eq!((alaw(b) * 32_768.) as i32, v, "{b:02x}");
    }
}

#[test]
fn a_packet_may_hold_several_units() {
    let mut u = Units::default();
    assert_eq!(cut(&mut u, 0, HBR, &body(&[2, 3], &[1, 2, 3, 4, 5])), [vec![1, 2], vec![3, 4, 5]]);
    assert_eq!(
        cut(&mut u, 0, HBR, &body(&[2, 0, 1], &[1, 2, 3, 9])),
        [vec![1, 2], vec![3]],
        "an empty unit and what is left over are ignored"
    );
    assert_eq!(cut(&mut u, 0, [6, 2, 2], &[0, 16, 1 << 2, 2 << 2, 7, 8, 9]), [vec![7], vec![8, 9]], "the low rate mode has short heads");
    assert_eq!(cut(&mut u, 0, [8, 0, 0], &[0, 16, 1, 2, 7, 8, 9]), [vec![7], vec![8, 9]]);
}

#[test]
fn a_unit_may_come_in_several_packets() {
    let mut u = Units::default();
    assert!(cut(&mut u, 5, HBR, &body(&[5], &[1, 2])).is_empty());
    assert!(cut(&mut u, 5, HBR, &body(&[5], &[3, 4])).is_empty());
    assert_eq!(cut(&mut u, 5, HBR, &body(&[5], &[5])), [[1, 2, 3, 4, 5]]);
    assert!(cut(&mut u, 6, HBR, &body(&[5], &[1, 2])).is_empty());
    assert!(cut(&mut u, 7, HBR, &body(&[5], &[3, 4])).is_empty(), "two halves of different units make none");
    assert_eq!(cut(&mut u, 8, HBR, &body(&[1], &[9])), [[9]]);
}

#[test]
fn lies_about_the_sizes_do_no_harm() {
    let mut u = Units::default();
    for b in [&[][..], &[0], &[0, 16], &[255, 255, 1, 2, 3], &[0, 0, 1, 2], &[0, 16, 0, 0, 7], &[0, 1, 255, 1], &[0, 16, 255, 255, 1]] {
        assert!(cut(&mut u, 1, HBR, b).is_empty(), "{b:?}");
    }
    for seed in 0..30_000u32 {
        let b: Vec<u8> = (0..seed % 40).map(|i| (seed.wrapping_mul(2_654_435_761).rotate_left(i * 5) >> 7) as u8).collect();
        let bits = [HBR, [16, 16, 16], [1, 0, 0], [6, 2, 2]][seed as usize % 4];
        cut(&mut u, seed / 3, bits, &b);
        assert!(u.part.len() < 65_536 + 40);
    }
}

#[test]
fn the_rate_and_the_channels_of_aac_come_from_its_settings() {
    let set = |config| [("config", config), ("sizelength", "13"), ("indexlength", "3"), ("indexdeltalength", "3")];
    let aac = |config: Vec<u8>, rate, channels| Some((Kind::Aac { config, bits: HBR }, rate, channels));
    assert_eq!(read("MPEG4-GENERIC", 8000, 1, &set("1410")), aac(vec![0x14, 0x10], 16_000, 2), "not from the line above");
    assert_eq!(read("MPEG4-GENERIC", 48_000, 2, &set("1190")), aac(vec![0x11, 0x90], 48_000, 2));
    assert_eq!(read("MPEG4-GENERIC", 16_000, 1, &set("")), aac(vec![0x14, 0x08], 16_000, 1), "made up when the camera gives none");
    assert_eq!(read("MPEG4-GENERIC", 44_100, 2, &set("")), aac(vec![0x12, 0x10], 44_100, 2));
    let odd = ((2u64 << 32 | 15 << 28 | 22_050 << 4 | 1) << 3).to_be_bytes()[3..].to_vec();
    assert_eq!(core(&odd), Some((22_050, 1)), "a rate written in full");
    assert_eq!((core(&[]), core(&[0x17, 0x08])), (Some((96_000, 0)), None));
}

#[test]
fn sound_we_cannot_play_is_left_out() {
    assert_eq!(read("PCMU", 8000, 1, &[]), Some((Kind::Ulaw, 8000, 1)));
    assert_eq!(read("PCMA", 16_000, 2, &[]), Some((Kind::Alaw, 16_000, 2)));
    for (name, clock, count) in [("OPUS", 48_000, 2), ("G726-32", 8000, 1), ("MP4A-LATM", 16_000, 1), ("", 8000, 1)] {
        assert_eq!(read(name, clock, count, &[]), None, "{name}");
    }
    assert_eq!((read("PCMA", 0, 1, &[]), read("PCMA", 8000, 6, &[]), read("PCMA", 8000, 0, &[])), (None, None, None));
    let aac = |bits, config| read("MPEG4-GENERIC", 16_000, 1, &[("sizelength", bits), ("config", config)]);
    assert!(aac("13", "1408").is_some() && aac("", "1408").is_none() && aac("0", "1408").is_none() && aac("17", "1408").is_none());
    assert_eq!((aac("13", "1400"), aac("13", "1430")), (None, None), "no channel, six channels");
}
