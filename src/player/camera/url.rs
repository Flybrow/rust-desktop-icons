use crate::domain::codes::{escape, unescape};

#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub scheme: String,
    pub login: Option<(String, String)>,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(text: &str) -> Option<Url> {
        let (scheme, rest) = text.trim().split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let usual = usual(&scheme)?;
        let at = rest[..rest.find(['/', '?']).unwrap_or(rest.len())].rfind('@');
        let (login, rest) = at.map_or((None, rest), |i| (Some(&rest[..i]), &rest[i + 1..]));
        let (place, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let login = login.map(|l| l.split_once(':').unwrap_or((l, ""))).map(|(u, p)| (unescape(u), unescape(p)));
        let (host, port) = match place.rsplit_once(':') {
            Some((h, p)) if !p.contains(']') => (h, if p.is_empty() { usual } else { p.parse().ok()? }),
            _ => (place, usual),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() || host.contains(|c: char| c.is_control() || c == ' ') {
            return None;
        }
        let path = path.split('#').next().unwrap_or_default();
        let path = if path.starts_with('/') { escape(path) } else { format!("/{}", escape(path)) };
        Some(Url { scheme, login, host: host.into(), port, path })
    }

    pub fn place(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if usual(&self.scheme) == Some(self.port) { host } else { format!("{host}:{}", self.port) }
    }

    pub fn bare(&self) -> String {
        format!("{}://{}{}", self.scheme, self.place(), self.path)
    }

    pub fn moved(&self, to: &str) -> Option<Url> {
        let to = to.trim();
        let full = match to {
            _ if to.contains("://") => to.into(),
            _ if to.starts_with("//") => format!("{}:{to}", self.scheme),
            _ if to.starts_with('/') => format!("{}://{}{to}", self.scheme, self.place()),
            _ => format!("{}://{}{}/{to}", self.scheme, self.place(), self.path.split('?').next()?.rsplit_once('/')?.0),
        };
        Url::parse(&full)
    }

    pub fn local(&self) -> bool {
        use std::net::IpAddr;
        match self.host.split('%').next().unwrap_or_default().parse() {
            Ok(IpAddr::V4(a)) => a.is_private() || a.is_loopback() || a.is_link_local(),
            Ok(IpAddr::V6(a)) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
            Err(_) => !self.host.contains('.') || self.host.to_ascii_lowercase().ends_with(".local"),
        }
    }
}

fn usual(scheme: &str) -> Option<u16> {
    match scheme {
        "rtsp" => Some(554),
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn an_address_is_cut_into_its_parts() {
        let u = url(" RTSP://admin:12345@192.168.1.64:8554/Streaming/Channels/101?transportmode=unicast ");
        assert_eq!((u.scheme.as_str(), u.host.as_str(), u.port), ("rtsp", "192.168.1.64", 8554));
        assert_eq!(u.login, Some(("admin".into(), "12345".into())));
        assert_eq!(u.bare(), "rtsp://192.168.1.64:8554/Streaming/Channels/101?transportmode=unicast", "never the password");
        assert_eq!((url("rtsp://cam").port, url("http://cam/").port, url("https://cam").port), (554, 80, 443));
        assert_eq!(url("rtsp://cam").bare(), "rtsp://cam/");
        assert_eq!(url("http://cam?x=1").path, "/?x=1");
    }

    #[test]
    fn passwords_may_hold_signs() {
        assert_eq!(url("rtsp://admin:p@ss:w%2Ford@cam/live").login, Some(("admin".into(), "p@ss:w/ord".into())));
        assert_eq!(url("rtsp://admin@cam/live").login, Some(("admin".into(), "".into())));
        assert_eq!(url("rtsp://admin:a#b@cam/live").login, Some(("admin".into(), "a#b".into())));
        assert_eq!((url("rtsp://cam/live@home").login, url("http://cam?mail=a@b").login), (None, None));
    }

    #[test]
    fn ipv6_places_keep_their_brackets() {
        let u = url("rtsp://[fe80::1]:8554/live");
        assert_eq!((u.host.as_str(), u.port, u.place().as_str()), ("fe80::1", 8554, "[fe80::1]:8554"));
        assert_eq!(url("rtsp://[fe80::1]/live").bare(), "rtsp://[fe80::1]/live");
    }

    #[test]
    fn what_is_no_address_of_a_camera_is_refused() {
        for s in
            ["", "cam", "ftp://cam/", "rtsp://", "rtsp://:554/", "rtsp://cam:port/", "rtsp://cam:99999/", "rtsp://a b/", "rtsp://a\r\nb/"]
        {
            assert_eq!(Url::parse(s), None, "{s:?}");
        }
        assert_eq!(url("http://cam/a b\r\nX: y").path, "/a%20b%0D%0AX:%20y");
    }

    #[test]
    fn a_redirection_may_be_whole_or_partial() {
        let u = url("http://cam:81/video/live.cgi?res=1");
        assert_eq!(u.moved("https://other/x").unwrap().bare(), "https://other/x");
        assert_eq!(u.moved("//other/x").unwrap().bare(), "http://other/x");
        assert_eq!(u.moved("/x").unwrap().bare(), "http://cam:81/x");
        assert_eq!(u.moved("x?y=2").unwrap().bare(), "http://cam:81/video/x?y=2");
        assert_eq!(u.moved("gopher://x"), None);
    }

    #[test]
    fn a_camera_at_home_is_told_from_one_on_the_internet() {
        for s in [
            "https://192.168.1.4",
            "https://10.0.0.2",
            "https://127.0.0.1",
            "https://cam",
            "https://cam.local",
            "https://[fe80::1%25]",
            "https://[fd00::2]",
        ] {
            assert!(url(s).local(), "{s}");
        }
        assert!(!url("https://8.8.8.8").local() && !url("https://cam.example.com").local());
    }
}
