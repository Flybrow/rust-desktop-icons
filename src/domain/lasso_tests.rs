use super::*;

const AREA: Rect = [0, 0, 1520, 775];

enum Heard {
    Taken(bool, bool, Point),
    Freed(bool, bool, Point),
    Tick(bool),
}
use Heard::*;

fn play(events: impl IntoIterator<Item = Heard>) -> (Lasso, Vec<[Point; 2]>) {
    let mut out = vec![];
    let end = events.into_iter().fold(Lasso::default(), |l, e| match e {
        Taken(list, held, at) => l.taken(list, held, at),
        Freed(list, held, at) => l.freed(list, held, at),
        Tick(held) => {
            let (next, drawn) = l.tick(held);
            out.extend(drawn);
            next
        }
    });
    (end, out)
}

fn pressed(at: Point, moved: Point) -> Vec<Heard> {
    vec![Taken(true, true, at), Freed(true, true, at), Taken(true, true, at), Freed(true, true, moved)]
}

fn lasso(at: Point, moved: Point, to: Point) -> Vec<Heard> {
    let mut all = pressed(at, moved);
    all.extend([Taken(true, true, moved), Tick(true), Freed(true, false, to), Tick(false)]);
    all
}

#[test]
fn a_lasso_is_known_by_what_windows_says_of_the_mouse() {
    let drawn = |at, moved, to| play(lasso(at, moved, to));
    assert_eq!(drawn((600, 250), (612, 259), (900, 480)), (Lasso::default(), vec![[(600, 250), (900, 480)]]));
    assert_eq!(drawn((1000, 520), (985, 509), (700, 300)).1, [[(1000, 520), (700, 300)]], "drawn upwards");
    assert_eq!(drawn((612, 259), (612, 259), (900, 480)).1, [[(612, 259), (900, 480)]], "with a finger");
    let twice = lasso((10, 10), (20, 20), (200, 200)).into_iter().chain(lasso((300, 300), (310, 310), (500, 500)));
    assert_eq!(play(twice).1, [[(10, 10), (200, 200)], [(300, 300), (500, 500)]]);
}

#[test]
fn an_icon_that_is_dragged_is_not_a_lasso() {
    let mut drag = pressed((47, 346), (73, 348));
    drag.extend([Taken(false, true, (73, 348)), Tick(true), Freed(false, false, (700, 400)), Tick(false)]);
    assert_eq!(play(drag), (Lasso::default(), vec![]));
    let mut thrown = pressed((47, 346), (73, 348));
    thrown.extend([Freed(true, false, (700, 400)), Taken(false, false, (700, 400)), Tick(false)]);
    assert!(play(thrown).1.is_empty(), "let go before Windows began to carry it");
    let mut stopped = pressed((332, 558), (354, 556));
    stopped.extend([Taken(false, true, (354, 556)), Freed(false, true, (900, 500)), Tick(false), Tick(false)]);
    assert_eq!(play(stopped), (Lasso::default(), vec![]), "left with Escape");
}

#[test]
fn another_button_or_a_hidden_list_draws_nothing() {
    let right = [Taken(true, false, (600, 250)), Freed(true, false, (600, 250)), Taken(true, false, (615, 261)), Tick(false)];
    let (end, drawn) = play(right.into_iter().chain([Freed(true, false, (900, 480)), Tick(false)]));
    assert_eq!((end, drawn), (Lasso::default(), vec![]));
    let hidden =
        [Taken(false, true, (600, 250)), Freed(false, true, (600, 250)), Taken(false, true, (615, 261)), Freed(false, false, (9, 9))];
    assert_eq!(play(hidden), (Lasso::default(), vec![]));
}

#[test]
fn a_lasso_left_with_escape_is_forgotten_before_the_next_press() {
    let mut left = pressed((600, 550), (615, 557));
    left.extend([Taken(true, true, (615, 557)), Tick(true), Tick(false)]);
    let (once, _) = play(left);
    assert!(!once.idle(), "the end of a lasso may still be on its way");
    let (gone, drawn) = once.tick(false);
    assert!(gone.idle() && drawn.is_none());
    let next = gone.freed(true, true, (100, 100)).taken(true, true, (100, 100)).freed(true, false, (300, 300));
    assert_eq!(next.tick(false).1, Some([(100, 100), (300, 300)]));
    assert_eq!(once.tick(true).0.tick(false).0.tick(false).0, Lasso::default(), "a button seen up once is looked at again");
}

