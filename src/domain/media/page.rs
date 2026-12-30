#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Video { id: String, at: u32, tall: bool },
    List { id: String, first: Option<String>, at: u32 },
    Twitch(String),
    Recording { id: String, at: u32 },
    Clip(String),
}

struct Link<'a> {
    host: String,
    path: Vec<&'a str>,
    asks: Vec<(&'a str, &'a str)>,
}

const PRIVATE: [&str; 3] = ["WL", "LL", "RD"];
const NOT_CHANNELS: [&str; 24] = [
    "about",
    "clips",
    "directory",
    "downloads",
    "drops",
    "embed",
    "following",
    "friends",
    "inventory",
    "jobs",
    "login",
    "messages",
    "p",
    "prime",
    "search",
    "settings",
    "signup",
    "store",
    "subscriptions",
    "team",
    "turbo",
    "user",
    "videos",
    "wallet",
];

fn made_of(s: &str, sizes: std::ops::RangeInclusive<usize>) -> bool {
    sizes.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn secs(s: &str) -> Option<u32> {
    let (mut total, mut n) = (0u32, None::<u32>);
    for c in s.to_ascii_lowercase().chars() {
        let unit = match c {
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => {
                n = Some(n.unwrap_or(0).checked_mul(10)?.checked_add(c.to_digit(10)?)?);
                continue;
            }
        };
        total = total.checked_add(n.take()?.checked_mul(unit)?)?;
    }
    total.checked_add(n.unwrap_or(0))
}

fn split(link: &str) -> Option<Link<'_>> {
    let link = link.trim();
    let rest = match link.split_once("://") {
        Some((scheme, rest)) if ["http", "https"].iter().any(|s| scheme.eq_ignore_ascii_case(s)) => rest,
        Some((before, _)) if !before.contains(['?', '#']) => return None,
        _ => link.trim_start_matches('/'),
    };
    let (rest, mark) = rest.split_once('#').unwrap_or((rest, ""));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let pairs = query.split('&').chain(mark.split('&'));
    Some(Link {
        host: host.to_ascii_lowercase(),
        path: path.split('/').filter(|p| !p.is_empty()).collect(),
        asks: pairs.filter_map(|p| p.split_once('=')).collect(),
    })
}

impl Link<'_> {
    fn ask(&self, name: &str) -> Option<&str> {
        self.asks.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
    }

    fn at(&self) -> u32 {
        ["t", "start", "time_continue"].iter().find_map(|k| secs(self.ask(k)?)).unwrap_or(0)
    }

    fn youtube(&self) -> Option<Page> {
        let list = self.ask("list").filter(|l| made_of(l, 10..=64) && !PRIVATE.iter().any(|p| l.starts_with(p)));
        let video = |v: &str| {
            let (id, at) = (made_of(v, 11..=11).then(|| v.to_string())?, self.at());
            Some(list.map_or_else(
                || Page::Video { id: id.clone(), at, tall: self.path[0] == "shorts" },
                |l| Page::List { id: l.into(), first: Some(id.clone()), at },
            ))
        };
        let whole = || list.map(|l| Page::List { id: l.into(), first: None, at: 0 });
        match self.path[..] {
            ["watch"] => self.ask("v").map_or_else(whole, video),
            ["playlist"] | ["embed", "videoseries"] => whole(),
            ["embed", "live_stream"] => None,
            ["live" | "shorts" | "embed" | "v" | "e" | "watch", v, ..] => video(v),
            [v] if self.host == "youtu.be" => video(v),
            _ => None,
        }
    }

    fn twitch(&self) -> Option<Page> {
        let clip = |s: &str| made_of(s, 1..=128).then(|| Page::Clip(s.into()));
        let recording = |s: &str| {
            let id = s.trim_start_matches('v');
            let ok = made_of(id, 1..=20) && id.bytes().all(|b| b.is_ascii_digit());
            ok.then(|| Page::Recording { id: id.into(), at: self.at() })
        };
        let channel = |s: &str| {
            let s = s.to_ascii_lowercase();
            (made_of(&s, 1..=25) && !s.contains('-') && !NOT_CHANNELS.contains(&s.as_str())).then_some(Page::Twitch(s))
        };
        match (self.host.as_str(), &self.path[..]) {
            ("clips.twitch.tv", ["embed"]) => clip(self.ask("clip")?),
            ("clips.twitch.tv", [slug]) => clip(slug),
            ("player.twitch.tv", _) => self.ask("video").map_or_else(|| channel(self.ask("channel")?), recording),
            (_, ["videos", id]) | (_, [_, "video" | "v", id]) => recording(id),
            (_, ["clip", slug]) | (_, [_, "clip", slug]) => clip(slug),
            (_, ["popout" | "moderator", name, ..]) | (_, [name, ..]) => channel(name),
            _ => None,
        }
    }
}

pub fn page(link: &str) -> Option<Page> {
    let l = split(link)?;
    let bare = ["www.", "m.", "music.", "gaming."].iter().find_map(|p| l.host.strip_prefix(p)).unwrap_or(&l.host);
    match bare {
        "youtube.com" | "youtube-nocookie.com" | "youtu.be" => l.youtube(),
        "twitch.tv" | "clips.twitch.tv" | "player.twitch.tv" => l.twitch(),
        _ => None,
    }
}

impl Page {
    pub fn site(&self) -> &'static str {
        if matches!(self, Self::Video { .. } | Self::List { .. }) { "YouTube" } else { "Twitch" }
    }

    pub fn size(&self) -> (i32, i32) {
        if matches!(self, Self::Video { tall: true, .. }) { (720, 1280) } else { (1280, 720) }
    }

    pub fn least(&self) -> (i32, i32) {
        if self.site() == "YouTube" { (200, 200) } else { (400, 300) }
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
