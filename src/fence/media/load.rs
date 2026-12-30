use super::super::shot::{How, Shot, Stamp, stamp};
use crate::{
    domain::media::{Media, Shows, Source, border::Border, natural, order, shown, step},
    store,
};
use std::{
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

const DEEPEST: usize = 8;
const MOST: usize = 5_000;
const TRIES: usize = 24;
const UNSEEN: u32 = 0x2 | 0x4;
const ONLINE: u32 = 0x40_0000;

pub(super) struct Ask {
    pub tab: u64,
    pub turn: u64,
    pub now: Arc<AtomicU64>,
    pub media: Media,
    pub index: usize,
    pub by: i32,
    pub room: (i32, i32),
    pub known: Option<(String, Stamp)>,
}

pub(super) enum Found {
    Nothing,
    Same,
    Photo(Box<Shot>),
    Film(Source, Box<Shot>),
}

pub(super) struct Got {
    pub tab: u64,
    pub turn: u64,
    pub by: i32,
    pub count: usize,
    pub index: usize,
    pub at: Option<String>,
    pub found: Found,
}

fn seed() -> u64 {
    static SEED: LazyLock<u64> =
        LazyLock::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs()));
    *SEED
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, bool)>) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    for e in list.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if out.len() >= MOST || m.file_attributes() & UNSEEN != 0 || m.file_type().is_symlink() {
            continue;
        }
        let p = e.path();
        if !m.is_dir() {
            if shown(&p).is_some() {
                out.push((p, m.file_attributes() & ONLINE != 0));
            }
        } else if depth < DEEPEST {
            walk(&p, depth + 1, out);
        }
    }
}

fn inside(dir: &Path) -> Vec<Source> {
    let mut all = vec![];
    walk(dir, 0, &mut all);
    let here = all.iter().any(|f| !f.1);
    let mut names: Vec<(String, PathBuf)> =
        all.into_iter().filter(|f| !(here && f.1)).map(|(p, _)| (p.to_string_lossy().into_owned(), p)).collect();
    names.sort_by(|a, b| natural(&a.0, &b.0));
    names.into_iter().map(|(_, p)| Source::File(p)).collect()
}

pub(in crate::fence) fn dirs(m: &Media) -> (Vec<PathBuf>, bool) {
    let remote = |p: &&Path| crate::shell::remote(&p.to_string_lossy());
    let (far, near): (Vec<&Path>, Vec<&Path>) = m.from.iter().filter_map(Source::path).partition(remote);
    let mut out: Vec<PathBuf> = vec![];
    for p in near {
        let dir = if p.is_dir() { Some(p.to_path_buf()) } else { p.parent().map(PathBuf::from) };
        out.extend(dir.filter(|d| !out.contains(d)));
    }
    (out, !far.is_empty())
}

pub(super) fn listed(from: &[Source]) -> Vec<Source> {
    from.iter()
        .flat_map(|s| match s {
            Source::File(p) if p.is_dir() => inside(p),
            s => vec![s.clone()],
        })
        .collect()
}

fn photo(p: &Path, ask: &Ask) -> Option<Found> {
    if ask.known.as_ref().is_some_and(|(key, was)| Path::new(key) == p && stamp(p) == Some(*was)) {
        return Some(Found::Same);
    }
    let how = How { fill: ask.media.fill, framed: ask.media.border != Border::None };
    Shot::take(p, how, ask.room).map(|s| Found::Photo(s.into()))
}

fn film(of: &Source, ask: &Ask) -> Found {
    let still = store::still(ask.tab, &of.name());
    let shot = Shot::film(&still, of.name(), ask.media.fill, ask.room);
    if of.shows() == Some(Shows::Camera) {
        let _ = std::fs::remove_file(still);
    }
    Found::Film(of.clone(), shot.into())
}

pub(super) fn find(ask: &Ask) -> Option<Got> {
    #[cfg(debug_assertions)]
    crate::perf::slow("RDI_SLOW_MEDIA");
    let all = order(listed(&ask.media.from), ask.media.shuffle.then(seed));
    let got = |index: usize, found: Found| {
        let at = all.get(index).map(Source::name);
        Some(Got { tab: ask.tab, turn: ask.turn, by: ask.by, count: all.len(), index, at, found })
    };
    let Some(first) = step(&all, &ask.media.play.at, ask.index, ask.by) else { return got(0, Found::Nothing) };
    let on = if ask.by < 0 { all.len() - 1 } else { 1 };
    let mut at = first;
    for _ in 0..all.len().min(TRIES) {
        if ask.now.load(Relaxed) != ask.turn {
            return None;
        }
        let found = match (&all[at], all[at].shows()) {
            (Source::File(p), Some(Shows::Photo)) => photo(p, ask),
            (Source::File(p), Some(_)) => p.is_file().then(|| film(&all[at], ask)),
            (Source::Link(_), _) => Some(film(&all[at], ask)),
            _ => None,
        };
        if let Some(found) = found {
            return got(at, found);
        }
        at = (at + on) % all.len();
    }
    got(first, Found::Nothing)
}

