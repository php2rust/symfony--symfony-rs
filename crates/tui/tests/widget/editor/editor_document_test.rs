//! Upstream: symfony/tui Tests/Widget/Editor/EditorDocumentTest.php

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::widget::editor::editor_document::{EditorDocument, PasteMarker};
use php2rs_rustfony_tui::widget::util::KillRing;
use rstest::rstest;

/// `moveCursorUp()`/`moveCursorDown()` without the `$columns` argument.
const PHP_INT_MAX: i64 = i64::MAX;

/// `implode("\n", array_map(static fn ($i) => "line $i", range(1, $n)))`.
fn numbered_lines(n: i64) -> Vec<u8> {
    (1..=n)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

/// `$doc->getKillRing()->peek()`.
fn peek(doc: &EditorDocument) -> Option<Vec<u8>> {
    doc.get_kill_ring().borrow().peek().map(<[u8]>::to_vec)
}

// --- Text Operations ---

#[test]
fn testSetTextReturnsWhetherStateChanged() {
    let mut doc = EditorDocument::default();

    assert!(
        doc.set_text(b"hello"),
        "setText should return true when text changes"
    );
    assert!(
        !doc.set_text(b"hello"),
        "setText on identical text+cursor should return false"
    );
}

#[test]
fn testSetTextNormalizesLineEndings() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"a\r\nb\rc");

    assert_eq!(b"a\nb\nc".to_vec(), doc.get_text());
}

#[test]
fn testSetTextResetsCursorPosition() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"line 1\nline 2\nline 3");
    doc.move_cursor_down(PHP_INT_MAX);
    doc.move_cursor_down(PHP_INT_MAX);

    doc.set_text(b"new");

    assert_eq!(0, doc.get_cursor_line());
    assert_eq!(0, doc.get_cursor_col());
}

#[test]
fn testSetTextClearsUndoRedoStacks() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"A");
    doc.insert_text(b"B");
    doc.undo();

    doc.set_text(b"new");

    assert!(!doc.undo(), "undo stack should be cleared after setText");
    assert!(!doc.redo(), "redo stack should be cleared after setText");
}

#[test]
fn testInsertText() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"Hello");

    assert_eq!(b"Hello".to_vec(), doc.get_text());
    assert_eq!(5, doc.get_cursor_col());
}

#[test]
fn testInsertTextMultiline() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"Hello\nWorld");

    assert_eq!(b"Hello\nWorld".to_vec(), doc.get_text());
    assert_eq!(1, doc.get_cursor_line());
    assert_eq!(5, doc.get_cursor_col());
}

#[test]
fn testInsertNewLine() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"Hello");
    doc.insert_new_line();
    doc.insert_text(b"World");

    assert_eq!(b"Hello\nWorld".to_vec(), doc.get_text());
    assert_eq!(1, doc.get_cursor_line());
}

#[test]
fn testInsertNewLineSplitsAtCursor() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"HelloWorld");
    // Move cursor to position 5 (after "Hello")
    doc.move_to_line_start();
    for _ in 0..5 {
        doc.move_cursor_right();
    }
    doc.insert_new_line();

    assert_eq!(b"Hello\nWorld".to_vec(), doc.get_text());
}

// --- Deletion ---

#[test]
fn testDeleteCharBackward() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"Hello");

    assert!(doc.delete_char_backward());
    assert_eq!(b"Hell".to_vec(), doc.get_text());
}

#[test]
fn testDeleteCharBackwardAtStartOfLine() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello\nWorld");
    doc.move_cursor_down(PHP_INT_MAX);
    doc.move_to_line_start();

    assert!(doc.delete_char_backward());
    assert_eq!(b"HelloWorld".to_vec(), doc.get_text());
}

#[test]
fn testDeleteCharBackwardAtStartOfDocument() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello");
    doc.move_to_line_start();

    assert!(!doc.delete_char_backward());
    assert_eq!(b"Hello".to_vec(), doc.get_text());
}

#[test]
fn testDeleteCharForward() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello");
    doc.move_to_line_start();

    assert!(doc.delete_char_forward());
    assert_eq!(b"ello".to_vec(), doc.get_text());
}

