use super::{
    super::tests::{Peer, Seen, door},
    *,
};
use std::{
    io::{Read, Write},
    thread,
};

const SDP: &str = "v=0\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:track1\r\n";
const KEY: &[u8] = &[0x65, 0x88, 1];
const NEXT: &[u8] = &[0x41, 0x9a, 2];

fn meet(login: Option<(&str, &str)>, enough: usize, script: impl FnOnce(&mut Peer) + Send + 'static) -> (Stop, Seen, Vec<String>) {
    visit(login, Seen { enough, ..Default::default() }, script)
}

fn visit(login: Option<(&str, &str)>, mut seen: Seen, script: impl FnOnce(&mut Peer) + Send + 'static) -> (Stop, Seen, Vec<String>) {
    let (door, url) = door("rtsp");
    let peer = thread::spawn(move || {
        let mut p = Peer::meet(&door);
        script(&mut p);
        p.asked
    });
    let link = Link::new().unwrap();
    let mut auth = Auth::new(login.map(|(u, p)| (u.into(), p.into())));
    let stop = watch(&url, &mut auth, &link, &mut seen);
    (stop, seen, peer.join().unwrap())
}

fn methods(asked: &[String]) -> Vec<&str> {
    asked.iter().map(|a| a.split(' ').next().unwrap()).collect()
}

#[test]
fn a_whole_visit_ends_with_a_goodbye() {
    let (stop, seen, asked) = meet(None, 2, |p| {
        p.answer("200 OK", "Public: OPTIONS, DESCRIBE\r\n", "");
        let base = "Content-Base: rtsp://127.0.0.1/other/\r\n";
        p.answer("200 OK", base, &format!("{SDP}m=audio 0 RTP/AVP 8\r\na=control:track2\r\n"));
        p.answer("200 OK", "Session: 77;timeout=30\r\nTransport: RTP/AVP/TCP;interleaved=4-5\r\n", "");
        p.answer("200 OK", "Session: 77\r\nTransport: RTP/AVP/TCP;interleaved=6-7\r\n", "");
        p.answer("200 OK", "", "");
        p.packet(6, 0, &[0xd5; 160]);
        p.packet(2, 0, &[0xd5; 160]);
        p.packet(0, 0, KEY);
        p.seq = 0;
        p.packet(4, 0, KEY);
        p.packet(4, 9, NEXT);
        p.hear();
    });
    assert_eq!((stop, seen.units.len()), (Stop::Gone, 2));
    assert_eq!((seen.voice.map(|v| v.payload), seen.sounds), (Some(8), 1));
    assert_eq!(methods(&asked), ["OPTIONS", "DESCRIBE", "SETUP", "SETUP", "PLAY", "TEARDOWN"]);
    assert!(asked[2].starts_with("SETUP rtsp://127.0.0.1/other/track1 RTSP/1.0\r\n") && asked[2].contains("interleaved=0-1"));
    assert!(asked[3].starts_with("SETUP rtsp://127.0.0.1/other/track2 RTSP/1.0\r\n") && asked[3].contains("interleaved=2-3"));
    assert!(asked[4].starts_with("PLAY rtsp://127.0.0.1/other/ ") && asked[3..].iter().all(|a| a.contains("\r\nSession: 77\r\n")));
}

#[test]
fn a_camera_that_refuses_its_sound_still_shows_its_picture() {
    let (stop, seen, asked) = meet(None, 1, |p| {
        p.until_play(&format!("{SDP}m=audio 0 RTP/AVP 0\r\na=control:track2\r\n"));
        p.answer("461 Unsupported Transport", "", "");
        p.answer("200 OK", "", "");
        p.packet(2, 0, &[0xff; 160]);
        p.packet(0, 0, KEY);
        p.hear();
    });
    assert_eq!((stop, seen.units.len(), seen.voice, seen.sounds), (Stop::Gone, 1, None, 0));
    assert_eq!(methods(&asked)[2..], ["SETUP", "SETUP", "PLAY", "TEARDOWN"]);
}

