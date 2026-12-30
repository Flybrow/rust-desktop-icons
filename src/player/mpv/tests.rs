use super::{
    args::{options, quick, signed, view},
    pipe::{Heard, Pipe},
    start::start,
    talk::{Act, Talk},
};
use crate::player::orders::News::{self, *};
use serde_json::{Value, json};
use std::path::Path;

const ANSWERED: &str = r#"{"data":"mpv v0.42.0","request_id":2,"error":"success"}"#;
const DRAWN: &str = r#"{"event":"playback-restart"}"#;
const SIZED: &str = r#"{"event":"property-change","id":4,"name":"video-params","data":{"w":720,"h":576,"dw":1024,"dh":576,"rotate":0}}"#;
const PHONE: &str = r#"{"event":"property-change","id":4,"name":"video-params","data":{"w":640,"h":360,"dw":640,"dh":360,"rotate":90}}"#;

fn turned(name: &str, on: bool) -> String {
    json!({ "event": "property-change", "id": 1, "name": name, "data": on }).to_string()
}

fn heard(t: &mut Talk, lines: &[&str]) -> Vec<Act> {
    lines.iter().flat_map(|l| t.hear(l.as_bytes())).collect()
}

fn told(acts: Vec<Act>) -> Vec<News> {
    acts.into_iter().filter_map(|a| if let Act::Tell(n) = a { Some(n) } else { None }).collect()
}

fn said(acts: Vec<Act>) -> Vec<Value> {
    acts.into_iter().filter_map(|a| if let Act::Say(v) = a { Some(v["command"].clone()) } else { None }).collect()
}

fn playing(live: bool) -> Talk {
    let mut t = Talk::new(r"C:\films\a.mkv", live);
    assert_eq!(told(heard(&mut t, &[ANSWERED, &turned("seekable", !live), SIZED, DRAWN])), [Size(1024, 576), Playing]);
    t
}

fn end(t: &mut Talk, time: f64) -> Vec<Act> {
    let time = json!({ "data": time, "request_id": 1, "error": "success" }).to_string();
    heard(t, &[&time]);
    heard(t, &[&turned("eof-reached", true)])
}

#[test]
fn a_crop_becomes_a_zoom_and_a_shift() {
    let whole = [0., 0., 1., 1.];
    assert_eq!(view((1280, 720), whole, (320, 180)), Some([0., 0., 0.]));
    assert_eq!(view((1280, 720), [0.21875, 0., 0.78125, 1.], (300, 300)), Some([0., 0., 0.]), "a centered fill is what mpv does by itself");
    assert_eq!(view((1280, 720), [0., 0., 0.5, 0.5], (320, 180)), Some([1., 0.25, 0.25]));
    assert_eq!(view((360, 640), [0.5, 0.5, 1., 1.], (180, 320)), Some([1., -0.25, -0.25]));
    assert_eq!(view((1280, 720), [0.4375, 0., 1., 1.], (300, 300)), Some([0., -0.2188, 0.]));
}

#[test]
fn an_impossible_crop_changes_nothing() {
    for crop in [[f32::NAN; 4], [0.; 4], [1., 0., 0., 1.], [0., 0., f32::INFINITY, 1.]] {
        assert_eq!(view((1280, 720), crop, (320, 180)), None);
    }
    assert_eq!(view((0, 720), [0., 0., 1., 1.], (320, 180)), None);
    assert_eq!(view((1280, 720), [0., 0., 1., 1.], (0, -5)), None);
}

#[test]
fn a_login_is_written_into_the_address() {
    assert_eq!(signed("rtsp://cam:554/a?b=1", &("me@home".into(), "p:w/ß%".into())), "rtsp://me%40home:p%3Aw%2F%C3%9F%25@cam:554/a?b=1");
    assert_eq!(signed("nothing", &("a".into(), "b".into())), "nothing");
}

#[test]
fn the_source_never_shows_on_the_command_line() {
    let all = options(7, 9, "rtsp://me:secret@cam/live", true);
    assert!(all.iter().all(|o| !o.contains("secret") && (o.starts_with("--") || o.starts_with("\"--"))), "{all:?}");
    assert!(["--wid=7", "--input-ipc-client=handle://9", "--profile=low-latency", "--volume=0"].iter().all(|o| all.iter().any(|a| a == o)));
    assert!(all.iter().all(|o| !o.contains(' ') || o.ends_with('"')));
}

