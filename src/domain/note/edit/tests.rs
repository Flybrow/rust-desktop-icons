use super::*;

fn ed(text: &str) -> Editor {
    Editor::new(Doc::parse(text))
}

fn at(line: usize, col: usize) -> Pos {
    Pos { line, col }
}

#[test]
fn typing_inserts_at_the_caret_and_enter_splits_lines() {
    let mut e = ed("");
    assert!(e.insert("Courses") && !e.insert("\u{7}"));
    e.enter();
    e.insert("Pain");
    assert_eq!((e.doc.text(), e.caret), ("Courses\nPain".into(), at(1, 4)));
    e.go(at(0, 3), false);
    e.insert("x\r\ny\tz");
    assert_eq!(e.doc.plain(), "Coux\ny    zrses\nPain");
    assert_eq!(e.caret, at(1, 6));
}

#[test]
fn lists_continue_on_enter_and_end_on_an_empty_item() {
    let mut e = ed("- a");
    e.enter();
    assert_eq!(e.block(), Block::Bullet);
    e.enter();
    assert_eq!((e.doc.text(), e.block()), ("- a\n".into(), Block::Text));
    let mut t = ed("[x] done");
    t.enter();
    t.insert("next");
    assert_eq!(t.doc.text(), "[x] done\n[ ] next");
    let mut h = ed("# Title");
    h.enter();
    assert_eq!(h.block(), Block::Text);
}

#[test]
fn backspace_drops_the_mark_then_joins_lines() {
    let mut e = ed("a\n- b");
    e.go(at(1, 0), false);
    e.backspace(false);
    assert_eq!(e.doc.text(), "a\nb");
    e.backspace(false);
    assert_eq!((e.doc.text(), e.caret), ("ab".into(), at(0, 1)));
    e.go(at(0, 0), false);
    e.backspace(false);
    assert_eq!(e.doc.text(), "ab");
    let mut w = ed("one two");
    w.backspace(true);
    assert_eq!(w.doc.text(), "one ");
}

#[test]
fn delete_removes_forward_and_joins_the_next_line() {
    let mut e = ed("ab\ncd");
    e.go(at(0, 1), false);
    e.delete(false);
    assert_eq!(e.doc.text(), "a\ncd");
    e.delete(false);
    assert_eq!(e.doc.text(), "acd");
    e.go(at(0, 3), false);
    e.delete(false);
    assert_eq!(e.doc.text(), "acd");
    let mut w = ed("one two");
    w.go(at(0, 0), false);
    w.delete(true);
    assert_eq!(w.doc.text(), "two");
}

#[test]
fn a_selection_is_replaced_copied_and_cut_across_lines() {
    let mut e = ed("hello\nworld");
    e.go(at(0, 3), false);
    e.go(at(1, 2), true);
    assert_eq!(e.selected(), "lo\r\nwo");
    assert!(e.cut());
    assert_eq!(e.doc.text(), "helrld");
    assert!(!e.cut());
    e.select_all();
    e.insert("new");
    assert_eq!(e.doc.text(), "new");
}

#[test]
fn styles_apply_to_the_selection_or_to_what_is_typed_next() {
    let mut e = ed("plain");
    e.toggle(Flag::Bold);
    e.insert("B");
    assert_eq!(e.doc.text(), "plain**B**");
    e.insert("b");
    assert_eq!(e.doc.text(), "plain**Bb**");
    e.go(at(0, 0), false);
    e.go(at(0, 2), true);
    e.toggle(Flag::Italic);
    e.color(Some(0x00_00FF));
    assert_eq!(e.doc.text(), "*{#0000ff}pl*{/}ain**Bb**");
    e.go(at(0, 5), false);
    e.go(at(0, 7), true);
    assert!(e.style().bold);
    e.toggle(Flag::Bold);
    assert_eq!(e.doc.text(), "*{#0000ff}pl*{/}ainBb");
    e.go(at(0, 0), false);
    e.go(at(0, 7), true);
    e.toggle(Flag::Underline);
    assert!(Flag::Underline.get(&e.doc.lines[0].styles[6]));
}

#[test]
fn blocks_toggle_on_every_selected_line() {
    let mut e = ed("a\nb\nc");
    e.go(at(0, 0), false);
    e.go(at(1, 1), true);
    e.set_block(Block::Task(false));
    assert_eq!(e.doc.text(), "[ ] a\n[ ] b\nc");
    assert!(e.check(1) && !e.check(2) && !e.check(9));
    e.set_block(Block::Task(false));
    assert_eq!(e.doc.text(), "a\nb\nc");
    e.set_block(Block::Number);
    assert_eq!(e.doc.text(), "1. a\n2. b\nc");
}