pub(super) fn title(from: &[Source]) -> Option<String> {
    let stem = |p: &Path| p.file_stem().map(|n| n.to_string_lossy().into_owned());
    match from {
        [] => None,
        [Source::Link(l)] => Some(l.title()),
        [Source::File(p)] => {
            if p.is_dir() {
                Some(store::name(p))
            } else {
                stem(p)
            }
        }
        [first, ..] => first.path().and_then(Path::parent).map(store::name).or_else(|| Some(first.name())),
    }
    .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str, files: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rdi-media-{tag}-{}", std::process::id()));
        for f in files {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), "x").unwrap();
        }
        d
    }

    fn names(d: &Path, all: &[Source]) -> Vec<String> {
        all.iter().map(|s| s.path().unwrap().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/")).collect()
    }

    #[test]
    fn a_folder_shows_its_pictures_and_those_of_its_folders_in_order() {
        let d = tree("walk", &["img10.jpg", "img2.JPG", "notes.txt", "b/clip.mp4", "b/deep/1.png", "a/9.webp"]);
        let one = Source::File(d.join("notes.txt"));
        let all = listed(&[Source::File(d.clone()), one]);
        assert_eq!(names(&d, &all), ["a/9.webp", "b/clip.mp4", "b/deep/1.png", "img2.JPG", "img10.jpg", "notes.txt"]);
        std::fs::remove_dir_all(&d).unwrap();
        assert!(listed(&[Source::File(d.clone())]).len() == 1, "a folder that is gone keeps its place");
    }

    #[test]
    fn the_folders_of_this_pc_are_watched_and_a_share_is_never_waited_for() {
        let d = tree("dirs", &["a.jpg", "in/b.jpg"]);
        let file = |p: &str| Source::File(d.join(p));
        let mut m = Media { from: vec![file("a.jpg"), Source::File(d.clone()), file("in/b.jpg"), file("gone.jpg")], ..Media::default() };
        assert_eq!(dirs(&m), (vec![d.clone(), d.join("in")], false));
        m.from = vec![Source::File(r"\\rdi.invalid\photos".into())];
        let began = std::time::Instant::now();
        assert_eq!(dirs(&m), (vec![], true));
        assert!(began.elapsed().as_millis() < 200);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_cannot_be_read_is_skipped_in_the_direction_asked() {
        let d = tree("skip", &["a.jpg", "b.mp4", "c.jpg"]);
        let ask = |at: &str, by: i32| Ask {
            tab: 1,
            turn: 1,
            now: Arc::new(AtomicU64::new(1)),
            media: Media {
                from: vec![Source::File(d.clone())],
                play: crate::domain::media::Play { at: d.join(at).to_string_lossy().into_owned(), ..Default::default() },
                ..Media::default()
            },
            index: 0,
            by,
            room: (10, 10),
            known: None,
        };
        for (at, by) in [("a.jpg", 0), ("a.jpg", 1), ("c.jpg", -1), ("c.jpg", 1), ("b.mp4", 0), ("b.mp4", 3)] {
            let got = find(&ask(at, by)).unwrap();
            assert_eq!((got.count, got.index, matches!(got.found, Found::Film(..))), (3, 1, true), "{at} {by}: only the film can be shown");
        }
        std::fs::remove_file(d.join("b.mp4")).unwrap();
        assert!(matches!(find(&ask("a.jpg", 1)).unwrap().found, Found::Nothing));
        let late = Ask { turn: 2, ..ask("a.jpg", 1) };
        assert!(find(&late).is_none(), "nothing more is read once another picture was asked for");
        std::fs::remove_dir_all(&d).unwrap();
        assert!(matches!(find(&ask("a.jpg", 0)), Some(Got { count: 1, found: Found::Nothing, .. })));
    }

    #[test]
    fn a_new_zone_is_named_after_what_it_shows() {
        let d = tree("name", &["Trip/a b.jpg"]);
        let file = |p: &str| Source::File(d.join(p));
        assert_eq!(title(&[file("Trip")]).as_deref(), Some("Trip"));
        assert_eq!(title(&[file("Trip/a b.jpg")]).as_deref(), Some("a b"));
        assert_eq!(title(&[file("Trip/a b.jpg"), file("Trip/c.jpg")]).as_deref(), Some("Trip"));
        assert_eq!(title(&[]), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
