use crate::{
    domain::media::{
        Source,
        link::{self, Link},
        shown,
    },
    shell,
};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::IDataObject;

const LARGEST: u64 = 1 << 20;

fn ends(p: &Path, all: &[&str]) -> bool {
    p.extension().is_some_and(|e| all.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

fn read(p: &Path) -> Option<String> {
    let small = std::fs::metadata(p).is_ok_and(|m| m.len() <= LARGEST);
    Some(crate::domain::text::decoded(&small.then(|| std::fs::read(p).ok()).flatten()?))
}

pub(super) fn stream(text: &str) -> Option<Source> {
    let (url, login) = link::parse(text)?;
    Some(Source::Link(Link { url, login: login.as_ref().map(shell::seal::sealed).unwrap_or_default() }))
}

fn named(p: &Path) -> bool {
    shown(p).is_some() || ends(p, &["url", "m3u8", "m3u"])
}

pub(in crate::fence) fn takes(p: &Path) -> bool {
    named(p) || p.is_dir()
}

pub(in crate::fence) fn offered(p: &Path) -> bool {
    if ends(p, &["url"]) { !sources(p.into()).is_empty() } else { named(p) && !p.is_dir() }
}

pub(in crate::fence) fn stray(p: &Path) -> bool {
    ends(p, &["url"]) && !offered(p)
}

pub(super) fn called(p: &Path) -> String {
    let text = ends(p, &["url"]).then(|| read(p)).flatten();
    text.as_deref().and_then(link::address).map_or_else(|| p.display().to_string(), str::to_string)
}

fn sources(p: PathBuf) -> Vec<Source> {
    if ends(&p, &["url"]) {
        return read(&p).and_then(|t| stream(link::shortcut(&t)?)).into_iter().collect();
    }
    if ends(&p, &["m3u8", "m3u"]) {
        let listed: Vec<Source> = read(&p).map(|t| link::playlist(&t).into_iter().filter_map(stream).collect()).unwrap_or_default();
        return if listed.is_empty() { vec![Source::File(p)] } else { listed };
    }
    if takes(&p) { vec![Source::File(p)] } else { vec![] }
}

pub(super) fn usable(paths: Vec<PathBuf>) -> Vec<Source> {
    paths.into_iter().flat_map(sources).collect()
}

pub(in crate::fence) fn dragged(d: &IDataObject) -> Option<Source> {
    shell::link_in(d).filter(|t| link::streams(t)).and_then(|t| stream(&t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_names_a_stream_shows_the_stream() {
        let d = std::env::temp_dir().join(format!("rdi-given-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |name: &str, bytes: &[u8]| {
            std::fs::write(d.join(name), bytes).unwrap();
            d.join(name)
        };
        let of = |p: PathBuf| usable(vec![p]).iter().map(Source::name).collect::<Vec<_>>();
        assert_eq!(of(put("a.url", b"[InternetShortcut]\r\nURL=https://youtu.be/dQw4w9WgXcQ\r\n")), ["https://youtu.be/dQw4w9WgXcQ"]);
        let wide: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain("[InternetShortcut]\nURL=rtsp://cam/1".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(of(put("w.URL", &wide)), ["rtsp://cam/1"]);
        assert!(of(put("site.url", b"[InternetShortcut]\nURL=https://example.org/")).is_empty(), "a web page is no stream");
        assert_eq!(of(put("tv.m3u", b"#EXTM3U\n#EXTINF:-1,One\nhttps://x.tv/1.m3u8\nhttps://x.tv/2.m3u8\n")).len(), 2);
        let own = put("own.m3u8", b"#EXTM3U\n#EXT-X-TARGETDURATION:6\nseg0.ts\n");
        let asked = ["a.url", "w.URL", "own.m3u8", "b.JPG", "site.url", "gone.url", "a.txt", ""].map(|n| offered(&d.join(n)));
        assert_eq!(asked, [true, true, true, true, false, false, false, false], "only what can be shown is offered");
        assert_eq!(["a.url", "site.url", "gone.url", "a.txt"].map(|n| stray(&d.join(n))), [false, true, true, false]);
        assert_eq!(called(&d.join("site.url")), "https://example.org/", "a message names the page, not its file");
        assert_eq!(called(Path::new("C:\\a.txt")), "C:\\a.txt");
        assert_eq!(usable(vec![own.clone(), put("a.txt", b"x")]), [Source::File(own)]);
        assert!(takes(Path::new("a.M3U8")) && takes(&d) && !takes(Path::new("a.txt")));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