#[test]
fn testDeleteCharForwardMergesLines() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello\nWorld");
    doc.move_to_line_end();

    assert!(doc.delete_char_forward());
    assert_eq!(b"HelloWorld".to_vec(), doc.get_text());
}

#[test]
fn testDeleteCharForwardAtEndOfDocument() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello");
    doc.move_to_line_end();

    assert!(!doc.delete_char_forward());
}

#[test]
fn testDeleteLine() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Line 1\nLine 2\nLine 3");
    doc.move_cursor_down(PHP_INT_MAX);

    assert!(doc.delete_line());
    assert_eq!(b"Line 1\nLine 3".to_vec(), doc.get_text());
}

#[test]
fn testDeleteLineSingleEmptyLine() {
    let mut doc = EditorDocument::default();

    assert!(!doc.delete_line());
    assert_eq!(b"".to_vec(), doc.get_text());
}

#[test]
fn testDeleteToLineEnd() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello World");
    doc.move_to_line_start();
    for _ in 0..5 {
        doc.move_cursor_right();
    }

    assert!(doc.delete_to_line_end());
    assert_eq!(b"Hello".to_vec(), doc.get_text());
}

#[test]
fn testDeleteToLineEndAtEnd() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello");
    doc.move_to_line_end();

    assert!(!doc.delete_to_line_end());
}

#[test]
fn testDeleteToLineStart() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello World");
    doc.move_to_line_end();

    assert!(doc.delete_to_line_start());
    assert_eq!(b"".to_vec(), doc.get_text());
}

#[test]
fn testDeleteToLineStartAtStart() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello");
    doc.move_to_line_start();

    assert!(!doc.delete_to_line_start());
}

#[test]
fn testDeleteWordBackward() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"hello world");
    doc.move_to_line_end();

    assert!(doc.delete_word_backward());
    assert_eq!(b"hello ".to_vec(), doc.get_text());
}

#[test]
fn testDeleteWordForward() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"hello world");
    doc.move_to_line_start();

    assert!(doc.delete_word_forward());
    assert_eq!(b" world".to_vec(), doc.get_text());
}

// --- Cursor Navigation ---

#[test]
fn testMoveCursorUpDown() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Line 1\nLine 2\nLine 3");

    assert!(doc.move_cursor_down(PHP_INT_MAX));
    assert_eq!(1, doc.get_cursor_line());

    assert!(doc.move_cursor_down(PHP_INT_MAX));
    assert_eq!(2, doc.get_cursor_line());

    assert!(!doc.move_cursor_down(PHP_INT_MAX));

    assert!(doc.move_cursor_up(PHP_INT_MAX));
    assert_eq!(1, doc.get_cursor_line());

    assert!(doc.move_cursor_up(PHP_INT_MAX));
    assert_eq!(0, doc.get_cursor_line());

    assert!(!doc.move_cursor_up(PHP_INT_MAX));
}

#[test]
fn testMoveCursorLeftRight() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hi");
    doc.move_to_line_start();

    assert!(doc.move_cursor_right());
    assert_eq!(1, doc.get_cursor_col());

    assert!(doc.move_cursor_right());
    assert_eq!(2, doc.get_cursor_col());

    // At end of line but not last line; would cross if there were another line
    assert!(!doc.move_cursor_right());

    assert!(doc.move_cursor_left());
    assert_eq!(1, doc.get_cursor_col());
}

#[test]
fn testMoveCursorLeftCrossesLineBoundary() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"AB\nCD");
    doc.move_cursor_down(PHP_INT_MAX);
    doc.move_to_line_start();

    assert!(doc.move_cursor_left());
    assert_eq!(0, doc.get_cursor_line());
    assert_eq!(2, doc.get_cursor_col());
}

#[test]
fn testMoveCursorRightCrossesLineBoundary() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"AB\nCD");
    doc.move_to_line_end();

    assert!(doc.move_cursor_right());
    assert_eq!(1, doc.get_cursor_line());
    assert_eq!(0, doc.get_cursor_col());
}

