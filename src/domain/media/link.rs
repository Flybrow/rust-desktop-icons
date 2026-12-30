use super::{
    Media, Shows, Source,
    page::{Page, page},
    shown,
};
use crate::domain::codes::unescape;
use serde::{Deserialize, Serialize};
use std::path::Path;

const LONGEST: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub login: String,
}

pub type Login = (String, String);

fn split(url: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    Some((scheme, &rest[..end], &rest[end..]))
}

pub fn parse(text: &str) -> Option<(String, Option<Login>)> {
    let text = text.trim();
    if text.is_empty() || text.len() > LONGEST || text.contains(|c: char| c == '\\' || c.is_control() || c.is_whitespace()) {
        return None;
    }
    let full = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let (scheme, place, rest) = split(&full)?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "rtsp" | "http" | "https") {
        return None;
    }
    let (login, host) = place.rsplit_once('@').map_or((None, place), |(l, h)| (Some(l), h));
    if host.is_empty() || !(text.contains("://") || host.contains('.')) {
        return None;
    }
    let login = login.filter(|l| !l.is_empty()).map(|l| {
        let (user, pass) = l.split_once(':').unwrap_or((l, ""));
        (unescape(user), unescape(pass))
    });
    let url = format!("{scheme}://{host}{rest}");
    (page(&url).is_some() || !SITES.iter().any(|s| on(&url, s))).then_some((url, login))
}

pub fn host(url: &str) -> String {
    let place = split(url).map_or("", |(_, p, _)| p);
    let place = place.rsplit_once('@').map_or(place, |(_, h)| h);
    let end = if place.starts_with('[') { place.find(']').map_or(place.len(), |i| i + 1) } else { place.find(':').unwrap_or(place.len()) };
    place[..end].to_ascii_lowercase()
}

fn on(url: &str, site: &str) -> bool {
    let h = host(url);
    h == site || h.strip_suffix(site).is_some_and(|sub| sub.ends_with('.'))
}

const SITES: [&str; 4] = ["youtube.com", "youtu.be", "youtube-nocookie.com", "twitch.tv"];

pub fn streams(text: &str) -> bool {
    parse(text).is_some_and(|(url, _)| {
        let own = url.starts_with("rtsp:");
        own || Link { url, login: String::new() }.shows() != Shows::Camera
    })
}

pub fn address(text: &str) -> Option<&str> {
    let of = |l: &'_ str| l.trim().split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("url"));
    Some(text.lines().find(|l| of(l))?.split_once('=')?.1.trim())
}

pub fn shortcut(text: &str) -> Option<&str> {
    address(text).filter(|u| streams(u))
}

pub fn playlist(text: &str) -> Vec<&str> {
    if text.contains("#EXT-X-") {
        return vec![];
    }
    text.lines().map(str::trim).filter(|l| !l.starts_with('#') && l.contains("://") && parse(l).is_some()).collect()
}

impl Link {
    pub fn page(&self) -> Option<Page> {
        page(&self.url)
    }

    pub fn shows(&self) -> Shows {
        if self.page().is_some() {
            return Shows::Page;
        }
        let Some((scheme, _, rest)) = split(&self.url) else { return Shows::Camera };
        let path = rest.split(['?', '#']).next().unwrap_or("");
        let ends = |e: &str| path.to_ascii_lowercase().ends_with(e);
        let film = scheme != "rtsp" && (ends(".m3u8") || ends(".mpd") || shown(Path::new(path)) == Some(Shows::Film));
        if film { Shows::Film } else { Shows::Camera }
    }

    pub fn title(&self) -> String {
        self.page().map_or_else(|| host(&self.url), |p| p.site().into())
    }
}

