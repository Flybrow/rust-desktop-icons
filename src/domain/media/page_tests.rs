use super::{Page, page};

const ID: &str = "dQw4w9WgXcQ";

fn video(at: u32) -> Option<Page> {
    Some(Page::Video { id: ID.into(), at, tall: false })
}

fn list(id: &str, first: Option<&str>) -> Option<Page> {
    Some(Page::List { id: id.into(), first: first.map(str::to_string), at: 0 })
}

#[test]
fn a_short_link_gives_the_same_video() {
    for link in [
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "https://youtu.be/dQw4w9WgXcQ",
        "https://youtu.be/dQw4w9WgXcQ?si=AbCdEf123",
        "http://m.youtube.com/watch?app=desktop&v=dQw4w9WgXcQ&feature=share",
        "music.youtube.com/watch?v=dQw4w9WgXcQ",
        "HTTPS://WWW.YouTube.com/watch?v=dQw4w9WgXcQ",
        "https://www.youtube.com/live/dQw4w9WgXcQ?feature=share",
        "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?rel=0",
        "https://www.youtube.com/v/dQw4w9WgXcQ",
        " www.youtube.com/watch?v=dQw4w9WgXcQ ",
        "//youtu.be/dQw4w9WgXcQ/",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ&start_radio=1",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=WL&index=2",
    ] {
        assert_eq!(page(link), video(0), "{link}");
    }
}

#[test]
fn a_short_is_taller_than_wide() {
    let short = page("https://youtube.com/shorts/dQw4w9WgXcQ?feature=share");
    assert_eq!(short, Some(Page::Video { id: ID.into(), at: 0, tall: true }));
    assert_eq!((short.unwrap().size(), video(0).unwrap().size()), ((720, 1280), (1280, 720)));
}

#[test]
fn a_start_time_is_read_in_every_form() {
    for (tail, at) in [
        ("?t=90", 90),
        ("?t=90s", 90),
        ("?t=1m30s", 90),
        ("?t=1h2m3s", 3723),
        ("?t=1H2M", 3720),
        ("?t=1m30", 90),
        ("?start=42", 42),
        ("?time_continue=7", 7),
        ("#t=1m30s", 90),
        ("?t=soon", 0),
        ("?t=99999999999", 0),
        ("?t=4000000000h", 0),
        ("?t=", 0),
        ("?t=ms", 0),
    ] {
        assert_eq!(page(&format!("https://youtu.be/{ID}{tail}")), video(at), "{tail}");
    }
    assert_eq!(page("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1m30s"), video(90));
    assert_eq!(page("https://www.youtube.com/embed/dQw4w9WgXcQ?start=30&autoplay=1"), video(30));
}

#[test]
fn a_playlist_starts_with_the_video_of_its_link() {
    let pl = "PLBCF2DAC6FFB574DE";
    assert_eq!(page(&format!("https://www.youtube.com/playlist?list={pl}")), list(pl, None));
    assert_eq!(page(&format!("https://www.youtube.com/embed/videoseries?list={pl}")), list(pl, None));
    assert_eq!(page(&format!("https://www.youtube.com/watch?v={ID}&list={pl}&index=3")), list(pl, Some(ID)));
    assert_eq!(page(&format!("https://youtu.be/{ID}?list={pl}")), list(pl, Some(ID)));
    assert_eq!(page("https://www.youtube.com/playlist?list=WL"), None, "a list only its owner sees");
}

#[test]
fn twitch_links_give_channels_recordings_and_clips() {
    let channel = |n: &str| Some(Page::Twitch(n.into()));
    let recording = |at: u32| Some(Page::Recording { id: "2969464989".into(), at });
    let clip = Some(Page::Clip("PoisedTalentedPuddingChefFrank-a_B".into()));
    for link in [
        "https://www.twitch.tv/GamesDoneQuick",
        "twitch.tv/gamesdonequick/",
        "https://m.twitch.tv/gamesdonequick?desktop-redirect=true",
        "https://www.twitch.tv/gamesdonequick/videos",
        "https://www.twitch.tv/popout/gamesdonequick/player",
        "https://player.twitch.tv/?channel=gamesdonequick&parent=example.com",
    ] {
        assert_eq!(page(link), channel("gamesdonequick"), "{link}");
    }
    assert_eq!(page("https://www.twitch.tv/videos/2969464989"), recording(0));
    assert_eq!(page("https://www.twitch.tv/videos/2969464989?t=1h2m3s"), recording(3723));
    assert_eq!(page("https://www.twitch.tv/gamesdonequick/v/2969464989"), recording(0));
    assert_eq!(page("https://player.twitch.tv/?video=v2969464989&parent=a.b"), recording(0));
    assert_eq!(page("https://clips.twitch.tv/PoisedTalentedPuddingChefFrank-a_B"), clip);
    assert_eq!(page("https://www.twitch.tv/x/clip/PoisedTalentedPuddingChefFrank-a_B?filter=clips"), clip);
    assert_eq!(page("https://m.twitch.tv/clip/PoisedTalentedPuddingChefFrank-a_B"), clip);
    assert_eq!(page("https://clips.twitch.tv/embed?clip=PoisedTalentedPuddingChefFrank-a_B&parent=a.b"), clip);
}

#[test]
fn other_addresses_give_nothing() {
    for bad in [
        "",
        " ",
        "https://",
        "://",
        "/",
        "https://www.youtube.com/",
        "https://www.youtube.com/watch",
        "https://www.youtube.com/watch?v=short",
        "https://www.youtube.com/watch?v=dQw4w9WgXc\"",
        "https://www.youtube.com/feed/subscriptions",
        "https://www.youtube.com/@NASA/live",
        "https://www.youtube.com/channel/UCSJ4gkVC6NrvII8umztf0Ow",
        "https://www.youtube.com/embed/live_stream?channel=UCSJ4gkVC6NrvII8umztf0Ow",
        "https://youtube.com.evil.com/watch?v=dQw4w9WgXcQ",
        "https://youtube.com@evil.com/watch?v=dQw4w9WgXcQ",
        "https://evil.com/?u=https://youtu.be/dQw4w9WgXcQ",
        "javascript://youtube.com/watch?v=dQw4w9WgXcQ",
        "ftp://youtu.be/dQw4w9WgXcQ",
        "https://vimeo.com/76979871",
        "https://www.twitch.tv/",
        "https://www.twitch.tv/directory/category/chess",
        "https://www.twitch.tv/videos/abc",
        "https://www.twitch.tv/bad-name",
        "https://player.twitch.tv/",
        "https://clips.twitch.tv/",
        "é://ü?ß=ø&",
        "%%%%",
    ] {
        assert_eq!(page(bad), None, "{bad}");
    }
}

#[test]
fn each_site_has_its_name_and_its_smallest_player() {
    let of = |l: &str| page(l).map(|p| (p.site(), p.least()));
    assert_eq!(of("https://youtu.be/dQw4w9WgXcQ"), Some(("YouTube", (200, 200))));
    assert_eq!(of("https://www.youtube.com/playlist?list=PLBCF2DAC6FFB574DE"), Some(("YouTube", (200, 200))));
    assert_eq!(of("https://www.twitch.tv/monstercat"), Some(("Twitch", (400, 300))));
}
