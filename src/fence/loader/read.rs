use super::super::roots;
use crate::{
    app::Item,
    domain::{
        Sort, Tab,
        faces::Faces,
        kind,
        order::{self, Meta},
        pins::key,
        system::Sys,
    },
    shell::{self, thumb::Thumb},
    store,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

const THUMB_BUDGET: usize = 48 << 20;

pub(super) type Thumbs = HashMap<PathBuf, Arc<Thumb>>;
pub(super) type How = (Option<i32>, bool, Thumbs);

#[derive(Default)]
pub(super) struct Read {
    pub items: Vec<Item>,
    pub missing: bool,
    pub root: Option<u64>,
}

fn meta(p: &Path) -> Meta {
    let md = fs::metadata(p).ok();
    let secs =
        |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let (modified, created) = md.as_ref().map_or((0, 0), |m| (secs(m.modified()), secs(m.created())));
    let (dir, size) = md.as_ref().map_or((false, 0), |m| (m.is_dir(), m.len()));
    Meta { name: store::name(p), dir, modified, created, size }
}

fn shown(tab: &Tab, p: &Path) -> bool {
    let name = store::name(p);
    !name.eq_ignore_ascii_case("desktop.ini") && (tab.shows(&name) || p.is_dir())
}

pub(super) fn thumbable(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(kind::thumbable)
}

fn thumb(p: &Path, m: &Meta, size: Option<i32>, prev: &Thumbs) -> Option<Arc<Thumb>> {
    let size = size.filter(|_| thumbable(p))?;
    let stamp = (m.modified, m.size, size);
    if let Some(t) = prev.get(p).filter(|t| t.stamp == stamp) {
        return Some(t.clone());
    }
    crate::perf::mark("thumb", 0, 0.);
    shell::thumb::thumbnail(p, size).map(|t| Arc::new(Thumb { stamp, ..t }))
}

pub(super) fn load(tab: &Tab, px: i32, how: How, faces: &Faces) -> Read {
    if tab.note.is_some() {
        return Read::default();
    }
    #[cfg(debug_assertions)]
    crate::perf::slow(if super::far(tab) { "RDI_SLOW_SHARE" } else { "RDI_SLOW_LOAD" });
    let dir = store::tab_dir(tab);
    let listed = store::list(&dir).ok();
    let root = if tab.portal.is_some() && listed.is_some() && !super::far(tab) { roots::of(&dir) } else { None };
    let missing = listed.is_none();
    let items = items(tab, listed, how, faces);
    crate::perf::span("icons", 0, || shell::ready(items.iter().filter(|i| i.thumb.is_none()).map(|i| i.icon), px));
    Read { missing, items, root }
}

fn items(tab: &Tab, listed: Option<Vec<PathBuf>>, (thumbs, rich, prev): How, faces: &Faces) -> Vec<Item> {
    let dir = store::tab_dir(tab);
    let gone = listed.is_none() && tab.portal.is_some();
    let gaps = order::gaps(&tab.order).filter(|_| tab.sort == Sort::Custom && !gone).map(|g| dir.join(g));
    let pinned = tab.pins.iter().map(|p| p.path.clone()).filter(|p| p.exists());
    let files = listed.into_iter().flatten().chain(pinned).filter(|p| shown(tab, p));
    let paths: Vec<PathBuf> = tab.system.iter().map(|s| s.path()).chain(files).chain(gaps).collect();
    let metas: Vec<Meta> = paths.iter().map(|p| meta(p)).collect();
    let mut budget = THUMB_BUDGET;
    order::arrange(&metas, (tab.sort, tab.desc), &tab.order)
        .into_iter()
        .map(|i| {
            if super::gap(&paths[i]) {
                return Item { path: paths[i].clone(), name: vec![], icon: -1, thumb: None, info: None };
            }
            let sys = Sys::of(&paths[i]);
            let (icon, name) = sys.map_or_else(|| shell::info(&paths[i]), shell::system::info);
            let face = faces.get(&key(&paths[i])).and_then(|(file, index)| shell::face(file, *index));
            let icon = face.unwrap_or(icon);
            let info = (rich && sys.is_none()).then(|| Box::new(shell::details::info(&paths[i], &metas[i])));
            let thumb = thumb(&paths[i], &metas[i], thumbs.filter(|_| budget > 0 && face.is_none()), &prev);
            budget = budget.saturating_sub(thumb.as_ref().map_or(0, |t| t.px.len().saturating_mul(4)));
            Item { path: paths[i].clone(), name, icon, thumb, info }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pins::Pin;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rdi-load-{tag}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(tab: &Tab) -> (Vec<String>, bool) {
        let Read { items, missing, .. } = load(tab, 32, (None, false, Thumbs::new()), &Faces::new());
        (items.iter().map(|i| store::name(&i.path)).collect(), missing)
    }

    #[test]
    fn a_missing_portal_shows_no_separator_so_it_can_say_it_is_missing() {
        let d = dir("gone");
        let mut tab = Tab { portal: Some(d.clone()), sort: Sort::Custom, order: vec!["|line|1".into()], ..Tab::default() };
        assert_eq!(names(&tab), (vec!["|line|1".to_string()], false));
        tab.portal = Some(d.join("nowhere"));
        assert_eq!(names(&tab), (vec![], true));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_files_kept_on_the_desktop_follow_the_filter_too() {
        let d = dir("pins");
        let pin = |n: &str| {
            fs::write(d.join(n), "x").unwrap();
            Pin { path: d.join(n), ..Pin::default() }
        };
        let mut tab = Tab { id: u64::MAX, pins: vec![pin("a.txt"), pin("b.pdf")], ..Tab::default() };
        assert_eq!(names(&tab).0, ["a.txt", "b.pdf"]);
        tab.filter = "*.pdf".into();
        assert_eq!(names(&tab).0, ["b.pdf"]);
        fs::remove_dir_all(d).unwrap();
    }
}
