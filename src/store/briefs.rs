use crate::domain::{
    Config,
    media::Source,
    names::{brief, is_brief},
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub(super) const STILLS: &str = "media";

pub(super) fn ours(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(k, ext)| is_brief(k) && matches!(ext, "px" | "jpg" | "part"))
}

pub(super) fn sweep(dir: &Path, keep: &HashSet<PathBuf>) {
    for p in fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        if ours(&super::name(&p)) && !keep.contains(&p) {
            let _ = fs::remove_file(p);
        }
    }
}

pub fn still(tab: u64, of: &str) -> PathBuf {
    super::root().join(STILLS).join(format!("{}.jpg", brief(&format!("{tab}/{of}"))))
}

pub fn prune_stills(c: &Config) {
    let tabs = c.fences.iter().flat_map(|f| &f.tabs).filter_map(|t| Some((t.id, t.media.as_ref()?)));
    let kept = |(id, m): (u64, &crate::domain::media::Media)| {
        let names: Vec<String> = m.from.iter().map(Source::name).chain([m.play.at.clone()]).collect();
        names.into_iter().map(move |n| still(id, &n)).collect::<Vec<_>>()
    };
    sweep(&super::root().join(STILLS), &tabs.flat_map(kept).collect());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Fence, Look, Tab};

    #[test]
    fn only_our_own_small_files_are_deleted() {
        assert!(["0123456789abcdef.px", "0123456789abcdef.jpg", "0123456789abcdef.part"].iter().all(|n| ours(n)));
        assert!(
            !["photo.px", "0123456789abcdeg.px", "0123456789abcdef.png", "0123456789abcdef", "IMG_0123456789ab.jpg"]
                .iter()
                .any(|n| ours(n))
        );
        assert!(ours(&crate::store::name(&still(7, "rtsp://cam/"))));
    }

    #[test]
    fn the_stills_of_films_no_zone_shows_any_more_are_deleted() {
        let (mut f, film) = (Fence::new(3, "F", (0, 0, 300, 200), Look::default()), Source::File(r"C:\a\b.mp4".into()));
        f.tabs = vec![Tab::media(3, "M", vec![film])];
        f.tabs[0].media.as_mut().unwrap().play.at = r"C:\Trip\c.mp4".into();
        let c = Config { fences: vec![f], ..Config::default() };
        let all = [still(3, r"c:\A\b.mp4"), still(3, r"C:\Trip\c.mp4"), still(4, r"C:\a\b.mp4"), still(3, "other")];
        fs::create_dir_all(all[0].parent().unwrap()).unwrap();
        all.iter().for_each(|p| fs::write(p, "x").unwrap());
        prune_stills(&c);
        assert_eq!(all.clone().map(|p| p.exists()), [true, true, false, false]);
        all.iter().for_each(|p| _ = fs::remove_file(p));
    }
}
