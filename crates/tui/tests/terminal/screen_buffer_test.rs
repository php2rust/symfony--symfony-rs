//! Upstream: symfony/tui Tests/Terminal/ScreenBufferTest.php

use php2rs_rustfony_tui::ansi::ScreenBufferHtmlRenderer;
use php2rs_rustfony_tui::terminal::ScreenBuffer;
use php2rs_rustfony_tui::terminal::screen_buffer::{Cell, Rows};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, position};

/// `$cells[$row][$col]`.
#[track_caller]
fn cell(cells: &Rows, row: i64, col: i64) -> &Cell {
    &cells[&row][&col]
}

/// `assertArrayNotHasKey($col, $cells[$row])`.
#[track_caller]
fn assert_no_cell(cells: &Rows, row: i64, col: i64) {
    assert!(
        !cells[&row].contains_key(&col),
        "row {row} has column {col}"
    );
}

/// `rtrim($line)`.
fn rtrim(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
        .map_or(0, |i| i + 1);
    &line[..end]
}

fn screen(width: i64, height: i64, input: &str) -> ScreenBuffer {
    let mut screen = ScreenBuffer::new(width, height);
    screen.write(input.as_bytes());
    screen
}

#[rstest]
#[case::simple_text(40, 10, "Hello, World!", "Hello, World!")]
#[case::newlines(40, 10, "Line 1\nLine 2\nLine 3", "Line 1\nLine 2\nLine 3")]
#[case::carriage_return(40, 10, "First\rSecond", "Second")]
#[case::clear_screen(40, 10, "Old content\x1b[2J\x1b[HNew content", "New content")]
#[case::utf_8_characters(
    40,
    10,
    "→ Option 1\n  Option 2\n✓ Selected",
    "→ Option 1\n  Option 2\n✓ Selected"
)]
#[case::scroll_up(20, 3, "Line 1\nLine 2\nLine 3\nLine 4", "Line 2\nLine 3\nLine 4")]
#[case::scroll_up_multiple(20, 3, "A\nB\nC\nD\nE\nF", "D\nE\nF")]
#[case::wide_character_plain_text(40, 10, "你好世界", "你好世界")]
#[case::wide_character_multiline(40, 10, "你好\n世界", "你好\n世界")]
fn testWriteAndGetScreen(
    #[case] width: i64,
    #[case] height: i64,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let screen = screen(width, height, input);

    assert_eq!(expected.as_bytes(), screen.get_screen());
}

#[test]
fn testCursorMovement() {
    // Write "Hello", move cursor back 3, overwrite with "XYZ"
    let screen = screen(40, 10, "Hello\x1b[3DXYZ");

    assert_eq!(b"HeXYZ", &screen.get_screen()[..]);
}

#[test]
fn testClearLine() {
    let mut screen = screen(40, 10, "Line 1\nLine 2\nLine 3");
    // Move up one line (from line 3 to line 2) and clear it
    screen.write(b"\x1b[A\x1b[2K");

    // Line 2 is now cleared (empty), cursor stays on line 2
    // getScreen trims trailing whitespace, so empty line 2 becomes ""
    let lines = screen.get_lines();
    assert_eq!(b"Line 1", rtrim(&lines[0]));
    assert_eq!(b"", rtrim(&lines[1]));
    assert_eq!(b"Line 3", rtrim(&lines[2]));
}

#[test]
fn testCursorPositioning() {
    // Move cursor to row 3, column 5 (1-indexed) and write
    let screen = screen(40, 10, "\x1b[3;5HHello");

    let lines = screen.get_lines();
    assert_eq!(b"", &lines[0][..]);
    assert_eq!(b"", &lines[1][..]);
    assert_eq!(b"    Hello", &lines[2][..]);
}

#[test]
fn testDifferentialRenderingSimulation() {
    // Simulate what TUI does: full render first, then differential updates
    // First render - after this, cursor is at row 3, col 10 (after "  Option 3")
    let mut screen = screen(20, 5, "Menu:\n  Option 1\n  Option 2\n  Option 3");

    // Move cursor up 2 lines (from row 3 to row 1), go to start of line, clear, and write
    // Row 1 is "  Option 1", so we're updating that line
    screen.write(b"\x1b[2A\r\x1b[2K> Option 1 (selected)");

    let lines = screen.get_lines();
    assert_eq!(b"Menu:", rtrim(&lines[0]));
    assert_eq!(b"> Option 1 (selected)", rtrim(&lines[1]));
    assert_eq!(b"  Option 2", rtrim(&lines[2]));
    assert_eq!(b"  Option 3", rtrim(&lines[3]));
}

