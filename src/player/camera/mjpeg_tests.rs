use super::{
    super::tests::{Seen, door, hear},
    *,
};
use std::{io::BufReader, io::Write, thread};

const MANY: &str = "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=--x\r\n";
const ONE: &str = "HTTP/1.0 200 OK\r\nContent-Type: image/jpeg\r\n\r\n";
const PLAIN: &[u8] = &[0xff, 0xd8, 0xff, 0xda, 0, 2, 1, 2, 3, 0xff, 0xd9];

fn meet(login: Option<(&str, &str)>, enough: usize, answers: Vec<Vec<Vec<u8>>>) -> (Stop, Seen, Vec<String>) {
    visit(login, Seen { enough, ..Default::default() }, answers)
}

fn visit(login: Option<(&str, &str)>, mut seen: Seen, answers: Vec<Vec<Vec<u8>>>) -> (Stop, Seen, Vec<String>) {
    let (door, url) = door("http");
    let peer = thread::spawn(move || {
        let visit = |answer: Vec<Vec<u8>>| {
            let mut out = door.accept().unwrap().0;
            let asked = hear(&mut BufReader::new(out.try_clone().unwrap()));
            for part in answer {
                let _ = out.write_all(&part);
                thread::sleep(Duration::from_millis(15));
            }
            asked
        };
        answers.into_iter().map(visit).collect()
    });
    let mut auth = Auth::new(login.map(|(u, p)| (u.into(), p.into())));
    let stop = watch(&url, &mut auth, &Link::new().unwrap(), &mut seen);
    (stop, seen, peer.join().unwrap())
}

fn text(s: &str) -> Vec<Vec<u8>> {
    vec![s.as_bytes().to_vec()]
}

fn stop(answer: &str) -> Stop {
    meet(None, 1, vec![text(answer)]).0
}

#[test]
fn every_picture_of_a_stream_is_given_without_waiting_for_the_next() {
    let part = [b"--x\r\nContent-Type: image/jpeg\r\nContent-Length: 11\r\n\r\n", PLAIN].concat();
    let answer = vec![format!("{MANY}\r\n").into_bytes(), part.clone(), b"\r\n".to_vec(), part.clone(), part];
    let begun = Instant::now();
    let (stop, seen, asked) = meet(None, 2, vec![answer]);
    assert_eq!((stop, seen.pictures.len(), seen.pictures[0].0.as_slice()), (Stop::Gone, 2, PLAIN));
    assert!(seen.pictures[1].1 - seen.pictures[0].1 > Duration::from_millis(20), "{:?}", begun.elapsed());
    assert!(asked[0].starts_with("GET /live HTTP/1.1\r\nHost: 127.0.0.1:") && !asked[0].contains("Authorization"));
}

#[test]
fn a_body_in_pieces_is_put_together() {
    let last: &[u8] = &[0xff, 0xd8, 0xff, 0xda, 0, 2, 9, 0xff, 0xd9];
    let body = [b"--x\r\n\r\n", PLAIN, b"\r\n--x\r\n\r\n", last].concat();
    for step in [1, 4, 9, 100] {
        let pieces = body.chunks(step).flat_map(|c| [format!("{:X};a=b\r\n", c.len()).as_bytes(), c, b"\r\n"].concat());
        let sent: Vec<u8> = pieces.chain(*b"0\r\n\r\n").collect();
        let head = format!("{MANY}Transfer-Encoding: Chunked\r\n\r\n").into_bytes();
        for cut in [1, 8, 30] {
            let answer = [vec![head.clone()], sent.chunks(sent.len().div_ceil(cut)).map(<[u8]>::to_vec).collect()].concat();
            let all = if cut == 1 { &[last][..] } else { &[PLAIN, last] };
            let (_, seen, _) = meet(None, all.len(), vec![answer]);
            assert_eq!(seen.pictures.iter().map(|p| &p.0[..]).collect::<Vec<_>>(), all, "{step} {cut}: only the newest is shown");
        }
    }
    assert_eq!(stop(&format!("{MANY}Transfer-Encoding: chunked\r\n\r\nzz\r\n")), Stop::Lost("odd chunk".into()));
    assert_eq!(stop(&format!("{MANY}Transfer-Encoding: chunked\r\n\r\n{}", "1".repeat(2000))), Stop::Lost("odd chunk".into()));
}

#[test]
fn a_slow_pc_leaves_out_what_it_could_not_show_in_time() {
    let part = |n: u8| [b"--x\r\n\r\n", &PLAIN[..6], &[n], &PLAIN[9..]].concat();
    let late = (2..200).flat_map(part).collect();
    let answer = [vec![format!("{MANY}\r\n").into_bytes(), part(1), late], vec![vec![]; 40], vec![part(200)]].concat();
    let (_, seen, _) = visit(None, Seen { enough: 2, slow: Duration::from_millis(300), ..Default::default() }, vec![answer]);
    assert_eq!(seen.pictures.iter().map(|p| p.0[6]).collect::<Vec<_>>(), [1, 200]);
}

#[test]
fn a_single_picture_is_asked_again_every_second() {
    let answer = || vec![ONE.into(), PLAIN.to_vec()];
    let login = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"x\", nonce=\"1\", qop=\"auth\"\r\n\r\n";
    let begun = Instant::now();
    let (stop, seen, asked) = meet(Some(("admin", "secret")), 2, vec![text(login), answer(), answer()]);
    assert_eq!((stop, seen.pictures.len(), asked.len()), (Stop::Gone, 2, 3));
    let second = seen.pictures[1].1 - begun;
    assert!(second >= AGAIN && second < AGAIN * 2, "{second:?}");
    assert!(asked[1].contains("nc=00000001") && asked[2].contains("nc=00000002"), "the login goes with the next question at once");
}

#[test]
fn a_wrong_login_is_not_tried_again() {
    let no = || text("HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\r\n");
    let (stop, _, asked) = meet(Some(("admin", "wrong")), 1, vec![no(), no()]);
    assert_eq!((stop, asked.len()), (Stop::Refused, 2));
    assert!(asked[1].contains("Authorization: Basic YWRtaW46d3Jvbmc=\r\n"));
    assert_eq!(meet(None, 1, vec![no()]).0, Stop::Refused);
}

#[test]
fn answers_without_pictures_are_told_apart() {
    assert_eq!(stop("HTTP/1.1 302 Found\r\nLocation: /other\r\n\r\n"), Stop::Moved("/other".into()));
    assert_eq!(stop("HTTP/1.1 404 Not Found\r\n\r\n"), Stop::Lost("404 Not Found".into()));
    assert_eq!(stop("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<html>"), Stop::Unsupported("text/html".into()));
    assert_eq!(stop("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\n\r\n"), Stop::Unsupported("image/png".into()));
    assert!(matches!(stop(&format!("{MANY}\r\n--x\r\n")), Stop::Lost(_)));
    assert!(matches!(stop(""), Stop::Lost(_)));
}

#[test]
fn leaving_ends_the_visit_at_once() {
    let ((door, url), link) = (door("http"), Link::new().unwrap());
    thread::scope(|s| {
        let peer = s.spawn(|| {
            let mut out = door.accept().unwrap().0;
            out.write_all(format!("{MANY}\r\n").as_bytes()).unwrap();
            thread::sleep(Duration::from_millis(100));
            link.leave();
            Instant::now()
        });
        let stop = watch(&url, &mut Auth::new(None), &link, &mut Seen::default());
        assert_eq!(stop, Stop::Gone);
        assert!(peer.join().unwrap().elapsed() < Duration::from_millis(50));
    });
}