#[test]
fn undo_groups_typing_and_redo_comes_back() {
    let mut e = ed("");
    e.insert("a");
    e.insert("b");
    e.insert(" ");
    e.insert("c");
    assert!(e.undo());
    assert_eq!(e.doc.text(), "ab ");
    assert!(e.undo() && e.undo());
    assert_eq!(e.doc.text(), "");
    assert!(!e.undo() && e.redo());
    assert_eq!(e.doc.text(), "ab");
    e.insert("z");
    assert!(!e.redo());
}

#[test]
fn the_caret_moves_by_character_word_and_line() {
    let mut e = ed("one, two\nx");
    e.go(at(0, 0), false);
    e.step(true, true, false);
    assert_eq!(e.caret, at(0, 3));
    e.step(true, true, false);
    assert_eq!(e.caret, at(0, 5));
    e.step(true, true, false);
    e.step(true, false, false);
    assert_eq!(e.caret, at(1, 0));
    e.step(false, false, true);
    assert_eq!((e.caret, e.anchor), (at(0, 8), at(1, 0)));
    e.step(false, false, false);
    assert_eq!(e.caret, at(0, 8));
    e.step(false, true, false);
    assert_eq!(e.caret, at(0, 5));
    e.go(at(9, 9), false);
    assert_eq!(e.caret, at(1, 1));
    e.word(at(0, 1));
    assert_eq!(e.range(), (at(0, 0), at(0, 3)));
    e.word(at(0, 8));
    assert_eq!(e.selected(), "two");
}

#[test]
fn a_note_never_grows_past_the_limit() {
    let mut e = ed(&"x".repeat(MAX - 2));
    assert!(e.insert("ab") && !e.insert("c"));
    assert_eq!(e.doc.plain().len(), MAX);
    assert!(e.undo());
    assert_eq!(e.doc.plain().len(), MAX - 2);
    let mut t = ed(&"x".repeat(MAX - 3));
    assert!(t.insert("a") && t.insert("b") && t.insert("c") && !t.insert("d") && !t.enter());
    assert_eq!(t.doc.plain().len(), MAX, "a refused key keeps what was typed before it");
    t.select_all();
    assert!(!t.toggle(Flag::Bold) && !t.set_block(Block::Bullet) && t.doc.text().len() == MAX);
    assert!(t.backspace(false) && t.undo() && t.undo());
    assert_eq!(t.doc.plain().len(), MAX - 3);
}

#[test]
fn edits_that_change_nothing_leave_no_undo_step() {
    let mut e = ed("ab");
    e.go(at(0, 0), false);
    assert!(!e.backspace(false) && !e.cut() && !e.toggle(Flag::Bold));
    e.go(at(0, 2), false);
    assert!(!e.delete(false) && !e.undo());
}