#[test]
fn testSgrCodesInPlainText() {
    // SGR codes (colors, bold, etc.) should be stripped in plain text output
    let screen = screen(40, 10, "\x1b[1m\x1b[32mGreen Bold\x1b[0m Normal");

    assert_eq!(b"Green Bold Normal", &screen.get_screen()[..]);
}

#[test]
fn testSgrCodesPreservedInStyledOutput() {
    let screen = screen(40, 10, "\x1b[1;32mGreen Bold\x1b[0m Normal");

    let styled = screen.get_styled_screen();
    assert_contains("\x1b[1;32m", &styled);
    assert_contains("\x1b[0m", &styled);
    assert_contains("Green Bold", &styled);
}

#[test]
fn testHtmlConversion() {
    let screen = screen(40, 10, "\x1b[1;32mGreen\x1b[0m \x1b[41mRed BG\x1b[0m");

    let html = ScreenBufferHtmlRenderer::default().convert(&screen);
    assert_contains("<span style=\"", &html);
    assert_contains("Green", &html);
    assert_contains("Red BG", &html);
}

#[test]
fn testEraseFromCursorToEndOfLine() {
    let mut screen = screen(40, 10, "Hello World");
    screen.write(b"\x1b[6G\x1b[0K"); // Move to column 6, erase to end of line

    assert_eq!(b"Hello", &screen.get_screen()[..]);
}

#[test]
fn testBackspace() {
    let mut screen = screen(40, 10, "Hello\x08"); // Backspace moves cursor back but doesn't delete

    // Backspace only moves cursor, so if we write something it overwrites
    screen.write(b"!");

    assert_eq!(b"Hell!", &screen.get_screen()[..]);
}

#[test]
fn testDelCharacter() {
    let screen = screen(40, 10, "Hello\x7f\x7f"); // DEL deletes previous characters

    assert_eq!(b"Hel", &screen.get_screen()[..]);
}

#[test]
fn testDelWithCursor() {
    // Simulate typing, then deleting, then showing cursor
    let screen = screen(40, 10, "Content: First\x7f\x7f\x7f\x7f\x7f▌");

    assert_eq!("Content: ▌".as_bytes(), screen.get_screen());
}

#[test]
fn testReverseVideo() {
    // Reverse video is used for cursor display
    let screen = screen(40, 10, "Hello \x1b[7mW\x1b[27morld");

    // Plain text should show the character normally
    assert_eq!(b"Hello World", &screen.get_screen()[..]);

    // HTML should show reversed colors
    let html = ScreenBufferHtmlRenderer::default().convert(&screen);
    assert_contains("background-color:", &html);
    assert_contains(">W</span>", &html);
}

#[test]
fn testApcSequenceSkipped() {
    // APC sequence (used for cursor marker) should be skipped
    let cursor_marker = "\x1b_pi:c\x07";
    let screen = screen(40, 10, &format!("Hello{cursor_marker}World"));

    assert_eq!(b"HelloWorld", &screen.get_screen()[..]);
}

#[test]
fn testCursorWithMarkerAndReverseVideo() {
    // This is how the Editor component renders a cursor
    let cursor_marker = "\x1b_pi:c\x07";
    let screen = screen(
        40,
        10,
        &format!("Hello, {cursor_marker}\x1b[7mW\x1b[27morld!"),
    );

    // Plain text shows the character
    assert_eq!(b"Hello, World!", &screen.get_screen()[..]);

    // HTML shows the cursor with reversed colors
    let html = ScreenBufferHtmlRenderer::default().convert(&screen);
    assert_contains("background-color:", &html);
}

#[test]
fn testEraseFromStartOfLineToCursor() {
    let mut screen = screen(40, 10, "Hello World");
    screen.write(b"\x1b[6G\x1b[1K"); // Move to column 6, erase from start to cursor

    assert_eq!(b"      World", &screen.get_screen()[..]);
}

