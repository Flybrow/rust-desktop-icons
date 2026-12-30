use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::PathBuf;

pub type Size = (i32, i32);
pub type Login = (String, String);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    Film(String),
    Camera(String, Option<Login>),
    Page(String),
    Any(String, Option<Login>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub crop: [f32; 4],
    pub size: Size,
    pub at: (i32, i32),
    pub radii: [i32; 4],
    pub shown: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub what: What,
    pub owner: isize,
    pub place: Place,
    pub play: bool,
    pub from: f64,
    pub sound: (u8, bool),
    pub looped: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    Open(Box<Start>),
    Place(Place),
    Play(bool),
    Seek(f64),
    Sound(u8, bool),
    Snap(PathBuf),
    Close,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum News {
    Surface(isize),
    Window(isize),
    Size(i32, i32),
    Playing,
    Paused,
    Waiting,
    Time(f64, Option<f64>),
    Ended,
    Refused,
    Unreachable(String),
    Unsupported(String),
    Kept(PathBuf),
    Sound(u8, bool),
    Key(u16),
}

pub(super) fn line<T: Serialize>(id: u64, v: &T) -> String {
    let mut s = serde_json::to_string(&(id, v)).unwrap_or_default();
    s.push('\n');
    s
}

pub(super) fn read<T: DeserializeOwned>(line: &str) -> Option<(u64, T)> {
    serde_json::from_str(line.trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_and_news_cross_the_pipe_one_per_line() {
        let start = Start {
            what: What::Camera("rtsp://cam/é\n".into(), Some(("a".into(), "b\"c".into()))),
            owner: -5,
            place: Place { crop: [0., 0.25, 1., 0.75], size: (320, 180), at: (-7, 9), radii: [8, 8, 0, 0], shown: true },
            play: true,
            from: 12.5,
            sound: (80, false),
            looped: false,
        };
        for o in [Order::Open(start.into()), Order::Seek(3.25), Order::Snap(r"C:\a b.jpg".into()), Order::Close] {
            let l = line(7, &o);
            assert!(l.ends_with('\n') && l.matches('\n').count() == 1);
            assert_eq!(read::<Order>(&l), Some((7, o)));
        }
        for n in [News::Time(1.5, None), News::Time(1.5, Some(9.)), News::Surface(77), News::Unsupported("x".into())] {
            assert_eq!(read::<News>(&line(u64::MAX, &n)), Some((u64::MAX, n)));
        }
        assert_eq!((read::<News>("garbage"), read::<Order>("")), (None, None));
    }
}