#[test]
fn testMoveToLineStartEnd() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"Hello");
    doc.move_to_line_end();
    assert_eq!(5, doc.get_cursor_col());

    assert!(doc.move_to_line_start());
    assert_eq!(0, doc.get_cursor_col());

    assert!(!doc.move_to_line_start());

    assert!(doc.move_to_line_end());
    assert!(!doc.move_to_line_end());
}

#[test]
fn testMoveWordBackwards() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"hello world");
    doc.move_to_line_end();

    assert!(doc.move_word_backwards());
    assert_eq!(6, doc.get_cursor_col());
}

#[test]
fn testMoveWordForwards() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"hello world");
    doc.move_to_line_start();

    assert!(doc.move_word_forwards());
    assert_eq!(5, doc.get_cursor_col());
}

/// `$moves`: rows to move by, and the line and column the cursor ends at.
#[rstest]
// "aaa bbb ccc" wraps into "aaa ", "bbb " and "ccc" on 5 columns
#[case::up_from_the_end_of_a_wrapped_line("x\naaa bbb ccc", 1, 11, 5, &[(-1, 1, 7), (-1, 1, 3), (-1, 0, 1), (-1, 0, 1)])]
#[case::down_through_a_wrapped_line("xy\naaa bbb ccc\nz", 0, 1, 5, &[(1, 1, 1), (1, 1, 5), (1, 1, 9), (1, 2, 1), (1, 2, 1)])]
#[case::the_end_of_a_row_belongs_to_the_next_one("aaaaa\nbbbbbccc", 0, 5, 5, &[(1, 1, 4), (1, 1, 8)])]
#[case::several_rows("aaa bbb ccc\naaa bbb ccc", 0, 0, 5, &[(4, 1, 4), (-3, 0, 4), (9, 1, 8), (-9, 0, 0)])]
#[case::wide_characters_are_two_columns_wide("中文字\n0123456789", 0, 9, 20, &[(1, 1, 6), (-1, 0, 9)])]
#[case::accented_letters_are_one_column_wide("éééé\n0123456789", 0, 8, 20, &[(1, 1, 4), (-1, 0, 8)])]
#[case::wrapped_wide_characters("中文字中文字", 0, 3, 6, &[(1, 0, 12), (-1, 0, 3)])]
#[case::empty_line("ab\n\nab", 0, 2, 20, &[(1, 1, 0), (1, 2, 0)])]
fn testMoveCursorByRows(
    #[case] text: &str,
    #[case] line: usize,
    #[case] col: i64,
    #[case] columns: i64,
    #[case] moves: &[(i64, usize, usize)],
) {
    let mut doc = EditorDocument::default();
    doc.set_text(text.as_bytes());
    doc.set_cursor_line(line);
    doc.set_cursor_col(col);

    for &(rows, expected_line, expected_col) in moves {
        let moved = (expected_line, expected_col) != (doc.get_cursor_line(), doc.get_cursor_col());
        assert_eq!(moved, doc.move_cursor_by_rows(rows, columns));
        assert_eq!(
            (expected_line, expected_col),
            (doc.get_cursor_line(), doc.get_cursor_col())
        );
    }
}

/// The expected columns are an offset, and whether it counts from the end of
/// the marker.
#[rstest]
#[case::down_from_its_start("", "", false, 1, &[(0, 1)])]
#[case::up_from_its_end("", "", true, -1, &[(0, 0)])]
#[case::down_from_the_text_before_it("ab ", "", false, 1, &[(3, 1)])]
fn testMoveCursorByRowsGoesOverAWrappedPasteMarker(
    #[case] before: &str,
    #[case] after: &str,
    #[case] from_end: bool,
    #[case] rows: i64,
    #[case] expected: &[(usize, usize)],
) {
    let mut doc = EditorDocument::default();
    doc.insert_text(before.as_bytes());
    doc.handle_paste(
        (1..=12)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join("\n")
            .as_bytes(),
    );
    let marker = doc.get_paste_markers()[0].marker.len();
    doc.insert_text(after.as_bytes());
    if !from_end {
        doc.move_to_line_start();
    }

    let mut positions = Vec::new();
    while doc.move_cursor_by_rows(rows, 10) {
        positions.push(doc.get_cursor_col());
    }

    assert_eq!(
        expected
            .iter()
            .map(|&(offset, from_marker_end)| offset + from_marker_end * marker)
            .collect::<Vec<_>>(),
        positions
    );
}