#[test]
fn testEraseInLineModes0And1ProduceSameInternalState() {
    // Mode 0 (erase cursor to end) + mode 1 (erase start to cursor) should leave an empty line
    let mut screen = screen(40, 10, "Hello World");
    screen.write(b"\x1b[6G"); // Move to column 6
    screen.write(b"\x1b[0K"); // Erase from cursor to end
    screen.write(b"\x1b[1K"); // Erase from start to cursor

    assert_eq!(b"", &screen.get_screen()[..]);
}

#[test]
fn testEraseInLineMode1DoesNotExtendLine() {
    // After erasing from start to cursor, the erased cells should not
    // make the line appear longer than the remaining content
    let mut screen = screen(40, 10, "ABCDE");
    screen.write(b"\x1b[3G"); // Move to column 3 (0-indexed: col 2)
    screen.write(b"\x1b[1K"); // Erase from start to cursor (cols 0-2)

    // Cells 0-2 are erased, cells 3-4 remain ('D', 'E')
    // The line should show spaces for erased positions then DE
    assert_eq!(b"   DE", &screen.get_screen()[..]);

    // Verify that the erased cells are truly removed (not space-filled)
    let cells = screen.get_cells();
    assert_no_cell(cells, 0, 0);
    assert_no_cell(cells, 0, 1);
    assert_no_cell(cells, 0, 2);
    assert_eq!(b"D", &cell(cells, 0, 3).char[..]);
    assert_eq!(b"E", &cell(cells, 0, 4).char[..]);
}

#[test]
fn testGetCellsAndHeight() {
    let screen = screen(40, 10, "\x1b[32mHello\x1b[0m");

    let cells = screen.get_cells();
    assert_eq!(10, screen.get_height());
    assert_eq!(b"H", &cell(cells, 0, 0).char[..]);
    assert_eq!(b"\x1b[32m", &cell(cells, 0, 0).style[..]);
}

#[test]
fn testScrollUpPreservesRowKeys() {
    let screen = screen(20, 3, "Line 1\nLine 2\nLine 3\nLine 4");

    let cells = screen.get_cells();
    assert_eq!(vec![0, 1, 2], cells.keys().copied().collect::<Vec<_>>());
}

#[test]
fn testScrollUpWithStyledContent() {
    let screen = screen(
        20,
        3,
        "\x1b[31mRed\x1b[0m\n\x1b[32mGreen\x1b[0m\nPlain\n\x1b[34mBlue\x1b[0m",
    );

    // Red line scrolled off, Green, Plain, Blue remain
    let cells = screen.get_cells();
    assert_eq!(b"\x1b[32m", &cell(cells, 0, 0).style[..]);
    assert_eq!(b"G", &cell(cells, 0, 0).char[..]);
    assert_eq!(b"", &cell(cells, 1, 0).style[..]);
    assert_eq!(b"P", &cell(cells, 1, 0).char[..]);
    assert_eq!(b"\x1b[34m", &cell(cells, 2, 0).style[..]);
    assert_eq!(b"B", &cell(cells, 2, 0).char[..]);
}

#[test]
fn testScrollUpStyleStatePersists() {
    // Start green style, write 3 lines to fill screen, then scroll and write on new line
    let mut screen = screen(20, 3, "\x1b[32m");
    screen.write(b"Line 1\nLine 2\nLine 3\nNew");

    // "New" should still have the green style since it was never reset
    let cells = screen.get_cells();
    assert_eq!(b"\x1b[32m", &cell(cells, 2, 0).style[..]);
    assert_eq!(b"N", &cell(cells, 2, 0).char[..]);
}

#[test]
fn testScrollUpNewRowIsEmpty() {
    let screen = screen(20, 3, "Line 1\nLine 2\nLine 3\n");

    // After scrolling, the last row should be empty
    let cells = screen.get_cells();
    assert!(cells[&2].is_empty());
}

#[test]
fn testWideCharacterOccupiesTwoCells() {
    let screen = screen(40, 10, "你好");

    let cells = screen.get_cells();
    // Column 0: wide character '你'
    assert_eq!("你".as_bytes(), cell(cells, 0, 0).char);
    // Column 1: placeholder for the second half of '你'
    assert_eq!(b"", &cell(cells, 0, 1).char[..]);
    // Column 2: wide character '好'
    assert_eq!("好".as_bytes(), cell(cells, 0, 2).char);
    // Column 3: placeholder for the second half of '好'
    assert_eq!(b"", &cell(cells, 0, 3).char[..]);
}

