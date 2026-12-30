use super::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, StructuredStorage::CreateStreamOnHGlobal};

fn jpeg(mark: u8) -> Vec<u8> {
    let table = [&[0xff, 0xdb, 0, 5][..], &[0xff, 0xd9, mark]].concat();
    let size = [0xff, 0xc0, 0, 11, 8, 0, 60, 0, 80, 1, 1, 0x11, 0];
    let scan = [0xff, 0xda, 0, 4, 0xff, 0xd9, 1, 2, 0xff, 0, 0xff, 0xd3, mark, 0xff, 0xd9];
    [&[0xff, 0xd8][..], &table, &size, &scan].concat()
}

fn cut(bytes: &[u8], step: usize) -> Vec<Vec<u8>> {
    let (mut c, mut out) = (Cutter::default(), vec![]);
    for b in bytes.chunks(step) {
        c.push(b);
        while let Some(p) = c.next() {
            out.push(p.to_vec());
        }
    }
    out
}

fn part(before: &str, mark: u8, after: &str) -> Vec<u8> {
    [before.as_bytes(), &jpeg(mark), after.as_bytes()].concat()
}

#[test]
fn pictures_are_found_between_any_boundaries() {
    let ways = [
        ("--frame\r\nContent-Type: image/jpeg\r\nContent-Length: 39\r\n\r\n", "\r\n"),
        ("--frame\nContent-type: image/jpeg\n\n", ""),
        ("\r\n----myboundary--\r\nX-Timestamp: 1.5\r\n\r\n", "\r\n\r\n"),
        ("--a\r\ncontent-length: 7\r\n\r\n", "\r\n--a"),
        ("", ""),
        ("27\r\n", "\r\n0\r\n\r\n"),
    ];
    for (before, after) in ways {
        let all: Vec<u8> = (1..=5).flat_map(|m| part(before, m, after)).collect();
        for step in [1, 2, 3, 7, 64, 100_000] {
            assert_eq!(cut(&all, step), (1..=5).map(jpeg).collect::<Vec<_>>(), "{before:?} {step}");
        }
    }
}

#[test]
fn a_picture_is_given_with_its_last_byte() {
    let mut c = Cutter::default();
    let whole = part("--x\r\n\r\n", 1, "");
    c.push(&whole[..whole.len() - 1]);
    assert_eq!(c.next(), None);
    c.push(&whole[whole.len() - 1..]);
    assert_eq!(c.next(), Some(&jpeg(1)[..]));
}

#[test]
fn a_picture_cut_short_does_not_swallow_the_next_one() {
    let half = &jpeg(1)[..30];
    let all = [half, b"\r\n--x\r\n\r\n", &jpeg(2), &[0xff, 0xd8, 0xff, 0xd8], &jpeg(3)].concat();
    let found = cut(&all, 11);
    assert_eq!((found.len(), &found[1], found.last()), (5, &jpeg(2), Some(&jpeg(3))));
    assert_eq!(size(&found[2]), None, "scraps have no size and are not shown");
}

#[test]
fn nonsense_neither_harms_nor_piles_up() {
    let mut x = 1u32;
    let mut noise = |n: usize| -> Vec<u8> {
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                if x >> 30 == 0 { 0xff } else { (x >> 16) as u8 | 0xc0 }
            })
            .collect()
    };
    for step in [1, 5, 1000] {
        for p in cut(&noise(50_000), step) {
            size(&p);
        }
    }
    let mut c = Cutter::default();
    for _ in 0..300 {
        c.push(&[b'x'; 60_000]);
        assert!(c.next().is_none() && c.buf.len() - c.from < 4);
    }
    c.push(&jpeg(1)[..34]);
    for _ in 0..300 {
        c.push(&[1; 60_000]);
        assert!(c.next().is_none() && c.buf.len() <= LARGEST);
    }
    assert_eq!(cut(&[0xff, 0xd8, 0xff].repeat(20_000), 60_000).len(), 19_999);
}

#[test]
fn the_size_is_read_without_decoding() {
    assert_eq!(size(&jpeg(1)), Some((80, 60)));
    for n in 0..jpeg(1).len() {
        size(&jpeg(1)[..n]);
    }
    assert_eq!(size(&[0xff, 0xd8, 0xff, 0xc0, 0, 11, 8, 0, 0, 0, 0, 1]), None);
}

fn halves(w: u32, h: u32) -> Vec<u8> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
        let s = CreateStreamOnHGlobal(Default::default(), true).unwrap();
        let e = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).unwrap();
        e.Initialize(&s, WICBitmapEncoderNoCache).unwrap();
        let mut f = None;
        e.CreateNewFrame(&mut f, std::ptr::null_mut()).unwrap();
        let f = f.unwrap();
        f.Initialize(None).unwrap();
        f.SetSize(w, h).unwrap();
        f.SetPixelFormat(&mut GUID_WICPixelFormat24bppBGR.clone()).unwrap();
        let px: Vec<u8> = (0..w * h).flat_map(|i| if i % w < w / 2 { [0, 0, 255] } else { [255, 0, 0] }).collect();
        f.WritePixels(h, w * 3, &px).unwrap();
        f.Commit().unwrap();
        e.Commit().unwrap();
        let mut n = 0;
        s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_END, Some(&mut n)).unwrap();
        s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None).unwrap();
        let mut out = vec![0; n as usize];
        s.Read(out.as_mut_ptr() as _, n as u32, None).unwrap();
        out
    }
}

#[test]
fn the_asked_part_is_drawn_at_the_asked_size() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (b, own) = (halves(320, 240), (320, 240));
    assert_eq!((size(&b), cut(&b, 1000)), (Some(own), vec![b.clone()]));
    let near = |p: u32, r: i32, b: i32| ((p >> 16 & 255) as i32 - r).abs() < 6 && ((p & 255) as i32 - b).abs() < 6 && p >> 24 == 255;
    let px = pixels(&b, own, [0., 0., 1., 1.], (40, 30)).unwrap();
    assert!(px.len() == 1200 && near(px[600], 255, 0) && near(px[639], 0, 255));
    let px = pixels(&b, own, [0.5, 0.25, 1., 0.75], (400, 100)).unwrap();
    assert!(px.len() == 40_000 && near(px[8], 0, 255) && near(px[39_999], 0, 255));
    let px = pixels(&b, own, [0.25, 0., 0.75, 1.], (10, 10)).unwrap();
    assert!(near(px[3], 255, 0) && near(px[6], 0, 255));
    assert!(pixels(&b[..100], own, [0., 0., 1., 1.], (10, 10)).is_err());
    assert_eq!(pixels(&b, own, [9., f32::NAN, -1., 0.], (3, 3)).map(|p| p.len()), Ok(9));
}