// --- Jump To Character ---

#[rstest]
#[case::forward_to_char("Hello World", "W", "forward", 0, 6, true)]
#[case::forward_skips_current_position("aabaa", "a", "forward", 0, 1, true)]
#[case::forward_across_lines("Hello\nWorld", "W", "forward", 1, 0, true)]
#[case::no_match("Hello", "Z", "forward", 0, 0, false)]
fn testJumpToChar(
    #[case] text: &str,
    #[case] char: &str,
    #[case] direction: &str,
    #[case] expected_line: usize,
    #[case] expected_col: usize,
    #[case] expected_result: bool,
) {
    let mut doc = EditorDocument::default();
    doc.set_text(text.as_bytes());
    doc.move_to_line_start();

    let result = doc.jump_to_char(char.as_bytes(), direction);

    assert_eq!(expected_result, result);
    if expected_result {
        assert_eq!(expected_line, doc.get_cursor_line());
        assert_eq!(expected_col, doc.get_cursor_col());
    }
}

// --- Undo/Redo ---

#[test]
fn testUndoRedo() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"A");
    doc.insert_text(b"B");
    doc.insert_text(b"C");

    assert_eq!(b"ABC".to_vec(), doc.get_text());

    assert!(doc.undo());
    assert_eq!(b"AB".to_vec(), doc.get_text());

    assert!(doc.undo());
    assert_eq!(b"A".to_vec(), doc.get_text());

    assert!(doc.redo());
    assert_eq!(b"AB".to_vec(), doc.get_text());

    assert!(doc.redo());
    assert_eq!(b"ABC".to_vec(), doc.get_text());

    assert!(!doc.redo());
}

#[test]
fn testUndoOnEmptyStack() {
    let mut doc = EditorDocument::default();

    assert!(!doc.undo());
}

#[test]
fn testNewEditClearsRedoStack() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"A");
    doc.insert_text(b"B");
    doc.undo();
    doc.insert_text(b"C");

    assert_eq!(b"AC".to_vec(), doc.get_text());
    assert!(!doc.redo());
}

#[test]
fn testUndoStackIsBoundedByMemoryBudget() {
    let mut doc = EditorDocument::default();
    doc.set_text(&vec![b'x'; 5 * 1024 * 1024]);

    for _ in 0..20 {
        doc.insert_text(b"y");
    }

    let entries = doc.get_undo_stack_count();
    assert!(
        entries < 10,
        "Undo stack should evict snapshots when memory budget is exceeded"
    );
    assert!(entries > 0, "At least one undo snapshot should remain");

    assert!(doc.undo());
}

// --- Kill Ring ---

#[test]
fn testYankAndYankPop() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"Hello World");

    // Delete to line end (from start)
    doc.move_to_line_start();
    doc.delete_to_line_end();
    assert_eq!(b"".to_vec(), doc.get_text());

    // Yank it back
    assert!(doc.yank());
    assert_eq!(b"Hello World".to_vec(), doc.get_text());
}

#[test]
fn testYankWithEmptyKillRing() {
    let mut doc = EditorDocument::default();

    assert!(!doc.yank());
}

#[test]
fn testSetTextEndsTheCurrentKill() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"one two");
    doc.delete_word_backward();

    doc.set_text(b"first");
    doc.move_to_line_end();
    doc.delete_word_backward();
    doc.yank();

    assert_eq!(b"first".to_vec(), doc.get_text());
}

#[test]
fn testSetTextEndsTheCurrentYank() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"first line\none two");
    doc.delete_word_backward();
    doc.move_to_line_start();
    doc.delete_to_line_end();
    doc.insert_text(b"x");
    doc.delete_to_line_start();
    doc.yank();

    doc.set_text(b"abcdef");

    assert!(!doc.yank_pop());
    assert_eq!(b"abcdef".to_vec(), doc.get_text());
    assert_eq!(0, doc.get_cursor_line());

    assert!(doc.yank());
    assert_eq!(b"xabcdef".to_vec(), doc.get_text());
}