#[test]
fn testWideCharacterCursorAdvancesByTwo() {
    // Write one wide char then an ASCII char
    let screen = screen(40, 10, "你A");

    let cells = screen.get_cells();
    assert_eq!("你".as_bytes(), cell(cells, 0, 0).char);
    assert_eq!(b"", &cell(cells, 0, 1).char[..]);
    assert_eq!(b"A", &cell(cells, 0, 2).char[..]);
}

#[test]
fn testWideCharacterMixedWithAscii() {
    let screen = screen(40, 10, "Hi你好OK");

    let cells = screen.get_cells();
    // H(0) i(1) 你(2,3) 好(4,5) O(6) K(7)
    assert_eq!(b"H", &cell(cells, 0, 0).char[..]);
    assert_eq!(b"i", &cell(cells, 0, 1).char[..]);
    assert_eq!("你".as_bytes(), cell(cells, 0, 2).char);
    assert_eq!(b"", &cell(cells, 0, 3).char[..]);
    assert_eq!("好".as_bytes(), cell(cells, 0, 4).char);
    assert_eq!(b"", &cell(cells, 0, 5).char[..]);
    assert_eq!(b"O", &cell(cells, 0, 6).char[..]);
    assert_eq!(b"K", &cell(cells, 0, 7).char[..]);

    assert_eq!("Hi你好OK".as_bytes(), screen.get_screen());
}

#[test]
fn testWideCharacterWithStyle() {
    let screen = screen(40, 10, "\x1b[31m你好\x1b[0m");

    let styled = screen.get_styled_screen();
    assert_contains("你好", &styled);
    assert_contains("\x1b[31m", &styled);
}

#[test]
fn testWideCharacterWithCursorPositioning() {
    // Position cursor at column 4 and write a wide character
    let screen = screen(40, 10, "\x1b[1;5H你");

    let cells = screen.get_cells();
    assert_eq!("你".as_bytes(), cell(cells, 0, 4).char);
    assert_eq!(b"", &cell(cells, 0, 5).char[..]);
}

#[test]
fn testWideCharacterOverwrittenByAscii() {
    let mut screen = screen(40, 10, "你");
    // Move back to column 0 and overwrite with ASCII
    screen.write(b"\rAB");

    let cells = screen.get_cells();
    assert_eq!(b"A", &cell(cells, 0, 0).char[..]);
    assert_eq!(b"B", &cell(cells, 0, 1).char[..]);
}

#[test]
fn testFullwidthForms() {
    // Fullwidth Latin A (U+FF21)
    let screen = screen(40, 10, "Ａ");

    let cells = screen.get_cells();
    assert_eq!("Ａ".as_bytes(), cell(cells, 0, 0).char);
    assert_eq!(b"", &cell(cells, 0, 1).char[..]);
}

#[test]
fn testOverwriteContinuationCellClearsWideChar() {
    let mut screen = screen(40, 10, "你");
    // Move cursor to column 1 (the continuation cell) and overwrite
    screen.write(b"\x1b[1;2HA");

    let cells = screen.get_cells();
    // The wide char at column 0 must be replaced with a space
    assert_eq!(b" ", &cell(cells, 0, 0).char[..]);
    assert_eq!(b"A", &cell(cells, 0, 1).char[..]);
}

#[test]
fn testOverwriteMainCellClearsContinuation() {
    let mut screen = screen(40, 10, "你");
    // Move cursor back to column 0 and overwrite with a narrow char
    screen.write(b"\x1b[1;1HA");

    let cells = screen.get_cells();
    assert_eq!(b"A", &cell(cells, 0, 0).char[..]);
    // The orphaned continuation cell must be replaced with a space
    assert_eq!(b" ", &cell(cells, 0, 1).char[..]);
}

#[test]
fn testWideCharAtScreenEdgeIsSkipped() {
    let mut screen = screen(5, 2, "ABCD");
    // Cursor is now at column 4 (last column), wide char needs 2 cells
    screen.write("你".as_bytes());

    let cells = screen.get_cells();
    // The wide char should NOT be placed, it doesn't fit
    assert_eq!(b"D", &cell(cells, 0, 3).char[..]);
    assert_no_cell(cells, 0, 4);
}