#[test]
fn the_zone_is_the_box_that_was_drawn() {
    let zone = |a, b| zone([a, b], AREA, 60, (120, 80));
    assert_eq!(zone((600, 250), (900, 480)), Some([600, 250, 300, 230]));
    assert_eq!(zone((900, 480), (600, 250)), Some([600, 250, 300, 230]));
    assert_eq!(zone((600, 250), (900, 815)), Some([600, 250, 300, 525]), "it stops where the taskbar begins");
    assert_eq!((zone((600, 250), (659, 480)), zone((600, 250), (900, 309)), zone((5, 5), (5, 5))), (None, None, None));
    assert_eq!(zone((600, 250), (670, 310)), Some([600, 250, 120, 80]), "never smaller than a zone can be");
    assert_eq!(zone((1455, 700), (1520, 775)), Some([1400, 695, 120, 80]), "nor past the edge of the screen");
    assert_eq!(super::zone([(-300, 40), (200, 400)], [-1920, 0, 1920, 1040], 60, (120, 80)), Some([-300, 40, 300, 360]));
    assert_eq!(kept([10, 10, 9000, 9000], AREA), AREA);
}

#[test]
fn a_zone_drawn_around_icons_shows_them_all_and_stays_close_to_the_box() {
    let zone = |n, size: (i32, i32)| {
        let [x, y, w, h] = holding(n, [100, 50, size.0, size.1], (104, 46), (120, 80), [0, 0, 1920, 1040]);
        assert_eq!((x, y), (100, 50));
        (w, h)
    };
    assert_eq!(zone(6, (250, 180)), (312, 254), "three columns of two, not two of three");
    assert_eq!(zone(6, (320, 180)), (312, 254));
    assert_eq!(zone(5, (90, 520)), (120, 566), "a column stays a column");
    assert_eq!(zone(3, (280, 90)), (312, 150), "and a row a row");
    assert_eq!(zone(1, (90, 90)), (120, 150));
    assert_eq!(zone(3, (600, 400)), (624, 358), "room left for more is kept");
    for n in 1..60 {
        for size in [(60, 60), (200, 700), (700, 200), (900, 900)] {
            let (w, h) = zone(n, size);
            let (cols, rows) = ((w / 104).max(1), (h - 46) / 104);
            assert!(cols * rows >= n as i32, "{n} icons in {size:?}: {w} x {h}");
        }
    }
}

#[test]
fn too_many_icons_for_the_screen_fill_it_and_scroll() {
    let [x, y, w, h] = holding(500, [1400, 700, 200, 200], (104, 46), (120, 80), AREA);
    assert_eq!([x, y, w, h], [64, 1, 1456, 774]);
    assert_eq!(holding(3, [0, 0, 100, 100], (104, 46), (120, 80), [0, 0, 90, 60]), [0, 0, 90, 60], "a screen smaller than an icon");
    let [.., w, h] = holding(1, [0, 0, 60, 60], (36, 12), (120, 80), AREA);
    assert_eq!((w, h), (120, 80), "never smaller than a zone can be");
}

#[test]
fn the_button_comes_beside_the_mouse_and_never_under_it() {
    let place = |from, to| button([from, to], (180, 36), AREA, (16, 10));
    assert_eq!(place((600, 250), (900, 480)), (810, 496), "under a box drawn downwards");
    assert_eq!(place((900, 480), (600, 250)), (510, 204), "over a box drawn upwards");
    assert_eq!(place((600, 250), (1500, 480)), (1340, 496));
    assert_eq!(place((600, 250), (3, 480)), (0, 496));
    assert_eq!(place((600, 250), (900, 760)), (810, 714), "no room left below");
    assert_eq!(place((900, 480), (600, 20)), (510, 36), "nor above");
    assert_eq!(place((600, 250), (900, 815)), (810, 739), "let go on the taskbar");
    for to in [(900, 480), (3, 3), (1519, 774), (1519, 3), (3, 774)] {
        for from in [(700, 300), (0, 0), (1519, 774)] {
            let (x, y) = place(from, to);
            assert!(x >= 0 && x + 180 <= 1520 && y >= 0 && y + 36 <= 775);
            assert!(!(y..y + 36).contains(&to.1), "{from:?} {to:?} {y}");
        }
    }
}

#[test]
fn the_arrow_of_the_button_is_at_its_end_in_every_language() {
    let p = Pill { w: 180, h: 36, arrow: 34, rtl: false };
    assert_eq!((p.hit((3, 3)), p.hit((145, 35)), p.hit((146, 0)), p.hit((179, 20))), {
        let (main, others) = (Some(Part::Main), Some(Part::Others));
        (main, main, others, others)
    });
    assert_eq!((p.hit((-1, 3)), p.hit((180, 3)), p.hit((20, 36)), p.hit((20, -1))), (None, None, None, None));
    let p = Pill { rtl: true, ..p };
    assert_eq!((p.hit((3, 3)), p.hit((33, 3)), p.hit((34, 3))), (Some(Part::Others), Some(Part::Others), Some(Part::Main)));
    assert_eq!((p.span(Part::Main), p.side((14, 30))), ((34, 180), (150, 166)));
}
