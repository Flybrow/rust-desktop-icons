use super::{
    Res, Sink, Stop,
    auth::Auth,
    head::Head,
    line::{Line, late},
    link::Link,
    rtp::Unpack,
    sdp,
    url::Url,
};
use std::time::{Duration, Instant};

const ANSWER: Duration = Duration::from_secs(15);
const SILENCE: Duration = Duration::from_secs(10);
const LONGEST: usize = 32 << 10;
const BEHIND: Duration = Duration::from_secs(1);

pub struct Session<'a> {
    line: Line<'a>,
    auth: &'a mut Auth,
    sink: &'a mut dyn Sink,
    id: Option<String>,
    period: Duration,
    count: u32,
    video: Option<(u8, Unpack)>,
    audio: Option<u8>,
    deaf: bool,
    doubt: bool,
}

pub fn watch(url: &Url, auth: &mut Auth, link: &Link, sink: &mut dyn Sink) -> Stop {
    match visit(url, auth, link, sink, false) {
        (Stop::Lost(_), true) => visit(url, auth, link, sink, true).0,
        (stop, _) => stop,
    }
}

fn visit(url: &Url, auth: &mut Auth, link: &Link, sink: &mut dyn Sink, deaf: bool) -> (Stop, bool) {
    let line = match Line::open(url, link) {
        Ok(l) => l,
        Err(e) => return (e, false),
    };
    let period = Duration::from_secs(30);
    let mut s = Session { line, auth, sink, id: None, period, count: 0, video: None, audio: None, deaf, doubt: false };
    let (mut all, mut stop) = (url.bare(), Stop::Gone);
    if let Err(e) = s.play(&mut all) {
        stop = e;
    }
    if s.id.is_some() {
        let last = s.request("TEARDOWN", &all, "");
        s.line.close(&last);
    }
    (stop, s.doubt)
}