#[test]
fn testEraseFromCursorToEndClearsWideCharOnBoundary() {
    let mut screen = screen(40, 10, "你好");
    // Move cursor to column 1 (continuation cell of 你)
    screen.write(b"\x1b[1;2H");
    // Erase from cursor to end of line
    screen.write(b"\x1b[0K");

    let cells = screen.get_cells();
    // The wide char 你 at col 0 must also be erased since its continuation was erased
    assert_no_cell(cells, 0, 0);
    assert_no_cell(cells, 0, 1);
    assert_no_cell(cells, 0, 2);
    assert_no_cell(cells, 0, 3);
}

#[test]
fn testEraseFromStartToCursorClearsWideCharOnBoundary() {
    let mut screen = screen(40, 10, "AB你好CD");
    // Move cursor to column 2 (main cell of 你)
    screen.write(b"\x1b[1;3H");
    // Erase from start of line to cursor
    screen.write(b"\x1b[1K");

    let cells = screen.get_cells();
    // Cols 0-2 erased, and col 3 (continuation of 你) must also be erased
    assert_no_cell(cells, 0, 0);
    assert_no_cell(cells, 0, 1);
    assert_no_cell(cells, 0, 2);
    assert_no_cell(cells, 0, 3);
    // 好 and CD remain
    assert_eq!("好".as_bytes(), cell(cells, 0, 4).char);
    assert_eq!(b"", &cell(cells, 0, 5).char[..]);
    assert_eq!(b"C", &cell(cells, 0, 6).char[..]);
    assert_eq!(b"D", &cell(cells, 0, 7).char[..]);
}

#[rstest]
#[case::_256_color_index("\x1b[4;58;5;196mHello\x1b[0m", "58;5;196")]
#[case::true_color_rgb("\x1b[4;58;2;255;0;0mHello\x1b[0m", "58;2;255;0;0")]
fn testUnderlineColorPreservedInStyledOutput(#[case] input: &str, #[case] expected_code: &str) {
    let screen = screen(40, 10, input);

    let styled = screen.get_styled_screen();
    assert_contains(expected_code, &styled);
    assert_contains("Hello", &styled);
}

#[test]
fn testUnderlineColorDoesNotCorruptFollowingCodes() {
    // This was the original bug: 58;2;R;G;B sub-parameters were
    // misinterpreted as separate SGR codes (2 → dim, 0 → reset)
    let screen = screen(40, 10, "\x1b[58;2;255;0;0mHello\x1b[0m World");

    // "Hello" must NOT have dim set (code 2 was a sub-parameter, not SGR 2)
    let cells = screen.get_cells();
    let style = &cell(cells, 0, 0).style;
    assert_not_contains("\x1b[2", style);

    // "World" must be rendered (code 0 was a sub-parameter, not SGR 0 reset)
    assert_eq!(b"Hello World", &screen.get_screen()[..]);
}

#[test]
fn testDefaultUnderlineColorResets() {
    // Set underline color, then reset it with SGR 59
    let screen = screen(40, 10, "\x1b[4;58;5;196mRed\x1b[59m Normal\x1b[0m");

    let cells = screen.get_cells();
    // 'R' should have underline color
    assert_contains("58;5;196", &cell(cells, 0, 0).style);
    // ' ' (space before "Normal") should NOT have underline color
    assert_not_contains("58;", &cell(cells, 0, 3).style);
}

#[test]
fn testGetScreenAndGetStyledScreenTrimConsistently() {
    let screen = screen(40, 5, "Line 1\n\x1b[32mLine 3\x1b[0m");

    let plain = screen.get_screen();
    let styled = screen.get_styled_screen();
    let plain_lines = plain.split(|&b| b == b'\n').count();
    let styled_lines = styled.split(|&b| b == b'\n').count();

    assert_eq!(plain_lines, styled_lines);
}

#[test]
fn testEmptyScreenReturnsEmptyString() {
    let screen = ScreenBuffer::new(40, 5);

    assert_eq!(b"", &screen.get_screen()[..]);
    assert_eq!(b"", &screen.get_styled_screen()[..]);
}

#[test]
fn testClearAndSgrResetProduceSameStyleState() {
    // Write styled text, then SGR reset, then a character
    let screen_a = screen(40, 10, "\x1b[1;3;4;31;42mStyled\x1b[0mA");

    // Write styled text, then clear(), then a character
    let mut screen_b = screen(40, 10, "\x1b[1;3;4;31;42mStyled");
    screen_b.clear();
    screen_b.write(b"A");

    let cells_a = screen_a.get_cells();
    let cells_b = screen_b.get_cells();

    // Both 'A' characters should have the same (empty) style
    assert_eq!(cell(cells_b, 0, 0).style, cell(cells_a, 0, 6).style);
    assert_eq!(b"", &cell(cells_a, 0, 6).style[..]);
}