#[test]
fn testYankPopWithNoYank() {
    let mut doc = EditorDocument::default();

    assert!(!doc.yank_pop());
}

#[rstest]
#[case::left(|doc: &mut EditorDocument| {
    doc.move_cursor_left();
    doc.delete_to_line_start();
}, "ccc")]
#[case::right(|doc: &mut EditorDocument| {
    doc.move_cursor_right();
    doc.delete_to_line_end();
}, "ee")]
#[case::line_start(|doc: &mut EditorDocument| {
    doc.move_to_line_start();
    doc.delete_to_line_end();
}, "ccc eee")]
#[case::line_end(|doc: &mut EditorDocument| {
    doc.move_to_line_end();
    doc.delete_to_line_start();
}, "ccc eee")]
#[case::up(|doc: &mut EditorDocument| {
    doc.move_cursor_up(PHP_INT_MAX);
    doc.delete_to_line_end();
}, "bbb")]
#[case::down(|doc: &mut EditorDocument| {
    doc.move_cursor_down(PHP_INT_MAX);
    doc.delete_to_line_end();
}, "ggg")]
#[case::word_left(|doc: &mut EditorDocument| {
    doc.move_word_backwards();
    doc.delete_to_line_end();
}, "ccc eee")]
#[case::word_right(|doc: &mut EditorDocument| {
    doc.move_word_forwards();
    doc.delete_to_line_start();
}, "ccc eee")]
fn testCursorMoveEndsTheCurrentKill(
    #[case] move_and_kill: fn(&mut EditorDocument),
    #[case] killed: &str,
) {
    let mut doc = EditorDocument::default();
    doc.set_text(b"aaa bbb\nccc ddd eee\nfff ggg");
    doc.set_cursor_line(1);
    doc.set_cursor_col(8);
    doc.delete_word_backward();

    move_and_kill(&mut doc);

    assert_eq!(Some(killed.as_bytes().to_vec()), peek(&doc));
}

#[test]
fn testCursorMoveEndsTheCurrentYank() {
    let kill_ring = Rc::new(RefCell::new(KillRing::default()));
    kill_ring.borrow_mut().add(b"one", false);
    kill_ring.borrow_mut().reset_action();
    kill_ring.borrow_mut().add(b"two", false);

    let mut doc = EditorDocument::new(Some(kill_ring));
    doc.set_text(b"ab");
    doc.set_cursor_col(1);
    doc.yank();
    doc.move_cursor_left();

    assert!(!doc.yank_pop());
    assert_eq!(b"atwob".to_vec(), doc.get_text());
}

// --- Paste Handling ---

#[test]
fn testSmallPasteDoesNotCreateMarker() {
    let mut doc = EditorDocument::default();
    doc.handle_paste(b"line 1\nline 2\nline 3");

    assert_eq!(b"line 1\nline 2\nline 3".to_vec(), doc.get_text());
    assert_eq!(Vec::<PasteMarker>::new(), doc.get_paste_markers());
}

#[test]
fn testMultiLinePasteIsASingleUndoStep() {
    let mut doc = EditorDocument::default();
    doc.insert_text(b"start");
    doc.handle_paste(b"line 1\nline 2\nline 3");
    assert_eq!(b"startline 1\nline 2\nline 3".to_vec(), doc.get_text());

    assert!(doc.undo());
    assert_eq!(b"start".to_vec(), doc.get_text());
    assert_eq!(0, doc.get_cursor_line());
    assert_eq!(5, doc.get_cursor_col());
}

#[test]
fn testMultiLinePasteIsRedoneInOneStep() {
    let mut doc = EditorDocument::default();
    doc.handle_paste(b"line 1\nline 2\nline 3");
    doc.undo();

    assert!(doc.redo());
    assert_eq!(b"line 1\nline 2\nline 3".to_vec(), doc.get_text());
}

#[test]
fn testPasteInTheMiddleOfALine() {
    let mut doc = EditorDocument::default();
    doc.set_text(b"ab");
    doc.set_cursor_col(1);
    doc.handle_paste(b"X\nY");

    assert_eq!(b"aX\nYb".to_vec(), doc.get_text());
    assert_eq!(1, doc.get_cursor_line());
    assert_eq!(1, doc.get_cursor_col());
}

