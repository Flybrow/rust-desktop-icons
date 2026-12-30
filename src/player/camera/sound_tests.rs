use super::{
    super::{
        speaker::tests::{alone, falls_silent, sessions},
        voice::Kind,
    },
    *,
};
use std::thread::{scope, sleep};

const EACH: Duration = Duration::from_millis(20);

fn audio() -> Audio {
    Audio { kind: Kind::Alaw, payload: 8, control: String::new(), rate: 8000, channels: 1 }
}

fn packet() -> Vec<u8> {
    [&[0x80, 8][..], &[0; 10], &[0xd5; 160]].concat()
}

#[test]
fn a_camera_is_silent_until_asked() {
    let l = Level::default();
    assert_eq!(l.get(), 0.);
    for (volume, muted, heard) in [(0.5, false, 0.5), (0.5, true, 0.), (7., false, 1.), (-1., false, 0.), (f32::NAN, false, 0.)] {
        l.set(volume, muted);
        assert_eq!(l.get(), heard);
    }
}

#[test]
fn a_muted_camera_gives_the_sound_card_back() {
    let _one = alone();
    let level = Arc::<Level>::default();
    let mut s = Sound::new(audio(), level.clone());
    for (volume, heard) in [(0., false), (0.2, true), (0., false), (1., true)] {
        level.set(volume, false);
        for _ in 0..15 {
            s.hear(&packet());
            sleep(EACH);
        }
        assert_eq!(s.post.is_some(), heard, "{volume}");
        assert!(sessions().is_ok_and(|n| n == heard as usize) || sessions().is_err(), "{volume}");
    }
    let begun = Instant::now();
    drop(s);
    assert!(begun.elapsed() < Duration::from_millis(5), "nobody waits for the fade");
    assert!(sessions().is_err() || falls_silent());
}

#[test]
fn packets_never_pile_up() {
    let post = Post { link: Link::new().unwrap(), mail: Mutex::default() };
    (0..1000).for_each(|_| post.put(&packet()));
    assert_eq!(post.mail().len(), MANY);
}

#[test]
fn the_sound_card_is_given_back_when_nothing_comes_and_when_the_camera_is_left() {
    let _one = alone();
    let (level, post) = (Level::default(), Post { link: Link::new().unwrap(), mail: Mutex::default() });
    level.set(1., false);
    let feed = || {
        for _ in 0..15 {
            post.put(&packet());
            sleep(EACH);
        }
        sessions().ok()
    };
    scope(|s| {
        let thread = s.spawn(|| play(&audio(), &level, &post));
        assert_ne!(feed(), Some(0));
        sleep(IDLE + Duration::from_millis(300));
        assert_ne!(sessions().ok(), Some(1), "nothing comes");
        assert_ne!(feed(), Some(0), "it goes on");
        let begun = Instant::now();
        post.link.leave();
        thread.join().unwrap();
        assert!(begun.elapsed() < Duration::from_millis(200), "{:?}", begun.elapsed());
    });
    assert!(sessions().is_err() || falls_silent());
}