impl Session<'_> {
    fn play(&mut self, all: &mut String) -> Res<()> {
        let beat = match self.ask("OPTIONS", all, "") {
            Ok((h, _)) if h.all("public").any(|p| p.to_ascii_uppercase().contains("GET_PARAMETER")) => "GET_PARAMETER",
            Ok(_) | Err(Stop::Lost(_)) => "OPTIONS",
            Err(e) => return Err(e),
        };
        let (h, body) = self.ask("DESCRIBE", all, "Accept: application/sdp\r\n")?;
        let base = h.get("content-base").or(h.get("content-location")).filter(|b| b.contains("://")).unwrap_or(all);
        let found = sdp::parse(&String::from_utf8_lossy(&body), base);
        let Some(video) = found.video else { return Err(Stop::Unsupported(found.other.unwrap_or("video".into()))) };
        self.sink.start(Some(&video))?;
        let channel = self.setup(&video.control, 0)?;
        self.video = Some((channel, Unpack::new(video.codec, video.payload, video.sets)));
        if let Some(a) = found.audio.filter(|_| !self.deaf) {
            self.doubt = true;
            if let Ok(channel) = self.setup(&a.control, 2) {
                self.sink.voice(a);
                self.audio = Some(channel);
            }
        }
        *all = found.control;
        self.ask("PLAY", all, "Range: npt=0.000-\r\n")?;
        self.doubt = false;
        self.stream(all, beat)
    }

    fn setup(&mut self, track: &str, channel: u8) -> Res<u8> {
        let (h, _) = self.ask("SETUP", track, &format!("Transport: RTP/AVP/TCP;unicast;interleaved={channel}-{}\r\n", channel + 1))?;
        if let Some(s) = h.get("session") {
            let mut parts = s.split(';').map(str::trim);
            self.id = parts.next().map(Into::into);
            let limit = parts.find_map(|p| p.strip_prefix("timeout=")?.trim().parse::<u64>().ok()).unwrap_or(60);
            self.period = Duration::from_secs(limit.clamp(4, 120) / 2);
        }
        let given = h.get("transport").and_then(|t| t.split(';').find_map(|p| p.trim().strip_prefix("interleaved=")));
        Ok(given.and_then(|g| g.split('-').next()?.trim().parse().ok()).unwrap_or(channel))
    }

    fn stream(&mut self, all: &str, mut beat: &'static str) -> Res<()> {
        let (mut due, mut asked) = (Instant::now() + self.period, false);
        loop {
            while let Some((h, _)) = self.next()? {
                match h.status {
                    0 | 200..=299 => self.auth.accepted(),
                    454 => return Err(Stop::Lost(format!("454 {}", h.reason))),
                    401 if asked && self.auth.learn(h.all("www-authenticate")) => due = Instant::now(),
                    _ if beat == "GET_PARAMETER" => (beat, due) = ("OPTIONS", Instant::now()),
                    _ => {}
                }
                asked = false;
            }
            self.sink.idle()?;
            if Instant::now() >= due {
                let text = self.request(beat, all, "");
                self.line.send(&text)?;
                (due, asked) = (Instant::now() + self.period, true);
            }
            if !self.line.more(due.min(self.line.at + SILENCE))? && self.line.at.elapsed() >= SILENCE {
                return Err(late());
            }
        }
    }

    fn request(&mut self, method: &str, url: &str, more: &str) -> String {
        self.count += 1;
        let id = self.id.as_ref().map_or(String::new(), |id| format!("Session: {id}\r\n"));
        format!(
            "{method} {url} RTSP/1.0\r\nCSeq: {}\r\nUser-Agent: {}\r\n{}{id}{more}\r\n",
            self.count,
            super::AGENT,
            self.auth.field(method, url)
        )
    }

    fn ask(&mut self, method: &str, url: &str, more: &str) -> Res<(Head, Vec<u8>)> {
        for _ in 0..4 {
            let text = self.request(method, url, more);
            self.line.send(&text)?;
            let (h, body) = self.answer()?;
            match h.status {
                200..=299 => {
                    self.auth.accepted();
                    return Ok((h, body));
                }
                401 if self.auth.learn(h.all("www-authenticate")) => {}
                401 | 403 => return Err(Stop::Refused),
                300..=399 if h.get("location").is_some() => return Err(Stop::Moved(h.get("location").unwrap_or_default().into())),
                461 => return Err(Stop::Unsupported("RTP/UDP".into())),
                n => return Err(Stop::Lost(format!("{method}: {n} {}", h.reason))),
            }
        }
        Err(Stop::Refused)
    }

    fn answer(&mut self) -> Res<(Head, Vec<u8>)> {
        let until = Instant::now() + ANSWER;
        loop {
            while let Some((h, body)) = self.next()? {
                let ours = h.get("cseq").and_then(|c| c.parse().ok()).is_none_or(|c: u32| c == self.count);
                if h.status != 0 && ours {
                    return Ok((h, body));
                }
            }
            if !self.line.more(until)? || Instant::now() >= until {
                return Err(late());
            }
        }
    }

    fn next(&mut self) -> Res<Option<(Head, Vec<u8>)>> {
        loop {
            let b = self.line.have();
            let used = match b {
                [] | [b'$'] | [b'$', _] | [b'$', _, _] => return Ok(None),
                [b'$', channel, hi, lo, rest @ ..] => {
                    let size = u16::from_be_bytes([*hi, *lo]) as usize;
                    let Some(packet) = rest.get(..size) else { return Ok(None) };
                    let (mut fault, mut lost) = (None, false);
                    match &mut self.video {
                        Some((c, unpack)) if c == channel => {
                            unpack.push(packet, &mut |unit| match self.sink.video(unit) {
                                Ok(good) => lost |= !good || self.line.behind(BEHIND),
                                Err(e) => fault = Some(e),
                            });
                            if lost {
                                unpack.wait();
                            }
                        }
                        _ if self.audio == Some(*channel) => self.sink.audio(packet),
                        _ => {}
                    }
                    if let Some(e) = fault {
                        return Err(e);
                    }
                    4 + size
                }
                _ if word(b).is_none() => return Ok(None),
                _ if word(b) == Some(true) => {
                    let whole = Head::parse(b).map(|(h, n)| (n..n + h.length().unwrap_or(0).min(LONGEST + 1), h));
                    if whole.as_ref().map_or(b.len(), |(r, _)| r.len()) > LONGEST {
                        return Err(Stop::Lost("too long an answer".into()));
                    }
                    let Some((r, h)) = whole else { return Ok(None) };
                    let Some(body) = b.get(r.clone()).map(<[u8]>::to_vec) else { return Ok(None) };
                    self.line.skip(r.end);
                    return Ok(Some((h, body)));
                }
                _ => (1..b.len()).find(|i| starts(&b[*i..])).unwrap_or(b.len().saturating_sub(4).max(1)),
            };
            self.line.skip(used);
        }
    }
}

fn word(b: &[u8]) -> Option<bool> {
    let n = b.iter().take_while(|c| c.is_ascii_uppercase() || **c == b'_').count();
    if n == b.len() && n < 16 { None } else { Some((3..16).contains(&n) && matches!(b[n], b'/' | b' ')) }
}

fn starts(b: &[u8]) -> bool {
    matches!(b, [b'$', 0..8, _, _, 0x80..0xc0, ..]) || b.starts_with(b"RTSP/")
}

#[cfg(test)]
#[path = "rtsp_tests.rs"]
mod tests;
