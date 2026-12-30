use super::args::{camera, view};
use crate::player::orders::News;
use serde_json::{Value, json};

const WATCHED: [&str; 6] = ["pause", "eof-reached", "paused-for-cache", "video-params", "seekable", "duration"];
pub const TICK_MS: u32 = 500;
const LATE: u32 = 30_000 / TICK_MS;
const STUCK: u32 = 12_000 / TICK_MS;
const TIME: i64 = 1;
const HELLO: i64 = 2;
const SHOT: i64 = 3;
const SHORTEST: f64 = 1.;

#[derive(Debug, PartialEq)]
pub enum Act {
    Tell(News),
    Say(Value),
    Show,
    Shot(bool),
}

#[derive(Default)]
pub struct Talk {
    source: String,
    live: bool,
    part: Option<([f32; 4], (i32, i32))>,
    size: Option<(i32, i32)>,
    view: [f64; 3],
    from: f64,
    sent: bool,
    drawn: bool,
    started: bool,
    paused: bool,
    eof: bool,
    seekable: bool,
    again: bool,
    looped: bool,
    starved: bool,
    over: bool,
    told: Option<News>,
    time: f64,
    length: Option<f64>,
    still: u32,
    why: Option<&'static str>,
}

fn order(words: Value) -> Act {
    Act::Say(json!({ "command": words }))
}

fn set(name: &str, value: Value) -> Act {
    order(json!(["set_property", name, value]))
}

fn rewind(to: f64) -> Act {
    order(json!(["seek", to, "absolute"]))
}

pub fn shot(to: &str) -> Act {
    Act::Say(json!({ "command": ["screenshot-to-file", to, "video"], "request_id": SHOT }))
}

fn cause(text: &str) -> Option<&'static str> {
    let code = ["HTTP error ", "failed: "].iter().find_map(|k| text.split_once(k)?.1.get(..3)?.parse::<u16>().ok());
    match code {
        Some(401 | 403 | 407) => Some("login"),
        Some(404 | 410) => Some("gone"),
        _ => text.trim_end().ends_with("No such file or directory").then_some("gone"),
    }
}

impl Talk {
    pub fn new(source: &str, live: bool) -> Self {
        Self { source: source.into(), live, ..Self::default() }
    }

    pub fn hello(&self) -> Vec<Act> {
        let watch = WATCHED
            .iter()
            .zip(1..)
            .filter(|(name, _)| **name != "duration" || !self.live)
            .map(|(name, id)| order(json!(["observe_property", id, name])));
        let logs = order(json!(["request_log_messages", "error"]));
        let ready = Act::Say(json!({ "command": ["get_property", "mpv-version"], "request_id": HELLO }));
        watch.chain([logs, ready]).collect()
    }

    pub fn idle(&self) -> bool {
        self.over || (self.started && (self.paused || self.eof))
    }

    pub fn part(&mut self, crop: [f32; 4], stage: (i32, i32)) -> Vec<Act> {
        self.part = Some((crop, stage));
        self.viewed()
    }

    fn viewed(&mut self) -> Vec<Act> {
        let new = self.size.zip(self.part).and_then(|(size, (crop, stage))| view(size, crop, stage));
        let old = self.view;
        self.view = new.unwrap_or(old);
        let each = ["video-zoom", "video-pan-x", "video-pan-y"].into_iter().zip(old.into_iter().zip(self.view));
        each.filter(|(_, (old, new))| old != new).map(|(name, (_, new))| set(name, new.into())).collect()
    }

    pub fn play(&mut self, on: bool) -> Vec<Act> {
        let again = (on && self.eof && !self.over).then(|| self.restart());
        again.into_iter().chain([set("pause", (!on).into())]).collect()
    }

    pub fn repeat(&mut self, on: bool) -> Option<Act> {
        self.again = on && !self.live;
        self.rewound()
    }

    fn rewound(&mut self) -> Option<Act> {
        let on = self.again && self.seekable;
        (std::mem::replace(&mut self.looped, on) != on).then(|| set("loop-file", if on { "inf" } else { "no" }.into()))
    }

    fn restart(&mut self) -> Act {
        (self.eof, self.from, self.time) = (false, 0., 0.);
        if self.seekable { rewind(0.) } else { self.load() }
    }

    pub fn seek(&mut self, to: f64) -> Option<Act> {
        let to = if to.is_finite() { to.max(0.) } else { 0. };
        self.from = to;
        self.sent.then(|| rewind(to))
    }