#[test]
fn a_camera_that_hangs_up_on_its_sound_is_visited_again_without_it() {
    let (door, url) = door("rtsp");
    let peer = thread::spawn(move || {
        let sdp = format!("{SDP}m=audio 0 RTP/AVP 0\r\na=control:track2\r\n");
        let mut p = Peer::meet(&door);
        p.until_play(&sdp);
        p.hear();
        let mut p = Peer::meet(&door);
        p.until_play(&sdp);
        p.answer("200 OK", "", "");
        p.packet(0, 0, KEY);
        p.hear();
        p.asked
    });
    let mut seen = Seen { enough: 1, ..Default::default() };
    let stop = watch(&url, &mut Auth::new(None), &Link::new().unwrap(), &mut seen);
    assert_eq!((stop, seen.units.len(), seen.voice), (Stop::Gone, 1, None));
    assert_eq!(methods(&peer.join().unwrap()), ["OPTIONS", "DESCRIBE", "SETUP", "PLAY", "TEARDOWN"]);
}

#[test]
fn pictures_that_come_before_the_answer_to_play_are_kept() {
    let (_, seen, _) = meet(None, 3, |p| {
        p.until_play(SDP);
        p.packet(0, 0, KEY);
        p.packet(0, 1, NEXT);
        p.answer("200 OK", "", "");
        p.packet(0, 2, NEXT);
        p.hear();
    });
    assert_eq!(seen.units.len(), 3);
}

#[test]
fn a_slow_pc_jumps_to_the_next_key_frame() {
    let (_, seen, _) = visit(None, Seen { enough: 0, slow: Duration::from_millis(50), ..Default::default() }, |p| {
        p.until_play(SDP);
        p.answer("200 OK", "", "");
        for n in 0..100 {
            p.packet(0, n, if n % 80 == 0 { KEY } else { NEXT });
        }
        thread::sleep(Duration::from_secs(2));
        p.packet(0, 100, KEY);
        p.packet(0, 101, NEXT);
    });
    let keys = seen.units.iter().enumerate().filter(|(_, u)| u.ends_with(KEY)).map(|(i, _)| i);
    let n = seen.units.len();
    assert!((5..60).contains(&n) && keys.eq([0, n - 3, n - 2]), "{n}");
}

#[test]
fn a_login_is_sent_once_asked_for_and_never_twice_when_refused() {
    let (stop, seen, asked) = meet(Some(("admin", "secret")), 1, |p| {
        p.answer("401 Unauthorized", "WWW-Authenticate: Basic realm=\"x\"\r\nWWW-Authenticate: Digest realm=\"x\", nonce=\"1\"\r\n", "");
        p.until_play(SDP);
        p.answer("200 OK", "", "");
        p.packet(0, 0, KEY);
        p.hear();
    });
    assert_eq!((stop, seen.units.len()), (Stop::Gone, 1));
    assert!(!asked[0].contains("Authorization") && asked[1..].iter().all(|a| a.contains("Authorization: Digest username=\"admin\"")));
    let (stop, _, asked) = meet(Some(("admin", "wrong")), 1, |p| {
        for n in 1..3 {
            p.answer("401 Unauthorized", &format!("WWW-Authenticate: Digest realm=\"x\", nonce=\"{n}\"\r\n"), "");
        }
    });
    assert_eq!((stop, asked.len()), (Stop::Refused, 2));
    assert_eq!(meet(None, 1, |p| _ = p.answer("401 Unauthorized", "WWW-Authenticate: Basic realm=\"x\"\r\n", "")).0, Stop::Refused);
    assert_eq!(meet(Some(("a", "b")), 1, |p| _ = p.answer("403 Forbidden", "", "")).0, Stop::Refused);
}

