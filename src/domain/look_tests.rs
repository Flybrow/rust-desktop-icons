use super::*;

#[test]
fn opacity_steps() {
    assert_eq!((Look::alpha_for(30), Look::alpha_for(100), Look::alpha_for(500)), (76, 255, 255));
    assert_eq!(Look { alpha: Look::alpha_for(70), ..Look::default() }.percent(), 70);
    assert_eq!((Look::alpha_for(10), Look { alpha: Look::MIN, ..Look::default() }.percent()), (Look::MIN, 10));
    assert_eq!(Look::PERCENTS.map(|p| Look { alpha: Look::alpha_for(p), ..Look::default() }.percent()), Look::PERCENTS);
}

#[test]
fn low_opacity_is_kept_as_written() {
    assert_eq!((Look { alpha: 50, ..Look::default() }.sanitized().alpha, Look { alpha: 3, ..Look::default() }.sanitized().alpha), (50, 25));
}

#[test]
fn colors_lose_their_alpha_byte_and_labels_read_well() {
    let l = Look { label_color: Some(0xFF12_3456), bar_color: Some(0x8001_0203), tint: Some(0xFF00_0001), ..Look::default() }.sanitized();
    assert_eq!((l.label_color, l.bar_color, l.tint), (Some(0x12_3456), Some(0x01_0203), Some(1)));
    assert_eq!(Look::label(50), "50%");
}

#[test]
fn corners_default_to_the_old_radius_and_survive_unknown_values() {
    assert_eq!(Corner::ALL.map(Corner::px), [0, 4, 6, 8, 12, 16]);
    assert_eq!(Look::default().corner.px(), 8);
    assert_eq!((Corner::Square.label("Square"), Corner::Medium.label("Square")), ("Square".into(), "6 px".into()));
    let l: Look = serde_json::from_str(r#"{"corner": "Pill"}"#).unwrap();
    assert_eq!(l.corner, Corner::Round);
    let l: Look = serde_json::from_str(r#"{"corner": "Square"}"#).unwrap();
    assert_eq!(l.corner, Corner::Square);
}

#[test]
fn each_corner_can_have_its_own_radius() {
    let mut l = Look::default();
    assert_eq!((l.radii(), l.uniform()), ([8; 4], Some(Corner::Round)));
    l.set_corner(Some(Spot::BottomLeft), Corner::Square);
    assert_eq!((l.radii(), l.uniform()), ([8, 8, 8, 0], None), "radii go top left, top right, bottom right, bottom left");
    assert_eq!((l.corner_at(Spot::BottomLeft), l.corner_at(Spot::TopRight)), (Corner::Square, Corner::Round));
    l.set_corner(Some(Spot::TopRight), Corner::Larger);
    assert_eq!(l.radii(), [8, 16, 8, 0]);
    let json = serde_json::to_string(&l).unwrap();
    assert_eq!(serde_json::from_str::<Look>(&json).unwrap(), l);
    l.set_corner(None, Corner::Small);
    assert_eq!((l.radii(), l.uniform(), l.corners), ([4; 4], Some(Corner::Small), None), "one radius for all clears the others");
    l.set_corner(Some(Spot::TopLeft), Corner::Large);
    [Spot::TopRight, Spot::BottomRight, Spot::BottomLeft].into_iter().for_each(|s| l.set_corner(Some(s), Corner::Large));
    assert_eq!((l.uniform(), l.corners), (Some(Corner::Large), None), "four equal corners become one radius again");
    assert!(!serde_json::to_string(&Look::default()).unwrap().contains("corners"));
    let odd: Look = serde_json::from_str(r#"{"corner": "Small", "corners": ["Square", "Pill", "Large", "Round"]}"#).unwrap();
    assert_eq!((odd.corners, odd.corner), (None, Corner::Small), "an unknown radius keeps the shared one");
    let same: Look = serde_json::from_str(r#"{"corners": ["Small", "Small", "Small", "Small"]}"#).unwrap();
    assert_eq!((same.sanitized().uniform()), Some(Corner::Small));
}

#[test]
fn an_option_that_hides_another_one_turns_it_off() {
    let mut l = Look { wallpaper: true, ..Look::default() };
    l.recolor(0x12_3456);
    assert_eq!((l.color, l.wallpaper), (0x12_3456, false), "a color picked by hand shows, whatever the wallpaper gave");
    l.flip_bar_hover();
    assert_eq!((l.bar_hover, l.borderless), (true, false));
    l.flip_borderless();
    assert_eq!((l.bar_hover, l.borderless), (false, true), "without a title area there is no bar to wait for");
    l.flip_bar_hover();
    assert_eq!((l.bar_hover, l.borderless), (true, false));
    l.flip_bar_hover();
    l.flip_borderless();
    l.flip_borderless();
    assert_eq!((l.bar_hover, l.borderless), (false, false));
}