impl Media {
    pub fn readdress(&mut self, was: &str, mut to: Link) {
        let at = |m: &Media, url: &str| m.from.iter().position(|s| matches!(s, Source::Link(l) if l.url == url));
        let Some(i) = at(self, was) else { return };
        if to.login.is_empty() && host(was) == host(&to.url) {
            to.login = self.links().find(|l| l.url == was).map(|l| l.login.clone()).unwrap_or_default();
        }
        let twin = at(self, &to.url).filter(|n| *n != i);
        (self.play.at, self.play.pos) = (to.url.clone(), 0.);
        self.from[i] = Source::Link(to);
        twin.into_iter().for_each(|n| _ = self.from.remove(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(url: &str) -> Link {
        Link { url: parse(url).unwrap().0, login: String::new() }
    }

    #[test]
    fn a_login_never_stays_in_the_address() {
        let (url, login) = parse(" rtsp://admin:p%40ss%3Aw@192.168.1.20:554/Streaming/Channels/101?x=1 ").unwrap();
        assert_eq!(url, "rtsp://192.168.1.20:554/Streaming/Channels/101?x=1");
        assert_eq!(login, Some(("admin".into(), "p@ss:w".into())));
        assert_eq!(parse("http://cam/a@b").unwrap(), ("http://cam/a@b".into(), None), "an @ in the path is not a login");
        assert_eq!(parse("rtsp://bob@cam/").unwrap().1, Some(("bob".into(), String::new())));
        assert_eq!(parse("rtsp://a%zz%4:%C3%A9@cam/").unwrap().1, Some(("a%zz%4".into(), "é".into())));
    }

    #[test]
    fn only_addresses_of_streams_are_taken() {
        for bad in ["", "  ", "hello", "file:///C:/x", "javascript:alert(1)", "rtsp://", "https://a b", "ftp://x/y", "C:\\a.mp4"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(parse("www.twitch.tv/monstercat").unwrap().0, "https://www.twitch.tv/monstercat");
        assert_eq!(parse("RTSP://Cam/A").unwrap().0, "rtsp://Cam/A");
        assert!(parse(&format!("http://a/{}", "x".repeat(LONGEST))).is_none());
        for no in ["https://www.youtube.com/@NASA", "youtube.com", "https://www.twitch.tv/directory", "https://youtu.be/abc"] {
            assert_eq!(parse(no), None, "{no}: no video there");
        }
    }

    #[test]
    fn a_wrong_address_is_changed_in_place() {
        let link = |url: &str, login: &str| Link { url: url.into(), login: login.into() };
        let of = |all: &[Link]| Media { from: all.iter().cloned().map(Source::Link).collect(), ..Media::default() };
        let (door, yard) = (link("rtsp://cam-1/live", "sealed"), link("rtsp://cam-2/live", ""));
        let mut m = of(&[door.clone(), yard.clone()]);
        m.readdress(&door.url, link("rtsp://cam-1/main", ""));
        assert_eq!(
            m,
            Media { play: m.play.clone(), ..of(&[link("rtsp://cam-1/main", "sealed"), yard.clone()]) },
            "the same camera keeps its login"
        );
        assert_eq!(m.play.at, "rtsp://cam-1/main", "and it is the one shown");
        m.readdress("rtsp://cam-1/main", link("rtsp://cam-9/main", ""));
        assert_eq!(m.links().next(), Some(&link("rtsp://cam-9/main", "")), "another one never gets it");
        m.readdress("rtsp://cam-9/main", link(&yard.url, "new"));
        assert_eq!(m.from, of(&[link(&yard.url, "new")]).from, "no address twice");
        m.readdress("rtsp://gone/", door);
        assert_eq!(m.from.len(), 1);
    }

    #[test]
    fn only_shortcuts_to_streams_are_offered() {
        for (url, yes) in [
            ("https://www.youtube.com/watch?v=dQw4w9WgXcQ", true),
            ("https://twitch.tv/x", true),
            ("https://www.youtube.com/@NASA", false),
            ("rtsp://cam/1", true),
            ("https://x.tv/live.m3u8", true),
            ("https://example.org/", false),
            ("http://cam/video.mjpg", false),
            ("steam://run/1", false),
        ] {
            assert_eq!(streams(url), yes, "{url}");
            assert_eq!(shortcut(&format!("[InternetShortcut]\r\nIconIndex=0\r\nurl = {url}\r\n")), yes.then_some(url));
        }
        assert_eq!((shortcut(""), shortcut("[InternetShortcut]\nBASEURL=rtsp://a/")), (None, None));
    }

    #[test]
    fn a_list_of_channels_gives_each_of_them() {
        let list = "#EXTM3U\n#EXTINF:-1,One\nhttps://x.tv/1.m3u8\n\n#EXTINF:-1,Two\r\n rtsp://cam/2 \r\nC:\\a.mp4\n";
        assert_eq!(playlist(list), ["https://x.tv/1.m3u8", "rtsp://cam/2"]);
        assert!(playlist("#EXTM3U\n#EXT-X-TARGETDURATION:6\nhttps://x.tv/seg0.ts\n").is_empty(), "the pieces of one stream");
    }

    #[test]
    fn each_address_goes_to_the_right_player() {
        for (url, shows) in [
            ("rtsp://cam/live.mp4", Shows::Camera),
            ("https://x.tv/live/index.m3u8?token=1", Shows::Film),
            ("https://x.tv/a.MP4", Shows::Film),
            ("http://cam/video.mjpg", Shows::Camera),
            ("http://cam/snapshot.jpg", Shows::Camera),
            ("https://youtu.be/dQw4w9WgXcQ", Shows::Page),
            ("https://m.youtube.com/watch?v=dQw4w9WgXcQ", Shows::Page),
            ("https://www.twitch.tv/monstercat", Shows::Page),
            ("https://notyoutube.com/a.mp4", Shows::Film),
        ] {
            assert_eq!(to(url).shows(), shows, "{url}");
        }
        assert_eq!((to("https://youtu.be/dQw4w9WgXcQ").title(), to("rtsp://u:p@Cam-1:554/x").title()), ("YouTube".into(), "cam-1".into()));
        assert_eq!(host("http://[fe80::1]:80/x"), "[fe80::1]");
    }
}