#[test]
fn testPasteStripsControlBytesToPreventTerminalInjection() {
    let mut doc = EditorDocument::default();
    // Simulated hostile clipboard content: tries to set terminal title
    // (OSC 0), inject color (CSI), and emit BEL/DEL. The introducer ESC
    // (\x1b), BEL (\x07) and DEL (\x7f) are stripped so the terminal
    // can't interpret the sequences; remaining payload bytes appear as
    // visible literal text. TAB and LF must be preserved.
    doc.handle_paste(b"hello\x1b]0;evil\x07\x1b[31mred\x1b[0m\tworld\x7f\nline2");

    assert_eq!(
        b"hello]0;evil[31mred[0m\tworld\nline2".to_vec(),
        doc.get_text()
    );
}

#[test]
fn testPasteStripsUtf8EncodedC1Controls() {
    let mut doc = EditorDocument::default();
    // U+009B (CSI in C1) encoded as UTF-8 is 0xc2 0x9b. Followed by [31m
    // it would be a CSI sequence on terminals that honour 8-bit C1.
    doc.handle_paste(b"hello\xc2\x9b[31mworld");

    assert_eq!(b"hello[31mworld".to_vec(), doc.get_text());
}

#[test]
fn testLargePasteCreatesMarker() {
    let mut doc = EditorDocument::default();
    let content = numbered_lines(15);
    doc.handle_paste(&content);

    let markers = doc.get_paste_markers();
    assert_eq!(1, markers.len());
    assert_eq!(content, markers[0].content);

    // getText() expands the marker
    assert_eq!(content, doc.get_text());
}

#[test]
fn testSetTextClearsPasteMarkers() {
    let mut doc = EditorDocument::default();
    let content = numbered_lines(15);
    doc.handle_paste(&content);
    assert_ne!(Vec::<PasteMarker>::new(), doc.get_paste_markers());

    doc.set_text(b"new");
    assert_eq!(Vec::<PasteMarker>::new(), doc.get_paste_markers());
}

#[rstest]
#[case::to_line_start(|doc: &mut EditorDocument| {
    doc.delete_to_line_start();
})]
#[case::to_line_end(|doc: &mut EditorDocument| {
    doc.move_to_line_start();
    doc.delete_to_line_end();
})]
#[case::word_backward(|doc: &mut EditorDocument| {
    doc.delete_word_backward();
})]
#[case::word_forward(|doc: &mut EditorDocument| {
    doc.move_to_line_start();
    doc.delete_word_forward();
})]
fn testKilledPasteMarkerIsYankedAsThePastedContentAfterSetText(
    #[case] kill: fn(&mut EditorDocument),
) {
    let content = numbered_lines(12);
    let mut doc = EditorDocument::default();
    doc.handle_paste(&content);

    kill(&mut doc);
    doc.set_text(b"");
    doc.yank();

    assert_eq!(content, doc.get_text());
}

#[test]
fn testKilledPasteMarkerIsYankedAsThePastedContentInADocumentThatSharesTheKillRing() {
    let content = numbered_lines(12);
    let kill_ring = Rc::new(RefCell::new(KillRing::default()));
    let mut doc = EditorDocument::new(Some(Rc::clone(&kill_ring)));
    doc.handle_paste(&content);
    doc.delete_to_line_start();

    let mut other = EditorDocument::new(Some(kill_ring));
    other.yank();

    assert_eq!(content, other.get_text());
}

#[test]
fn testKilledTextAroundAPasteMarkerIsYankedWithThePastedContent() {
    let content = numbered_lines(12);
    let mut doc = EditorDocument::default();
    doc.insert_text(b"keep a ");
    doc.handle_paste(&content);
    doc.insert_text(b" b");
    doc.set_cursor_col(5);

    doc.delete_to_line_end();
    assert_eq!(b"keep ".to_vec(), doc.get_text());

    doc.set_text(b"");
    doc.yank();

    assert_eq!([b"a ".as_slice(), &content, b" b"].concat(), doc.get_text());
}

