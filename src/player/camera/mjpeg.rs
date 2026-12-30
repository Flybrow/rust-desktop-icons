use super::{
    Res, Sink, Stop,
    auth::Auth,
    head::Head,
    jpeg::Cutter,
    line::{Line, late},
    link::Link,
    url::Url,
};
use std::{
    io::Read,
    time::{Duration, Instant},
};

const SILENCE: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_secs(1);
const BLOCK: usize = 64 << 10;
const BEHIND: Duration = Duration::from_millis(200);

enum Body<'a> {
    Open(Line<'a>),
    Chunks(Line<'a>, usize),
    Sealed(ureq::BodyReader<'static>, Vec<u8>),
}

pub fn watch(url: &Url, auth: &mut Auth, link: &Link, sink: &mut dyn Sink) -> Stop {
    loop {
        let next = Instant::now() + AGAIN;
        if let Err(e) = visit(url, auth, link, sink) {
            return if link.check().is_err() { Stop::Gone } else { e };
        }
        while Instant::now() < next && link.check().is_ok() {
            link.wait(None, Some(next));
        }
    }
}

fn visit(url: &Url, auth: &mut Auth, link: &Link, sink: &mut dyn Sink) -> Res<()> {
    for _ in 0..4 {
        link.check()?;
        let (h, mut body) = if url.scheme == "https" { sealed(url, auth, link)? } else { plain(url, auth, link)? };
        match h.status {
            200..=299 => {
                auth.accepted();
                sink.start(None)?;
                return pictures(&h, &mut body, sink);
            }
            401 if auth.learn(h.all("www-authenticate")) => {}
            401 | 403 => break,
            300..=399 if h.get("location").is_some() => return Err(Stop::Moved(h.get("location").unwrap_or_default().into())),
            n => return Err(Stop::Lost(format!("{n} {}", h.reason))),
        }
    }
    Err(Stop::Refused)
}

fn pictures(h: &Head, body: &mut Body, sink: &mut dyn Sink) -> Res<()> {
    let kind = h.get("content-type").unwrap_or_default().to_ascii_lowercase();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    let (many, odd) = (kind.starts_with("multipart/"), || Stop::Unsupported(kind.into()));
    if ["text/", "audio/", "video/", "image/"].iter().any(|k| kind.starts_with(k)) && !kind.contains("jp") {
        return Err(odd());
    }
    let (mut cut, mut until) = (Cutter::default(), Some(Instant::now() + SILENCE));
    loop {
        let more = body.read(&mut cut)?;
        let mut last = None;
        while let Some(p) = cut.next() {
            last = Some(p.to_vec());
        }
        if let Some(p) = last {
            until = None;
            if !many || !body.behind() {
                sink.jpeg(p)?;
                sink.idle()?;
            }
        }
        match until {
            Some(t) if !more || Instant::now() >= t => return Err(odd()),
            None if !more || !many => return Ok(()),
            _ => {}
        }
    }
}

fn plain<'a>(url: &Url, auth: &mut Auth, link: &'a Link) -> Res<(Head, Body<'a>)> {
    let mut line = Line::open(url, link)?;
    let (path, place, login) = (&url.path, url.place(), auth.field("GET", &url.path));
    let text =
        format!("GET {path} HTTP/1.1\r\nHost: {place}\r\nUser-Agent: {}\r\nAccept: */*\r\nConnection: close\r\n{login}\r\n", super::AGENT);
    line.send(&text)?;
    let until = Instant::now() + SILENCE;
    loop {
        if !line.more(until)? || Instant::now() >= until {
            return Err(late());
        }
        if let Some((h, n)) = Head::parse(line.have()) {
            line.skip(n);
            let chunks = h.get("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked"));
            return Ok((h, if chunks { Body::Chunks(line, 0) } else { Body::Open(line) }));
        }
    }
}

fn sealed(url: &Url, auth: &mut Auth, link: &Link) -> Res<(Head, Body<'static>)> {
    let told = |e: ureq::Error| Stop::Lost(e.to_string());
    let some = |s: u64| Some(Duration::from_secs(s));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().disable_verification(url.local()).build())
        .proxy(None)
        .http_status_as_error(false)
        .max_redirects(0)
        .input_buffer_size(BLOCK)
        .output_buffer_size(4096)
        .timeout_resolve(some(5))
        .timeout_connect(some(10))
        .timeout_recv_response(some(10))
        .timeout_per_read(Some(SILENCE))
        .build()
        .into();
    link.hold(&agent)?;
    let mut ask = agent.get(url.bare()).header("User-Agent", super::AGENT);
    if let Some((k, v)) = auth.field("GET", &url.path).trim().split_once(": ") {
        ask = ask.header(k, v);
    }
    let r = ask.call().map_err(told)?;
    let fields = r.headers().iter().map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect();
    let h = Head { status: r.status().as_u16(), reason: r.status().canonical_reason().unwrap_or_default().into(), fields };
    Ok((h, Body::Sealed(r.into_body().into_reader(), vec![0; BLOCK])))
}

impl Body<'_> {
    fn behind(&self) -> bool {
        matches!(self, Body::Open(l) | Body::Chunks(l, _) if l.behind(BEHIND))
    }

    fn read(&mut self, out: &mut Cutter) -> Res<bool> {
        loop {
            let line = match self {
                Body::Sealed(r, buf) => {
                    let n = r.read(buf)?;
                    out.push(&buf[..n]);
                    return Ok(n > 0);
                }
                Body::Open(line) if line.have().is_empty() => line,
                Body::Open(line) => {
                    out.push(line.have());
                    line.skip(line.have().len());
                    return Ok(true);
                }
                Body::Chunks(line, left) => {
                    let mut got = false;
                    while let Some(n) = chunk(line.have(), left, out)? {
                        if n == 0 {
                            return Ok(false);
                        }
                        line.skip(n);
                        got = true;
                    }
                    if got {
                        return Ok(true);
                    }
                    line
                }
            };
            if !line.more(Instant::now() + SILENCE)? {
                return Err(late());
            }
        }
    }
}

fn chunk(b: &[u8], left: &mut usize, out: &mut Cutter) -> Res<Option<usize>> {
    if b.is_empty() {
        return Ok(None);
    }
    if *left > 0 {
        let n = b.len().min(*left);
        out.push(&b[..n]);
        *left -= n;
        return Ok(Some(n));
    }
    let blank = b.iter().take_while(|c| matches!(c, b'\r' | b'\n')).count();
    let wrong = || Stop::Lost("odd chunk".into());
    let Some(end) = b[blank..].iter().position(|c| *c == b'\n') else { return if b.len() > 1000 { Err(wrong()) } else { Ok(None) } };
    let text = std::str::from_utf8(&b[blank..blank + end]).unwrap_or_default();
    *left = usize::from_str_radix(text.split(';').next().unwrap_or_default().trim(), 16).map_err(|_| wrong())?;
    Ok(Some(if *left == 0 { 0 } else { blank + end + 1 }))
}

#[cfg(test)]
#[path = "mjpeg_tests.rs"]
mod tests;