#[rstest]
#[case::dcs("AB\x1bPq;sixeldata\x1b\\CD", "ABCD")]
#[case::pm("AB\x1b^private\x1b\\CD", "ABCD")]
#[case::sos("AB\x1bXstring\x1b\\CD", "ABCD")]
#[case::fe_ind_ri("\x1bDAB\x1bMCD", "ABCD")]
#[case::fp_decsc_decrc("\x1b7AB\x1b8CD", "ABCD")]
#[case::nf_charset_designation("\x1b(0AB\x1b(BCD", "ABCD")]
#[case::private_mode_set_reset("Hello\x1b[?25h\x1b[?25l World", "Hello World")]
#[case::standard_mode_set_reset("Hello\x1b[25h\x1b[25l World", "Hello World")]
fn testEscapeSequenceIsIgnored(#[case] input: &str, #[case] expected_screen: &str) {
    let screen = screen(40, 5, input);

    assert_eq!(expected_screen.as_bytes(), screen.get_screen());
}

/// A repeat count of 0 means the same as an omitted one, so both move a
/// single position.
#[rstest]
#[case::no_move("", 2, 4)]
#[case::up_default_count("\x1b[A", 1, 4)]
#[case::up_zero_count("\x1b[0A", 1, 4)]
#[case::down_zero_count("\x1b[0B", 3, 4)]
#[case::forward_zero_count("\x1b[0C", 2, 5)]
#[case::back_zero_count("\x1b[0D", 2, 3)]
fn testAZeroRepeatCountMovesOnePosition(
    #[case] sequence: &str,
    #[case] expected_row: usize,
    #[case] expected_col: usize,
) {
    let mut buffer = screen(20, 6, "\x1b[3;5H");
    buffer.write(sequence.as_bytes());
    buffer.write(b"X");

    for (row, line) in buffer.get_lines().iter().enumerate() {
        if let Some(col) = position(line, "X") {
            assert_eq!((expected_row, expected_col), (row, col));

            return;
        }
    }

    panic!("The written character was not found on the screen.");
}

/// An erase unsets cells in the middle of a row, so the number of cells in
/// that row no longer matches the columns they sit in.
#[test]
fn testWritingRightOfAnErasedRangeKeepsTheCharactersInBetween() {
    let mut buffer = screen(20, 3, "abcdefghij");
    buffer.write(b"\x1b[1;5H"); // row 1, column 5
    buffer.write(b"\x1b[1K"); // erase from the start of the line to the cursor
    buffer.write(b"\x1b[1;13H"); // row 1, column 13
    buffer.write(b"X");

    assert_eq!(b"     fghij  X", &buffer.get_lines()[0][..]);
}

#[test]
fn testWritingRightOfAnErasedRangeKeepsTheirStyles() {
    let mut buffer = screen(20, 3, "\x1b[31mabcdefghij\x1b[0m");
    buffer.write(b"\x1b[1;5H\x1b[1K");
    buffer.write(b"\x1b[1;13HX");

    assert_contains("\x1b[31mfghij", buffer.get_styled_screen());
}

#[test]
fn testScrollbackOfAZeroHeightBuffer() {
    let buffer = screen(20, 0, "a\nb\n");

    assert_eq!(vec![b"".to_vec(), b"".to_vec()], buffer.get_scrollback());
}

#[test]
fn testErasingTheScrollbackDropsTheLinesThatScrolledOff() {
    let mut buffer = screen(20, 2, "a\nb\nc\n");
    assert_eq!(vec![b"a".to_vec(), b"b".to_vec()], buffer.get_scrollback());

    buffer.write(b"\x1b[3J");

    assert_eq!(Vec::<Vec<u8>>::new(), buffer.get_scrollback());
}