    pub fn tick(&mut self) -> Vec<Act> {
        self.still += 1;
        let late = if self.started { self.live && !self.idle() && self.still > STUCK } else { !self.over && self.still > LATE };
        if late {
            return self.fail(News::Unreachable("timeout".into()));
        }
        if self.started && !self.idle() { vec![self.ask()] } else { vec![] }
    }

    fn ask(&self) -> Act {
        Act::Say(json!({ "command": ["get_property", "time-pos"], "request_id": TIME }))
    }

    pub fn fail(&mut self, why: News) -> Vec<Act> {
        if std::mem::replace(&mut self.over, true) { vec![] } else { vec![Act::Tell(why)] }
    }

    pub fn hear(&mut self, line: &[u8]) -> Vec<Act> {
        let Ok(v) = serde_json::from_slice::<Value>(line) else { return vec![] };
        let mut out = vec![];
        match v["event"].as_str() {
            Some("property-change") => out.extend(self.changed(v["name"].as_str().unwrap_or(""), &v["data"])),
            Some("playback-restart") => {
                (self.drawn, self.still) = (true, 0);
                out.extend(self.started.then(|| self.ask()));
            }
            Some("log-message") => self.why = cause(v["text"].as_str().unwrap_or("")).or(self.why),
            Some("end-file") if v["reason"] == "error" => return self.broken(v["file_error"].as_str().unwrap_or("")),
            None if v["request_id"] == HELLO => return vec![self.load()],
            None if v["request_id"] == SHOT => out.push(Act::Shot(v["error"] == "success")),
            None if v["request_id"] == TIME => out.extend(self.at(v["data"].as_f64())),
            _ => {}
        }
        out.extend(self.turned());
        out
    }

    fn load(&mut self) -> Act {
        self.sent = true;
        let start = if self.from > 0. { json!({ "start": self.from.to_string() }) } else { json!({}) };
        order(json!({ "name": "loadfile", "url": self.source, "flags": "replace", "options": start }))
    }

    fn broken(&mut self, error: &str) -> Vec<Act> {
        let format = (error.contains("format") || error.contains("no audio or video")) && !camera(&self.source);
        self.fail(match self.why {
            Some(why) => News::Unreachable(why.into()),
            None if format => News::Unsupported("format".into()),
            None if self.source.contains("://") => News::Unreachable("network".into()),
            None => News::Unreachable("file".into()),
        })
    }

    fn at(&mut self, time: Option<f64>) -> Option<Act> {
        let time = time.filter(|t| t.is_finite())?.max(0.);
        if time != self.time {
            (self.time, self.still) = (time, 0);
        }
        let length = self.length.filter(|l| *l > 0.);
        Some(Act::Tell(News::Time(time, length)))
    }

    fn changed(&mut self, name: &str, v: &Value) -> Vec<Act> {
        let on = v.as_bool() == Some(true);
        match name {
            "pause" => self.paused = on,
            "eof-reached" => self.eof = on,
            "paused-for-cache" => self.starved = on,
            "duration" => self.length = v.as_f64(),
            "seekable" => {
                self.seekable = on;
                return self.rewound().into_iter().collect();
            }
            "video-params" => return self.sized(v),
            _ => {}
        }
        vec![]
    }

    fn sized(&mut self, v: &Value) -> Vec<Act> {
        let n = |k: &str| v[k].as_i64().filter(|n| (1..=65_536).contains(n)).map(|n| n as i32);
        let (Some(w), Some(h)) = (n("dw"), n("dh")) else { return vec![] };
        let (w, h) = if n("rotate").is_some_and(|turn| turn % 180 == 90) { (h, w) } else { (w, h) };
        if self.size.replace((w, h)) == Some((w, h)) {
            return vec![];
        }
        [Act::Tell(News::Size(w, h))].into_iter().chain(self.viewed()).collect()
    }

    fn turned(&mut self) -> Vec<Act> {
        if self.over || !self.drawn || self.size.is_none() {
            return vec![];
        }
        let first = (!std::mem::replace(&mut self.started, true)).then_some(Act::Show);
        let now = match () {
            _ if self.eof && self.live => return self.fail(News::Unreachable("ended".into())),
            _ if self.eof && self.again && !self.seekable && self.time > SHORTEST => return vec![self.restart()],
            _ if self.eof => News::Ended,
            _ if self.paused => News::Paused,
            _ if self.starved => News::Waiting,
            _ => News::Playing,
        };
        if self.told.as_ref() == Some(&now) {
            return vec![];
        }
        self.told = Some(now.clone());
        self.still = 0;
        first.into_iter().chain([Act::Tell(now), self.ask()]).collect()
    }
}