#[test]
fn testYankPopOfAKilledPasteMarkerInsertsThePastedContent() {
    let content = numbered_lines(12);
    let mut doc = EditorDocument::default();
    doc.handle_paste(&content);
    doc.delete_to_line_start();
    doc.insert_text(b"x");
    doc.delete_to_line_start();

    doc.set_text(b"");
    doc.yank();
    assert_eq!(b"x".to_vec(), doc.get_text());

    assert!(doc.yank_pop());
    assert_eq!(content, doc.get_text());
}

#[test]
fn testUndoOfAKilledPasteMarkerRestoresTheMarker() {
    let content = numbered_lines(12);
    let mut doc = EditorDocument::default();
    doc.handle_paste(&content);
    let marker = doc.get_paste_markers()[0].marker.clone();
    doc.delete_to_line_start();

    assert!(doc.undo());
    assert_eq!(&[marker], doc.get_lines());
    assert_eq!(content, doc.get_text());

    assert!(doc.redo());
    assert_eq!(&[Vec::<u8>::new()], doc.get_lines());

    doc.yank();
    assert_eq!(
        content
            .split(|&b| b == b'\n')
            .map(<[u8]>::to_vec)
            .collect::<Vec<_>>(),
        doc.get_lines()
    );
}

// --- UTF-8 ---

#[rstest]
#[case::latin_accent("café", "caf")]
#[case::emoji("hello👋", "hello")]
#[case::japanese("日本", "日")]
#[case::cjk("中文", "中")]
fn testUtf8BackwardDeletion(#[case] input: &str, #[case] expected: &str) {
    let mut doc = EditorDocument::default();
    doc.set_text(input.as_bytes());
    doc.move_to_line_end();
    doc.delete_char_backward();

    assert_eq!(expected.as_bytes().to_vec(), doc.get_text());
}

/// The cursor is a byte offset into one line. Carrying it to another line
/// clamps it to that line's length, and a length is not a character
/// boundary.
#[test]
fn testMovingDownOntoAShorterLineOfWideCharactersKeepsTheDocumentValid() {
    let mut doc = EditorDocument::default();
    doc.set_text("abcde\n日本".as_bytes());
    doc.set_cursor_line(0);
    doc.set_cursor_col(3);

    doc.move_cursor_down(PHP_INT_MAX);
    assert_eq!(
        3,
        doc.get_cursor_col(),
        "The cursor sits between the two characters, not inside the second."
    );

    doc.insert_text(b"x");
    assert_eq!("abcde\n日x本".as_bytes().to_vec(), doc.get_text());
    assert!(std::str::from_utf8(&doc.get_text()).is_ok());
}

#[test]
fn testMovingUpOntoALineOfWideCharactersKeepsTheDocumentValid() {
    let mut doc = EditorDocument::default();
    doc.set_text("日本\nabcde".as_bytes());
    doc.set_cursor_line(1);
    doc.set_cursor_col(3);

    doc.move_cursor_up(PHP_INT_MAX);
    assert_eq!(3, doc.get_cursor_col());

    doc.insert_text(b"x");
    assert!(std::str::from_utf8(&doc.get_text()).is_ok());
}

#[test]
fn testSetCursorColLandsOnACharacterBoundary() {
    let mut doc = EditorDocument::default();
    doc.set_text("日本語".as_bytes());

    for (asked, expected) in [
        (0, 0),
        (1, 0),
        (2, 0),
        (3, 3),
        (4, 3),
        (5, 3),
        (6, 6),
        (99, 9),
    ] {
        doc.set_cursor_col(asked);
        assert_eq!(
            expected,
            doc.get_cursor_col(),
            "Column {asked} snaps to {expected}."
        );
    }
}

#[test]
fn testDeletingALineLandsTheCursorOnACharacterBoundary() {
    let mut doc = EditorDocument::default();
    doc.set_text("abcde\n日本\nlast".as_bytes());
    doc.set_cursor_line(0);
    doc.set_cursor_col(4);

    doc.delete_line();

    assert_eq!(3, doc.get_cursor_col());
}
