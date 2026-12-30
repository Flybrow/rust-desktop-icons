use super::*;
use crate::domain::{Fence, Look, matching::Expire};

fn file(p: &str) -> Source {
    Source::File(p.into())
}

fn zone(media: Media) -> Config {
    let mut f = Fence::new(1, "A", (0, 0, 300, 200), Look::default());
    f.tabs.push(Tab { id: 2, media: Some(media), ..Tab::default() });
    Config { fences: vec![f], ..Config::default() }
}

#[test]
fn a_media_tab_holds_no_files() {
    let t = Tab::media(4, "Photos", vec![file("a.jpg")]);
    assert!(!t.files() && !t.items() && Tab::default().files() && Tab::default().items());
    let portal = Tab { portal: Some("/x".into()), ..Tab::default() };
    assert!(portal.items() && !portal.files());
    let mut c = zone(Media::default());
    let t = &mut c.fences[0].tabs[1];
    (t.kinds, t.expire, t.filter) = (vec![crate::domain::Kind::Images], Some(Expire { days: 3, fence: 1, tab: 1 }), "*.a".into());
    c.fences[0].tabs.push(Tab { id: 3, portal: Some("/p".into()), media: Some(Media::default()), ..Tab::default() });
    c.fences[0].tabs.push(Tab { id: 4, note: Some("x".into()), media: Some(Media::default()), ..Tab::default() });
    let c = c.sanitized();
    let t = &c.fences[0].tabs;
    assert_eq!((t[1].kinds.len(), t[1].expire, t[1].filter.as_str()), (0, None, ""));
    assert!(t[1].media.is_some() && t[2].media.is_none() && t[3].media.is_none());
    assert!(c.targets().iter().all(|(_, tab, _)| *tab != 2) && c.move_targets(None).iter().all(|(_, t, _)| t.media.is_none()));
    assert_eq!(c.clone().sanitized(), c);
}

#[test]
fn pictures_and_films_are_told_apart_by_their_names() {
    let of = |p: &str| shown(Path::new(p));
    assert_eq!((of("a.JPG"), of("b.heic"), of("c.webp")), (Some(Shows::Photo), Some(Shows::Photo), Some(Shows::Photo)));
    assert_eq!((of("a.MP4"), of("b.mkv"), of("c.mov")), (Some(Shows::Film), Some(Shows::Film), Some(Shows::Film)));
    assert_eq!((of("a.txt"), of("jpg"), of("a.psd"), of("photos")), (None, None, None, None));
    assert!(patterns(true).starts_with("*.jpg;") && patterns(true).contains("*.mkv") && !patterns(false).contains("*.mkv"));
}

#[test]
fn the_same_picture_is_added_once() {
    let mut m = Media::default();
    assert!(m.add([file(r"C:\P\a.jpg"), file(r"C:\P\b.jpg"), file(r"c:\p\A.JPG")]));
    assert_eq!(m.from.len(), 2);
    assert!(!m.add([file(r"C:\P\a.jpg")]));
    m.add((0..SOURCES + 50).map(|i| file(&format!("{i}.jpg"))));
    assert_eq!(m.from.len(), SOURCES);
}

#[test]
fn odd_values_do_not_reject_the_config() {
    let json = r#"{"fences":[{"id":1,"tabs":[{"id":1,"media":{"from":[{"File":"a.jpg"},{"Hologram":1},{"File":""},{"Link":{"url":"rtsp://c/"}}],
        "border":"Gold","secs":1,"play":{"at":null,"pos":-4,"volume":250}}},{"id":2,"media":7}]}]}"#;
    let c = Config::parse(json.as_bytes()).unwrap().sanitized();
    let m = c.fences[0].tabs[0].media.as_ref().unwrap();
    assert_eq!((m.from.len(), m.border, m.secs), (2, Border::None, FASTEST));
    assert_eq!((m.play.pos, m.play.volume), (0., 100));
    assert_eq!((c.fences[0].tabs[1].media.clone(), c.fences[0].tabs.len()), (None, 2));
    let again: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert_eq!(again.sanitized(), c);
}

#[test]
fn a_moved_folder_takes_its_pictures_along() {
    let mut c = zone(Media {
        from: vec![
            file(r"C:\F\1\Trip\a.jpg"),
            file(r"C:\F\1\Trip 2\a.jpg"),
            Source::Link(Link { url: "rtsp://c/".into(), ..Link::default() }),
        ],
        play: Play { at: r"C:\F\1\Trip\a.jpg".into(), ..Play::default() },
        ..Media::default()
    });
    c.look.picture = Some(r"C:\F\1\trip\back.png".into());
    assert!(c.repictured(Path::new(r"C:\F\1\Trip"), Path::new(r"D:\Trips")));
    let m = c.fences[0].tabs[1].media.as_ref().unwrap();
    assert_eq!((&m.from[0], &m.from[1]), (&file(r"D:\Trips\a.jpg"), &file(r"C:\F\1\Trip 2\a.jpg")));
    assert_eq!((m.play.at.as_str(), c.look.picture.clone()), (r"D:\Trips\a.jpg", Some(r"D:\Trips\back.png".into())));
    assert!(!c.repictured(Path::new(r"C:\F\1\Trip"), Path::new(r"D:\Trips")));
}
