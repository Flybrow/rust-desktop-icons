use super::{super::voice::Kind, *};

const BASE: &str = "rtsp://192.168.1.64:554/live/";

fn heard(s: Sdp) -> Option<(Kind, u8, String, u32, u16)> {
    s.audio.map(|a| (a.kind, a.payload, a.control, a.rate, a.channels))
}

fn section(media: &str, lines: &[&str]) -> String {
    format!("v=0\r\ns=x\r\nt=0 0\r\n{media}\r\n{}\r\n", lines.join("\r\n"))
}

#[test]
fn a_hikvision_camera_gives_whole_addresses() {
    let s = parse(
        "v=0\r\no=- 1 1 IN IP4 192.168.1.64\r\ns=Media Presentation\r\ne=NONE\r\nb=AS:5050\r\nt=0 0\r\na=control:rtsp://192.168.1.64/Streaming/Channels/101/\r\n\
         m=video 0 RTP/AVP 96\r\nc=IN IP4 0.0.0.0\r\nb=AS:5000\r\na=recvonly\r\na=x-dimensions:1920,1080\r\n\
         a=control:rtsp://192.168.1.64/Streaming/Channels/101/trackID=1\r\na=rtpmap:96 H264/90000\r\n\
         a=fmtp:96 profile-level-id=420029; packetization-mode=1; sprop-parameter-sets=Z00AKg==,aO48gA==\r\n\
         m=audio 0 RTP/AVP 8\r\na=recvonly\r\na=control:rtsp://192.168.1.64/Streaming/Channels/101/trackID=2\r\na=rtpmap:8 PCMA/8000\r\n\
         a=Media_header:MEDIAINFO=494D4B48010300000400000111710110401F000000FA000000000000000000000000000000000000;\r\n",
        BASE,
    );
    let v = s.video.clone().unwrap();
    assert_eq!((v.codec, v.payload), (Codec::H264, 96));
    assert_eq!(v.control, "rtsp://192.168.1.64/Streaming/Channels/101/trackID=1");
    assert_eq!(v.sets, [vec![0x67, 0x4d, 0, 0x2a], vec![0x68, 0xee, 0x3c, 0x80]]);
    assert_eq!((s.control.as_str(), &s.other), ("rtsp://192.168.1.64/Streaming/Channels/101/", &None));
    let to = "rtsp://192.168.1.64/Streaming/Channels/101/trackID=2";
    assert_eq!(heard(s), Some((Kind::Alaw, 8, to.into(), 8000, 1)));
}

#[test]
fn a_dahua_camera_gives_the_end_of_the_address() {
    let base = "rtsp://10.0.0.5:554/cam/realmonitor?channel=1&subtype=0/";
    let s = parse(
        "v=0\ns=RTSP Session/2.0\nt=0 0\na=control:*\na=range:npt=now-\na=packetization-supported:DH\n\
         m=video 0 RTP/AVP 98\na=control:trackID=0\na=rtpmap:98 H265/90000\n\
         a=fmtp:98 profile-id=1;sprop-sps=QgEB;sprop-pps=RAE=;sprop-vps=QAEM\na=recvonly\n\
         m=audio 0 RTP/AVP 97\na=control:trackID=1\na=rtpmap:97 MPEG4-GENERIC/16000/2\n\
         a=fmtp:97 streamtype=5;profile-level-id=1;mode=AAC-hbr;sizelength=13;indexlength=3;indexdeltalength=3;config=1410\na=recvonly\n\
         m=audio 0 RTP/AVP 8\na=control:trackID=5\na=rtpmap:8 PCMA/8000\na=sendonly\n\
         m=application 0 RTP/AVP 107\na=control:trackID=4\na=rtpmap:107 vnd.onvif.metadata/90000\n",
        base,
    );
    assert_eq!(s.control, base);
    let v = s.video.clone().unwrap();
    assert_eq!((v.codec, v.control.as_str()), (Codec::H265, "rtsp://10.0.0.5:554/cam/realmonitor?channel=1&subtype=0/trackID=0"));
    assert_eq!(v.sets, [vec![0x40, 1, 0xc], vec![0x42, 1, 1], vec![0x44, 1]], "in the order the decoder wants");
    let (kind, to) =
        (Kind::Aac { config: vec![0x14, 0x10], bits: [13, 3, 3] }, "rtsp://10.0.0.5:554/cam/realmonitor?channel=1&subtype=0/trackID=1");
    assert_eq!(heard(s), Some((kind, 97, to.into(), 16_000, 2)));
}

#[test]
fn a_camera_may_leave_out_nearly_everything() {
    let s = parse(&section("m=video 0 RTP/AVP 96", &["a=rtpmap:96 h264/90000"]), "rtsp://cam/live");
    let v = s.video.unwrap();
    assert_eq!((v.control.as_str(), v.sets.len()), ("rtsp://cam/live", 0), "one track without an address of its own");
    let s = parse(&section("m=audio 0 RTP/AVP 0", &["a=control:track2"]), "rtsp://cam/live");
    assert_eq!((s.video.clone(), heard(s)), (None, Some((Kind::Ulaw, 0, "rtsp://cam/live/track2".into(), 8000, 1))));
    assert_eq!(parse("", BASE), Sdp { control: BASE.into(), ..Default::default() });
    assert_eq!(parse("m=", BASE).video, None);
}

#[test]
fn the_name_of_a_picture_format_we_cannot_show_is_kept() {
    assert_eq!(parse(&section("m=video 0 RTP/AVP 26", &[]), BASE).other, Some("JPEG".into()));
    assert_eq!(parse(&section("m=video 0 RTP/AVP 96", &["a=rtpmap:96 MP4V-ES/90000"]), BASE).other, Some("MP4V-ES".into()));
    let s = parse(&section("m=video 0 RTP/AVP 97 96", &["a=rtpmap:97 AV1/90000", "a=rtpmap:96 H264/90000"]), BASE);
    assert_eq!((s.video.map(|v| v.payload), s.other), (Some(96), None), "the next format of the same track will do");
}

#[test]
fn the_first_sound_we_can_play_is_taken() {
    let odd = ["a=rtpmap:98 opus/48000/2", "a=rtpmap:97 G726-32/8000", "a=rtpmap:99 pcmu/16000", "a=control:1"];
    let s = section("m=audio 0 RTP/AVP 98 97 99 8", &odd);
    assert_eq!(heard(parse(&s, BASE)), Some((Kind::Ulaw, 99, format!("{BASE}1"), 16_000, 1)));
    let speaker = "m=audio 0 RTP/AVP 0\r\na=sendonly\r\na=control:2\r\n";
    let s = parse(&format!("{speaker}m=audio 0 RTP/AVP 8\r\na=control:3\r\nm=audio 0 RTP/AVP 0\r\na=control:4\r\n"), BASE);
    assert_eq!(heard(s), Some((Kind::Alaw, 8, format!("{BASE}3"), 8000, 1)), "not the way back to its loudspeaker");
    let s = parse(&section("m=audio 0 RTP/AVP 98", &odd), BASE);
    assert_eq!((s.other.clone(), heard(s)), (None, None), "nothing is said about sound we cannot play");
}

#[test]
fn a_track_address_cannot_smuggle_a_second_request() {
    let s = parse(&section("m=video 0 RTP/AVP 96", &["a=rtpmap:96 H264/90000", "a=control:track1 RTSP/1.0\rX: y"]), BASE);
    assert_eq!(s.video.unwrap().control, "rtsp://192.168.1.64:554/live/track1%20RTSP/1.0%0DX:%20y");
}