#[rstest]
#[case::after_ascii(b"ab\xFFcd \xC3\xA9", "abcd é")]
#[case::after_a_non_ascii_character(b"\xC3\xA9\xFFx", "éx")]
#[case::overlong_sequence(b"h\xC3\xA9llo \xC0\x80w\xC3\xB6rld", "héllo wörld")]
#[case::at_the_end(b"e\xCC\x81 ok\xFF", "e\u{301} ok")]
#[case::before_an_escape_sequence(b"a\xFF\x1b[0mb", "ab")]
fn testIllFormedUtf8KeepsTheTextAroundIt(#[case] input: &[u8], #[case] expected: &str) {
    let mut screen = ScreenBuffer::new(40, 10);
    screen.write(input);

    assert_eq!(expected.as_bytes(), screen.get_screen());
}

#[rstest]
#[case::background("\x1b[41m   ")]
#[case::true_color_background("\x1b[48;2;0;0;0m   ")]
#[case::reverse("\x1b[7m   ")]
#[case::underline("\x1b[4m   ")]
#[case::curly_underline("\x1b[4:3m   ")]
#[case::double_underline("\x1b[21m   ")]
#[case::strikethrough("\x1b[9m   ")]
#[case::after_unstyled_spaces("  \x1b[41m ")]
fn testStyledScreenKeepsTheLastRowsWhoseSpacesShow(#[case] spaces: &str) {
    let buffer = screen(
        5,
        4,
        &format!("a\r\n\r\n{spaces}\x1b[0m\r\n \x1b[1m \x1b[0m"),
    );

    assert_eq!(
        format!("a\n\n{spaces}\x1b[0m").as_bytes(),
        buffer.get_styled_screen()
    );
    assert_eq!(
        b"a",
        &buffer.get_screen()[..],
        "The plain text has nothing to show there."
    );
}

#[rstest]
#[case::unstyled("   ")]
#[case::bold("\x1b[1m   ")]
#[case::foreground("\x1b[31m   ")]
#[case::underline_color_without_underline("\x1b[58;5;1m   ")]
#[case::hyperlink("\x1b]8;;https://example.com\x07   \x1b]8;;\x07")]
#[case::erased_background("\x1b[41m   \x1b[0m\x1b[2K")]
fn testStyledScreenTrimsTheLastRowsWhoseSpacesDoNotShow(#[case] spaces: &str) {
    let buffer = screen(5, 3, &format!("a\r\n{spaces}\x1b[0m"));

    assert_eq!(b"a", &buffer.get_styled_screen()[..]);
}

#[rstest]
#[case::to_the_end_of_the_line("ab\x1b[41m\x1b[K", "ab\x1b[41m   \x1b[0m")]
#[case::to_the_cursor("abcde\x1b[41m\x1b[1;3H\x1b[1K", "\x1b[41m   \x1b[0mde")]
#[case::to_a_cursor_past_the_last_column("abcde\x1b[41m\x1b[1K", "\x1b[41m     \x1b[0m")]
#[case::line("abc\x1b[41m\x1b[2K", "\x1b[41m     \x1b[0m")]
#[case::to_the_end_of_the_screen(
    "ab\r\ncd\x1b[41m\x1b[1;2H\x1b[J",
    "a\x1b[41m    \x1b[0m\n\x1b[41m     \x1b[0m\n\x1b[41m     \x1b[0m"
)]
#[case::to_the_cursor_from_the_start_of_the_screen(
    "ab\r\ncdef\x1b[41m\x1b[2;2H\x1b[1J",
    "\x1b[41m     \x1b[0m\n\x1b[41m  \x1b[0mef"
)]
#[case::screen(
    "ab\x1b[41m\x1b[2J",
    "\x1b[41m     \x1b[0m\n\x1b[41m     \x1b[0m\n\x1b[41m     \x1b[0m"
)]
#[case::only_the_background_is_used("ab\x1b[1;4;7;32;48;5;21m\x1b[K", "ab\x1b[48;5;21m   \x1b[0m")]
#[case::reverse_without_a_background("ab\x1b[7m\x1b[K", "ab")]
#[case::background_turned_off("ab\x1b[41m\x1b[49m\x1b[K", "ab")]
#[case::text_written_on_the_erased_cells(
    "\x1b[41m\x1b[2K\x1b[0m\x1b[1;3Hx",
    "\x1b[41m  \x1b[0mx\x1b[41m  \x1b[0m"
)]
fn testErasedCellsGetTheCurrentBackground(#[case] data: &str, #[case] expected: &str) {
    assert_eq!(expected.as_bytes(), screen(5, 3, data).get_styled_screen());
}
