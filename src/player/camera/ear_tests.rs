use super::{super::show::Com, *};

const QUIET: [u8; 6] = [0, 0xc8, 0, 0x80, 0x23, 0x80];

fn ear(kind: Kind, rate: u32) -> Result<Ear> {
    Ear::new(&Audio { kind, payload: 97, control: String::new(), rate, channels: 1 })
}

fn packet(payload: u8, stamp: u32, body: &[u8]) -> Vec<u8> {
    [&[0x80, payload, 0, 0][..], &stamp.to_be_bytes(), &[0; 4], body].concat()
}

fn hear(ear: &mut Ear, packet: &[u8]) -> Vec<(Vec<f32>, u32, usize)> {
    let mut all = vec![];
    ear.hear(packet, &mut |pcm, rate, channels| all.push((pcm.to_vec(), rate, channels)));
    all
}

#[test]
fn telephone_sound_is_given_at_once_and_other_packets_left_out() {
    let mut e = ear(Kind::Ulaw, 16_000).unwrap();
    assert_eq!(hear(&mut e, &packet(97, 0, &[0x80, 0xff])), [(vec![32_124. / 32_768., 0.], 16_000, 1)]);
    assert!(hear(&mut e, &packet(13, 0, &[0x80])).is_empty() && hear(&mut e, &[0x80, 97]).is_empty());
    let mut e = ear(Kind::Alaw, 8000).unwrap();
    assert_eq!(hear(&mut e, &packet(97 | 0x80, 0, &[0xaa])), [(vec![32_256. / 32_768.], 8000, 1)]);
}

#[test]
fn every_unit_of_aac_gives_its_samples_whatever_came_before() {
    let _com = Com::new();
    let Ok(mut e) = ear(Kind::Aac { config: vec![0x14, 0x08], bits: [13, 3, 3] }, 16_000) else { return };
    let mut unit = |stamp: u32, data: &[u8]| hear(&mut e, &packet(97, stamp, &[&[0, 16, 0, (data.len() as u8) << 3], data].concat()));
    let good = |all: Vec<(Vec<f32>, u32, usize)>| {
        all.iter().map(|(pcm, rate, channels)| (pcm.len(), *rate, *channels, pcm.iter().any(|v| *v != 0.))).collect::<Vec<_>>()
    };
    for n in 0..20 {
        assert_eq!(good(unit(n, &QUIET)), [(1024, 16_000, 1, false)], "{n}");
    }
    for n in 0..500u32 {
        let noise: Vec<u8> = (0..n % 31).map(|i| (n.wrapping_mul(2_654_435_761).rotate_left(i * 7) >> 5) as u8).collect();
        assert!(unit(n, &noise).iter().all(|(pcm, ..)| pcm.len() <= 4096));
    }
    assert!((0..200).any(|n| good(unit(n, &QUIET)) == [(1024, 16_000, 1, false)]), "it hears well again");
}