#[test]
fn a_font_or_size_goes_to_the_selection_or_to_the_whole_note() {
    let (georgia, ink) = (crate::domain::note::fonts::id("Georgia"), crate::domain::note::fonts::id("Ink Free"));
    let mut e = ed("abc
de");
    e.go(at(0, 1), false);
    e.go(at(0, 2), true);
    assert!(e.set_font(ink) && e.set_size(20));
    assert_eq!(
        e.doc.text(),
        "a{f|Ink Free}{s|20}b{/f}{/s}c
de"
    );
    assert_eq!((e.font(), e.size()), (Some(Some(ink)), Some(Some(20))));
    e.go(at(0, 0), false);
    e.go(at(0, 3), true);
    assert_eq!((e.font(), e.size()), (None, None), "a mixed selection shows no font");
    e.go(at(1, 1), false);
    assert!(e.set_font(georgia) && e.set_size(12));
    assert_eq!(
        e.doc.text(),
        "{note|Georgia|12}
abc
de",
        "without a selection the whole note changes"
    );
    assert_eq!((e.font(), e.size()), (Some(None), Some(None)));
    assert!(!e.set_font(georgia) && e.undo() && e.undo());
    assert_eq!(
        e.doc.text(),
        "a{f|Ink Free}{s|20}b{/f}{/s}c
de"
    );
}

#[test]
fn undo_keeps_the_last_two_hundred_steps() {
    let mut e = ed("");
    (0..205).for_each(|_| assert!(e.enter()));
    assert_eq!((0..201).filter(|_| e.undo()).count(), 200);
}

#[test]
fn word_moves_cross_line_ends_and_stop_at_the_note_edges() {
    let mut e = ed("ab\ncd");
    e.go(at(0, 2), false);
    e.step(true, true, false);
    assert_eq!(e.caret, at(1, 0));
    e.step(false, true, false);
    assert_eq!(e.caret, at(0, 2));
    e.go(at(1, 2), false);
    e.step(true, true, false);
    e.step(true, false, false);
    assert_eq!(e.caret, at(1, 2));
    e.go(at(0, 0), false);
    e.step(false, true, false);
    e.step(false, false, false);
    assert_eq!(e.caret, at(0, 0));
}

#[test]
fn enter_at_the_start_of_a_line_pushes_it_down_as_it_is() {
    for (text, want) in [("# Title", "\n# Title"), ("[x] done", "[ ] \n[x] done"), ("- a", "- \n- a"), ("plain", "\nplain")] {
        let mut e = ed(text);
        e.go(at(0, 0), false);
        assert!(e.enter());
        assert_eq!((e.doc.text().as_str(), e.caret), (want, at(1, 0)));
    }
}

#[test]
fn turning_lines_into_tasks_keeps_the_done_ones() {
    let mut e = ed("[x] a\nb");
    e.go(at(0, 0), false);
    e.go(at(1, 1), true);
    assert!(e.set_block(Block::Task(false)));
    assert_eq!(e.doc.text(), "[x] a\n[ ] b");
}

#[test]
fn typing_over_the_same_text_is_not_a_refusal() {
    let mut e = ed("ab");
    e.go(at(0, 0), false);
    e.go(at(0, 2), true);
    assert!(e.insert("ab") && !e.selecting() && !e.undo(), "nothing changed, and nothing to undo");
    assert!(!ed("").insert(&"x".repeat(MAX + 1)), "too long is one");
}

#[test]
fn letters_deleted_one_by_one_come_back_together() {
    let mut e = ed("hello world");
    (0..5).for_each(|_| assert!(e.backspace(false)));
    assert!(e.insert("x") && e.backspace(false));
    assert_eq!(e.doc.text(), "hello ");
    assert!(e.undo() && e.undo());
    assert_eq!(e.doc.text(), "hello ", "what was typed after is its own step");
    assert!(e.undo());
    assert_eq!((e.doc.text(), e.caret), ("hello world".into(), at(0, 11)));
    e.go(at(0, 0), false);
    (0..3).for_each(|_| assert!(e.delete(false)));
    assert!(e.undo());
    assert_eq!(e.doc.text(), "hello world");
    assert!(!e.backspace(true) && !e.undo());
}

#[test]
fn the_caret_never_stops_inside_an_emoji() {
    let mut e = ed("a\u{1F468}\u{200D}\u{1F469}b");
    e.go(at(0, 0), false);
    let stops: Vec<usize> = (0..3).map(|_| (e.step(true, false, false), e.caret.col).1).collect();
    assert_eq!(stops, [1, 4, 5]);
    e.go(at(0, 3), false);
    assert_eq!(e.caret, at(0, 1), "a click in its middle");
    assert!(e.delete(false));
    assert_eq!(e.doc.text(), "ab");
    let mut e = ed("a\u{1F468}\u{200D}\u{1F469}");
    assert!(e.backspace(false));
    assert_eq!(e.doc.text(), "a");
    let mut w = ed("cafe\u{301} noir");
    w.word(at(0, 1));
    assert_eq!(w.selected(), "cafe\u{301}");
}

#[test]
fn arrows_follow_the_eye_in_a_line_written_from_the_right() {
    let mut e = ed("\u{633}\u{644}\u{627}\u{645}\nab");
    e.go(at(0, 1), false);
    e.arrow(false, false, false);
    assert_eq!(e.caret, at(0, 2), "left goes on in Arabic");
    e.arrow(true, false, false);
    assert_eq!(e.caret, at(0, 1));
    e.go(at(1, 0), false);
    e.arrow(true, false, false);
    assert_eq!(e.caret, at(1, 1));
}

#[test]
fn text_pasted_from_word_keeps_its_line_breaks() {
    let mut e = ed("");
    assert!(e.insert("one\u{b}two\u{2028}three"));
    assert_eq!(e.doc.text(), "one\ntwo\nthree");
}
