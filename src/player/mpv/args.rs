use crate::{domain::codes::escape_part, player::orders::Login};

pub const CACHE: &str = "cache";
const ALWAYS: [&str; 48] = [
    "config=no",
    "terminal=no",
    "idle=yes",
    "force-window=yes",
    "keep-open=yes",
    "keep-open-pause=no",
    "vo=gpu-next",
    "gpu-api=d3d11",
    "gpu-context=d3d11",
    "hwdec=auto-safe",
    "hwdec-extra-frames=3",
    "profile=fast",
    "gpu-shader-cache-dir=cache",
    "icc-cache=no",
    "screenshot-jpeg-quality=92",
    "panscan=1",
    "aid=no",
    "sid=no",
    "volume=0",
    "audio-display=no",
    "audio-client-name=Rust Desktop Icons",
    "demuxer-max-bytes=16MiB",
    "demuxer-max-back-bytes=0",
    "directory-mode=ignore",
    "network-timeout=15",
    "osc=no",
    "osd-level=0",
    "osd-bar=no",
    "ytdl=no",
    "load-scripts=no",
    "load-auto-profiles=no",
    "load-commands=no",
    "load-console=no",
    "load-positioning=no",
    "load-select=no",
    "load-stats-overlay=no",
    "media-controls=no",
    "stop-screensaver=no",
    "taskbar-progress=no",
    "drag-and-drop=no",
    "window-dragging=no",
    "sub-auto=no",
    "cover-art-auto=no",
    "input-default-bindings=no",
    "input-builtin-bindings=no",
    "input-vo-keyboard=no",
    "input-cursor=no",
    "input-media-keys=no",
];

pub fn options(pane: isize, pipe: isize, source: &str, live: bool) -> Vec<String> {
    let live = (live && quick(source)).then_some("profile=low-latency");
    let rtsp = camera(source).then_some("demuxer-lavf-o-add=timeout=8000000");
    let own = [format!("--wid={pane}"), format!("--input-ipc-client=handle://{pipe}")];
    let given = ALWAYS.iter().chain(&live).chain(&rtsp).map(|o| if o.contains(' ') { format!("\"--{o}\"") } else { format!("--{o}") });
    given.chain(own).collect()
}

fn is(source: &str, schemes: &[&str]) -> bool {
    source.split_once("://").is_some_and(|(s, _)| schemes.iter().any(|o| s.eq_ignore_ascii_case(o)))
}

pub fn camera(source: &str) -> bool {
    is(source, &["rtsp", "rtsps"])
}

pub fn quick(source: &str) -> bool {
    let path = source.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    path.contains("://") && !is(source, &["file"]) && ![".m3u8", ".m3u", ".mpd"].iter().any(|e| path.ends_with(e))
}

pub fn signed(address: &str, (user, password): &Login) -> String {
    match address.split_once("://") {
        Some((scheme, rest)) => format!("{scheme}://{}:{}@{rest}", escape_part(user), escape_part(password)),
        None => address.into(),
    }
}

pub fn view((w, h): (i32, i32), [l, t, r, b]: [f32; 4], stage: (i32, i32)) -> Option<[f64; 3]> {
    let [l, t, r, b] = [l, t, r, b].map(f64::from);
    let (x, y) = (stage.0 as f64 / w as f64, stage.1 as f64 / h as f64);
    let zoom = ((x / (r - l)).max(y / (b - t)) / x.max(y)).log2();
    let all = [zoom, 0.5 - (l + r) / 2., 0.5 - (t + b) / 2.].map(|v| (v * 1e4).round() / 1e4 + 0.);
    (w > 0 && h > 0 && stage.0 > 0 && stage.1 > 0 && l < r && t < b && all.iter().all(|v| v.is_finite())).then_some(all)
}