#[test]
fn only_direct_streams_are_hurried() {
    for (source, fast) in [
        ("rtsp://cam/1", true),
        ("http://cam/video.mjpg", true),
        ("https://tv/live.m3u8?x=1", false),
        (r"C:\a.m3u8", false),
        ("file:///c:/a.mkv", false),
    ] {
        assert_eq!(quick(source), fast, "{source}");
    }
}

#[test]
fn a_film_is_opened_where_it_was_left() {
    let mut t = Talk::new("a.mkv", false);
    assert_eq!(t.seek(12.5), None);
    assert_eq!(said(t.play(false)), [json!(["set_property", "pause", true])]);
    let load = json!({ "name": "loadfile", "url": "a.mkv", "flags": "replace", "options": { "start": "12.5" } });
    assert_eq!(said(heard(&mut t, &[ANSWERED])), [load]);
    assert_eq!(said(t.seek(f64::NAN).into_iter().collect()), [json!(["seek", 0., "absolute"])]);
}

#[test]
fn the_size_waits_for_the_first_picture_and_follows_its_turn() {
    let mut t = Talk::new("a.mp4", false);
    let early = r#"{"event":"property-change","id":4,"name":"video-params","data":{"w":640,"h":360}}"#;
    assert!(told(heard(&mut t, &[ANSWERED, early, DRAWN])).is_empty(), "nothing is told before the real size");
    let acts = heard(&mut t, &[PHONE, PHONE]);
    assert!(acts.contains(&Act::Show));
    assert_eq!(told(acts), [Size(360, 640), Playing]);
}

#[test]
fn each_change_is_told_once() {
    let mut t = playing(false);
    let pause = [turned("pause", true), turned("pause", true), turned("pause", false)];
    assert_eq!(told(heard(&mut t, &pause.each_ref().map(|s| s.as_str()))), [Paused, Playing]);
    let slow = [turned("paused-for-cache", true), turned("paused-for-cache", false), turned("eof-reached", true)];
    assert_eq!(told(heard(&mut t, &slow.each_ref().map(|s| s.as_str()))), [Waiting, Playing, Ended]);
}

#[test]
fn playing_after_the_end_starts_again() {
    let mut t = playing(false);
    heard(&mut t, &[&turned("eof-reached", true)]);
    assert_eq!(said(t.play(true)), [json!(["seek", 0., "absolute"]), json!(["set_property", "pause", false])]);
}

#[test]
fn a_film_is_looped_only_where_it_can_be_rewound() {
    let endless = |on: &str| vec![json!(["set_property", "loop-file", on])];
    let mut t = Talk::new("a.mkv", false);
    assert_eq!(t.repeat(true), None, "nothing is known yet");
    assert_eq!(said(heard(&mut t, &[&turned("seekable", true), &turned("seekable", true)])), endless("inf"));
    assert_eq!(said(t.repeat(false).into_iter().collect()), endless("no"));
    assert_eq!(t.repeat(false), None);
}

#[test]
fn a_film_that_cannot_be_rewound_is_opened_again() {
    let load = json!({ "name": "loadfile", "url": r"C:\films\a.mkv", "flags": "replace", "options": {} });
    let mut t = playing(false);
    heard(&mut t, &[&turned("seekable", false)]);
    assert_eq!(told(end(&mut t, 8.)), [Ended]);
    assert_eq!(said(t.play(true)), [load.clone(), json!(["set_property", "pause", false])]);
    let mut t = playing(false);
    heard(&mut t, &[&turned("seekable", false)]);
    assert_eq!(t.repeat(true), None);
    assert_eq!(end(&mut t, 8.), [Act::Say(json!({ "command": load }))]);
    assert!(told(heard(&mut t, &[&turned("eof-reached", false), DRAWN])).is_empty());
    assert_eq!(told(end(&mut t, 0.2)), [Ended], "a film that ends at once is not opened for ever");
}

#[test]
fn a_live_is_never_looped() {
    let mut t = playing(true);
    assert_eq!(t.repeat(true), None);
    assert!(heard(&mut t, &[&turned("seekable", true)]).is_empty());
    assert_eq!(told(end(&mut t, 8.)), [Unreachable("ended".into())]);
    assert_eq!(said(t.play(true)), [json!(["set_property", "pause", false])]);
}

