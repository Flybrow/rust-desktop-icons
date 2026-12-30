#[derive(Debug, Default, PartialEq)]
pub struct Head {
    pub status: u16,
    pub reason: String,
    pub fields: Vec<(String, String)>,
}

impl Head {
    pub fn parse(bytes: &[u8]) -> Option<(Head, usize)> {
        let end = blank(bytes)?;
        let text = String::from_utf8_lossy(&bytes[..end]);
        let mut lines = text.lines().skip_while(|l| l.trim().is_empty());
        let first = lines.next().unwrap_or_default();
        let answer = first.starts_with("RTSP/") || first.starts_with("HTTP/");
        let mut words = first.splitn(3, ' ').skip(1);
        let status = words.next().filter(|_| answer).and_then(|w| w.trim().parse().ok()).unwrap_or(0);
        let mut head = Head { status, reason: words.next().unwrap_or_default().trim().into(), fields: vec![] };
        for l in lines {
            match (l.starts_with([' ', '\t']), head.fields.last_mut(), l.split_once(':')) {
                (true, Some((_, v)), _) => *v = format!("{v} {}", l.trim()),
                (_, _, Some((k, v))) => head.fields.push((k.trim().into(), v.trim().into())),
                _ => {}
            }
        }
        Some((head, end))
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.fields.iter().filter(move |(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn length(&self) -> Option<usize> {
        self.get("content-length")?.parse().ok()
    }
}

fn blank(b: &[u8]) -> Option<usize> {
    let start = b.iter().position(|c| *c != b'\r' && *c != b'\n')?;
    let ends = |i: usize| match b[i + 1..] {
        [b'\n', ..] => Some(i + 2),
        [b'\r', b'\n', ..] => Some(i + 3),
        _ => None,
    };
    (start..b.len()).filter(|i| b[*i] == b'\n').find_map(ends)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read_whatever_its_line_ends() {
        for text in [
            "RTSP/1.0 200 OK\r\nCSeq: 2\r\nSESSION :  12;timeout=60 \r\n\r\nrest",
            "RTSP/1.0 200 OK\nCSeq: 2\nSESSION :  12;timeout=60 \n\nrest",
        ] {
            let (h, n) = Head::parse(text.as_bytes()).unwrap();
            assert_eq!((h.status, h.reason.as_str(), h.get("cseq"), h.get("Session")), (200, "OK", Some("2"), Some("12;timeout=60")));
            assert_eq!(&text[n..], "rest");
        }
    }

    #[test]
    fn half_an_answer_waits_for_the_rest() {
        for text in ["", "\r\n", "RTSP/1.0 200 OK", "RTSP/1.0 200 OK\r\nCSeq: 2\r\n", "RTSP/1.0 200 OK\r\nCSeq: 2\r\n\r"] {
            assert_eq!(Head::parse(text.as_bytes()), None, "{text:?}");
        }
    }

    #[test]
    fn odd_heads_are_read_as_far_as_they_make_sense() {
        let (h, _) = Head::parse(b"\r\n\r\nHTTP/1.1 401\r\nno colon\r\nA: 1\r\nWWW-Authenticate: Digest realm=\"x\",\r\n nonce=\"y\"\r\nwww-authenticate: Basic\r\n\r\n").unwrap();
        assert_eq!((h.status, h.reason.as_str(), h.length()), (401, "", None));
        assert_eq!(h.all("WWW-Authenticate").collect::<Vec<_>>(), ["Digest realm=\"x\", nonce=\"y\"", "Basic"]);
        let (h, _) = Head::parse(b"OPTIONS * RTSP/1.0\r\nCSeq: 1\r\nContent-Length: 12\r\n\r\n").unwrap();
        assert_eq!((h.status, h.length()), (0, Some(12)), "a request of the server is no answer");
        assert_eq!(Head::parse(&[0xff, b'\n', b'\n']).unwrap().1, 3);
    }
}
