//! Upstream: symfony/tui Tests/Widget/Util/LineTest.php

use php2rs_rustfony_tui::widget::util::Line;
use rstest::rstest;

// --- bounds clamping ---

#[test]
fn testConstructorClampsNegativeCursor() {
    let line = Line::new("hello", -5);
    assert_eq!(line.get_cursor(), 0);
}

#[test]
fn testConstructorClampsCursorBeyondEnd() {
    let line = Line::new("hello", 100);
    assert_eq!(line.get_cursor(), 5);
}

#[test]
fn testSetCursorClampsNegativeValue() {
    let mut line = Line::new("hello", 3);
    line.set_cursor(-1);
    assert_eq!(line.get_cursor(), 0);
}

#[test]
fn testSetCursorClampsBeyondEnd() {
    let mut line = Line::new("hello", 0);
    line.set_cursor(100);
    assert_eq!(line.get_cursor(), 5);
}

#[test]
fn testSetTextAdjustsCursorWhenBeyondNewLength() {
    let mut line = Line::new("hello world", 10);
    line.set_text("hi");
    assert_eq!(line.get_text(), b"hi");
    assert_eq!(line.get_cursor(), 2);
}

#[test]
fn testSetTextKeepsCursorWhenWithinNewLength() {
    let mut line = Line::new("hello", 3);
    line.set_text("world!");
    assert_eq!(line.get_text(), b"world!");
    assert_eq!(line.get_cursor(), 3);
}

// --- insert ---

#[rstest]
#[case::at_start("world", 0, "hello ", "hello world", 6)]
#[case::at_end("hello", 5, " world", "hello world", 11)]
#[case::in_middle("helo", 2, "l", "hello", 3)]
#[case::multibyte_e_acute("caf", 3, "é", "café", 5)]
#[case::emoji_waving_hand("hello", 5, "👋", "hello👋", 9)]
fn testInsert(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] insert: &str,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    line.insert(insert.as_bytes());
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- deleteCharBackward ---

#[rstest]
#[case::ascii_at_end("Hello", 5, true, "Hell", 4)]
#[case::at_start_noop("Hello", 0, false, "Hello", 0)]
#[case::multibyte_e_acute("café", 5, true, "caf", 3)]
#[case::emoji("hello👋", 9, true, "hello", 5)]
#[case::cjk("日本語", 9, true, "日本", 6)]
#[case::in_middle("Hello", 3, true, "Helo", 2)]
fn testDeleteCharBackward(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_return: bool,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.delete_char_backward(), expected_return);
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- deleteCharForward ---

#[rstest]
#[case::ascii_at_start("Hello", 0, true, "ello", 0)]
#[case::at_end_noop("Hello", 5, false, "Hello", 5)]
#[case::multibyte_e_acute("café", 3, true, "caf", 3)]
#[case::emoji("👋hello", 0, true, "hello", 0)]
#[case::cjk("日本語", 0, true, "本語", 0)]
fn testDeleteCharForward(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_return: bool,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.delete_char_forward(), expected_return);
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- moveCursorLeft ---

#[rstest]
#[case::ascii("Hello", 5, true, 4)]
#[case::at_start_noop("Hello", 0, false, 0)]
#[case::multibyte_e_acute("café", 5, true, 3)]
#[case::emoji("a👋", 5, true, 1)]
fn testMoveCursorLeft(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_return: bool,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.move_cursor_left(), expected_return);
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- moveCursorRight ---

#[rstest]
#[case::ascii("Hello", 0, true, 1)]
#[case::at_end_noop("Hello", 5, false, 5)]
#[case::multibyte_e_acute("café", 3, true, 5)]
#[case::emoji("👋a", 0, true, 4)]
fn testMoveCursorRight(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_return: bool,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.move_cursor_right(), expected_return);
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- moveCursorToStart / moveCursorToEnd ---

#[test]
fn testMoveCursorToStart() {
    let mut line = Line::new("Hello", 3);
    assert!(line.move_cursor_to_start());
    assert_eq!(line.get_cursor(), 0);
}

#[test]
fn testMoveCursorToStartAlreadyAtStart() {
    let mut line = Line::new("Hello", 0);
    assert!(!line.move_cursor_to_start());
}

#[test]
fn testMoveCursorToEnd() {
    let mut line = Line::new("Hello", 0);
    assert!(line.move_cursor_to_end());
    assert_eq!(line.get_cursor(), 5);
}

#[test]
fn testMoveCursorToEndAlreadyAtEnd() {
    let mut line = Line::new("Hello", 5);
    assert!(!line.move_cursor_to_end());
}

// --- moveWordBackward / moveWordForward ---

#[rstest]
#[case::moves_to_word_start("hello world", 11, true, 6)]
#[case::at_start_noop("hello", 0, false, 0)]
fn testMoveWordBackward(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_return: bool,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.move_word_backward(), expected_return);
    assert_eq!(line.get_cursor(), expected_cursor);
}

#[rstest]
#[case::moves_to_word_end("hello world", 0, true, 5)]
#[case::at_end_noop("hello", 5, false, 5)]
fn testMoveWordForward(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_return: bool,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.move_word_forward(), expected_return);
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- deleteWordBackward ---

#[rstest]
#[case::simple("hello world", 11, "world", "hello ", 6)]
#[case::at_start_noop("hello", 0, "", "hello", 0)]
#[case::multibyte("hello café", 11, "café", "hello ", 6)]
fn testDeleteWordBackward(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_deleted: &str,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.delete_word_backward(), expected_deleted.as_bytes());
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- deleteWordForward ---

#[rstest]
#[case::simple("hello world", 0, "hello", " world", 0)]
#[case::at_end_noop("hello", 5, "", "hello", 5)]
fn testDeleteWordForward(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_deleted: &str,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.delete_word_forward(), expected_deleted.as_bytes());
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}

// --- deleteToEnd / deleteToStart ---

#[rstest]
#[case::in_middle("Hello World", 5, " World", "Hello", 5)]
#[case::at_end_noop("Hello", 5, "", "Hello", 5)]
fn testDeleteToEnd(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_deleted: &str,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.delete_to_end(), expected_deleted.as_bytes());
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}

#[rstest]
#[case::in_middle("Hello World", 5, "Hello", " World", 0)]
#[case::at_start_noop("Hello", 0, "", "Hello", 0)]
fn testDeleteToStart(
    #[case] text: &str,
    #[case] cursor: i64,
    #[case] expected_deleted: &str,
    #[case] expected_text: &str,
    #[case] expected_cursor: usize,
) {
    let mut line = Line::new(text, cursor);
    assert_eq!(line.delete_to_start(), expected_deleted.as_bytes());
    assert_eq!(line.get_text(), expected_text.as_bytes());
    assert_eq!(line.get_cursor(), expected_cursor);
}