#[test]
fn a_live_has_no_length_and_its_end_is_a_loss() {
    let mut t = playing(true);
    assert_eq!(told(heard(&mut t, &[r#"{"data":3.5,"request_id":1,"error":"success"}"#])), [Time(3.5, None)]);
    assert_eq!(told(heard(&mut t, &[&turned("eof-reached", true), &turned("eof-reached", false)])), [Unreachable("ended".into())]);
    let mut film = playing(false);
    let length = r#"{"event":"property-change","id":5,"name":"duration","data":20.0}"#;
    assert_eq!(told(heard(&mut film, &[length, r#"{"data":3.5,"request_id":1,"error":"success"}"#])), [Time(3.5, Some(20.))]);
}

#[test]
fn a_failure_says_why() {
    for (source, log, error, news) in [
        ("rtsp://c/1", "rtsp: method DESCRIBE failed: 401 (Unauthorized)", "unrecognized file format", Unreachable("login".into())),
        ("rtsp://c/1", "rtsp: method SETUP failed: 503 (Service Unavailable)", "unrecognized file format", Unreachable("network".into())),
        ("http://c/1", "HTTP error 404", "loading failed", Unreachable("gone".into())),
        ("http://c/1", "HTTP error 500", "loading failed", Unreachable("network".into())),
        ("http://c/401", "Failed to open http://c/401.", "loading failed", Unreachable("network".into())),
        ("http://c/1", "", "unrecognized file format", Unsupported("format".into())),
        (r"C:\a.mkv", "Cannot open file 'C:\\a.mkv': No such file or directory", "loading failed", Unreachable("gone".into())),
        (r"C:\a.mkv", "Cannot open file 'C:\\a.mkv': Permission denied", "loading failed", Unreachable("file".into())),
        (r"C:\a.mp3", "", "no audio or video data played", Unsupported("format".into())),
    ] {
        let mut t = Talk::new(source, false);
        let log = json!({ "event": "log-message", "prefix": "ffmpeg", "level": "error", "text": log }).to_string();
        let end = json!({ "event": "end-file", "reason": "error", "file_error": error }).to_string();
        assert_eq!(told(heard(&mut t, &[ANSWERED, &log, &end, &end])), [news], "{source} {error}");
    }
}

#[test]
fn a_silent_stream_is_given_up() {
    let news = |t: &mut Talk| (0..200).flat_map(|i| told(t.tick()).into_iter().map(move |n| (i, n))).collect::<Vec<_>>();
    assert_eq!(news(&mut Talk::new("rtsp://c/1", true)), [(60, Unreachable("timeout".into()))]);
    assert_eq!(news(&mut playing(true)), [(24, Unreachable("timeout".into()))]);
    assert!(news(&mut playing(false)).is_empty(), "a film may wait for a slow disk");
    let mut paused = playing(true);
    heard(&mut paused, &[&turned("pause", true)]);
    assert!(paused.idle() && news(&mut paused).is_empty());
}

#[test]
fn a_damaged_line_is_ignored() {
    let mut t = playing(false);
    for line in
        [&b""[..], b"\n", b"null", b"[]", b"{", b"\xff\xfe", b"{\"event\":7}", b"{\"event\":\"property-change\"}", b"{\"request_id\":1}"]
    {
        assert!(t.hear(line).is_empty(), "{line:?}");
    }
    let huge = r#"{"event":"property-change","name":"video-params","data":{"dw":99999999999,"dh":-4}}"#;
    assert!(t.hear(huge.as_bytes()).is_empty());
    (0..SIZED.len()).for_each(|n| assert!(t.hear(&SIZED.as_bytes()[..n]).is_empty()));
}

#[test]
fn both_ends_of_the_pipe_hear_each_other() {
    let (ours, theirs) = Pipe::pair().unwrap();
    let (theirs, mut room) = (Pipe(theirs), [0; 64]);
    assert!(matches!(ours.read(&mut room, 20), Heard::Quiet));
    assert!(ours.write(b"hello\n") && theirs.write(b"yes\n"));
    assert!(matches!(theirs.read(&mut room, 1000), Heard::Bytes(6)) && &room[..6] == b"hello\n");
    assert!(matches!(ours.read(&mut room, 1000), Heard::Bytes(4)));
    drop(theirs);
    assert!(matches!(ours.read(&mut room, 1000), Heard::Closed) && !ours.write(b"late"));
}

#[test]
fn a_started_program_ends_when_asked() {
    let run = |exe: &str, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        start(&Path::new(r"C:\Windows\System32").join(exe), &args, Pipe::pair().unwrap().1)
    };
    assert_eq!(run("cmd.exe", &["/c", "exit 7"]).unwrap().ended(5000), Some(7));
    let long = run("ping.exe", &["-n", "60", "127.0.0.1"]).unwrap();
    assert_eq!(long.ended(100), None);
    long.stop();
    assert_eq!(long.ended(5000), Some(1));
    assert!(run("nothing.exe", &[]).is_err());
}