#[test]
fn the_connection_is_kept_alive_even_when_the_nonce_runs_out() {
    let (stop, _, asked) = meet(Some(("admin", "secret")), 1, |p| {
        p.answer("401 Unauthorized", "WWW-Authenticate: Digest realm=\"x\", nonce=\"1\"\r\n", "");
        p.answer("200 OK", "Public: DESCRIBE, GET_PARAMETER\r\n", "");
        p.answer("200 OK", "", SDP);
        p.answer("200 OK", "Session: 77;timeout=1\r\n", "");
        p.answer("200 OK", "", "");
        p.answer("401 Unauthorized", "WWW-Authenticate: Digest realm=\"x\", nonce=\"2\"\r\n", "");
        p.answer("501 Not Implemented", "", "");
        p.answer("200 OK", "", "");
        p.packet(0, 0, KEY);
        p.hear();
    });
    assert_eq!(stop, Stop::Gone);
    assert_eq!(methods(&asked)[5..], ["GET_PARAMETER", "GET_PARAMETER", "OPTIONS", "TEARDOWN"]);
    assert!(asked[5].contains("nonce=\"1\"") && asked[6].contains("nonce=\"2\"") && asked[7].contains("nc=") == asked[6].contains("nc="));
}

#[test]
fn what_the_camera_says_against_it_is_told() {
    let to = "rtsp://10.0.0.9/live";
    let (stop, ..) = meet(None, 1, move |p| {
        p.answer("404 Not Found", "", "");
        p.answer("302 Moved", &format!("Location: {to}\r\n"), "");
    });
    assert_eq!(stop, Stop::Moved(to.into()));
    let (stop, ..) = meet(None, 1, |p| {
        p.answer("200 OK", "", "");
        p.answer("404 Not Found", "", "");
    });
    assert_eq!(stop, Stop::Lost("DESCRIBE: 404 Not Found".into()));
    let (stop, ..) = meet(None, 1, |p| {
        p.answer("200 OK", "", "");
        p.answer("200 OK", "", "m=video 0 RTP/AVP 26\r\n");
    });
    assert_eq!(stop, Stop::Unsupported("JPEG".into()));
    assert!(matches!(meet(None, 1, |p| _ = p.hear()).0, Stop::Lost(why) if !why.is_empty()));
}

#[test]
fn bytes_that_should_not_be_there_are_passed_over() {
    let (_, seen, _) = meet(None, 3, |p| {
        p.until_play(SDP);
        p.answer("200 OK", "", "");
        p.packet(0, 0, KEY);
        p.out.write_all(b"\r\n\x01$\xff\xff\xff$ rubbish").unwrap();
        p.packet(0, 1, NEXT);
        p.say("ANNOUNCE rtsp://x RTSP/1.0\r\nCSeq: 9\r\nContent-Length: 3\r\n\r\n$$$");
        p.packet(9, 1, NEXT);
        p.seq -= 1;
        p.packet(0, 2, NEXT);
        p.hear();
    });
    assert_eq!(seen.units.len(), 3);
}

#[test]
fn an_answer_without_end_is_cut_short() {
    let (stop, ..) = meet(None, 1, |p| {
        p.hear();
        p.say("RTSP/1.0 200 OK\r\nCSeq: 1\r\nContent-Length: 99999999\r\n\r\n");
    });
    assert_eq!(stop, Stop::Lost("too long an answer".into()));
    let (stop, ..) = meet(None, 1, |p| {
        p.hear();
        p.say("RTSP/1.0 200 OK\r\nA: ");
        while p.out.write_all(&[b'x'; 1000]).is_ok() {}
    });
    assert_eq!(stop, Stop::Lost("too long an answer".into()));
}

#[test]
fn leaving_takes_a_moment_and_says_goodbye() {
    let (door, url) = door("rtsp");
    let link = Link::new().unwrap();
    thread::scope(|s| {
        let peer = s.spawn(|| {
            let mut p = Peer::meet(&door);
            p.until_play(SDP);
            p.answer("200 OK", "", "");
            thread::sleep(Duration::from_millis(100));
            let t = Instant::now();
            link.leave();
            let last = p.hear();
            let mut rest = vec![];
            p.lines.read_to_end(&mut rest).unwrap();
            (last, t.elapsed())
        });
        let stop = watch(&url, &mut Auth::new(None), &link, &mut Seen::default());
        let (last, took) = peer.join().unwrap();
        assert_eq!(stop, Stop::Gone);
        assert!(last.starts_with("TEARDOWN rtsp://127.0.0.1"), "{last}");
        assert!(took < Duration::from_millis(100), "{took:?}");
    });
}
