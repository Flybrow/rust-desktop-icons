use super::{PAGE, job, news, page};

fn told(s: &str) -> String {
    news(s).map_or("nothing".into(), |n| format!("{n:?}"))
}

#[test]
fn a_message_of_the_page_becomes_news() {
    for (said, heard) in [
        ("playing", "Playing"),
        ("paused", "Paused"),
        ("waiting", "Waiting"),
        ("ended", "Ended"),
        ("time 12.50 30.00", "Time(12.5, Some(30.0))"),
        ("time 12.50 0", "Time(12.5, None)"),
        ("time 12.50", "Time(12.5, None)"),
        ("sound 0.35 0", "Sound(35, false)"),
        ("sound 1 1", "Sound(100, true)"),
        ("error refused", "Refused"),
        ("error 153", "Refused"),
        ("error 100", "Unreachable(\"gone\")"),
        ("error 2", "Unreachable(\"gone\")"),
        ("error private", "Unreachable(\"private\")"),
        ("error offline", "Unreachable(\"offline\")"),
        ("error 5", "Refused"),
    ] {
        assert_eq!(told(said), heard, "{said}");
    }
}

#[test]
fn an_odd_message_is_ignored() {
    for said in ["", " ", "sound", "sound x 0", "time", "time x", "time NaN 3", "time inf", "time -1 5", "hello", "Playing"] {
        assert_eq!(told(said), "nothing", "{said}");
    }
}

#[test]
fn the_page_has_one_place_for_its_job() {
    assert_eq!(PAGE.matches("const job = {}").count(), 1);
    assert!(PAGE.contains("strict-origin-when-cross-origin"), "YouTube refuses a page that does not say who it is");
}

#[test]
fn what_the_page_is_given_holds_nothing_but_plain_names() {
    let given = |l: &str| page(l).map(|p| job(&p).to_string()).unwrap_or_default();
    assert_eq!(given("https://youtu.be/dQw4w9WgXcQ?t=5"), r#"{"id":"dQw4w9WgXcQ","kind":"youtube","vars":{"start":5}}"#);
    assert_eq!(given("https://www.twitch.tv/videos/7?t=3723"), r#"{"kind":"twitch","vars":{"time":"1h2m3s","video":"7"}}"#);
    assert_eq!(
        given("https://www.youtube.com/playlist?list=PLBCF2DAC6FFB574DE"),
        r#"{"id":"videoseries","kind":"youtube","vars":{"list":"PLBCF2DAC6FFB574DE","listType":"playlist","start":0}}"#
    );
}
