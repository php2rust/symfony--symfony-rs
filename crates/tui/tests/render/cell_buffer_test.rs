//! Upstream: symfony/tui Tests/Render/CellBufferTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::ansi::ansi_utils;
use php2rs_rustfony_tui::render::{CellBuffer, CursorPosition};
use php2rs_rustfony_tui::style::CursorShape;
use rstest::rstest;

use crate::support::contains;

/// `preg_replace('/\x1b\[[0-9;]*m/', '', $line)`.
fn plain(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if line[i..].starts_with(b"\x1b[") {
            let params = line[i + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit() || **b == b';')
                .count();
            if line.get(i + 2 + params) == Some(&b'm') {
                i += 2 + params + 1;
                continue;
            }
        }
        out.push(line[i]);
        i += 1;
    }
    out
}

/// `preg_match_all('/\x1b\[[0-9;]*m/', $line)`.
fn count_sgr(line: &[u8]) -> usize {
    let mut count = 0;
    let mut i = 0;
    while i < line.len() {
        if line[i..].starts_with(b"\x1b[") {
            let params = line[i + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit() || **b == b';')
                .count();
            if line.get(i + 2 + params) == Some(&b'm') {
                count += 1;
                i += 2 + params + 1;
                continue;
            }
        }
        i += 1;
    }
    count
}

fn buffer(width: i64, height: i64) -> CellBuffer {
    CellBuffer::new(width, height).expect("valid dimensions")
}

#[rstest]
#[case::zero_width(0, 5, "CellBuffer dimensions must be at least 1x1, got 0x5")]
#[case::zero_height(10, 0, "CellBuffer dimensions must be at least 1x1, got 10x0")]
#[case::negative_width(-1, 5, "CellBuffer dimensions must be at least 1x1, got -1x5")]
#[case::negative_height(10, -3, "CellBuffer dimensions must be at least 1x1, got 10x-3")]
#[case::both_zero(0, 0, "CellBuffer dimensions must be at least 1x1, got 0x0")]
fn testConstructorRejectsInvalidDimensions(
    #[case] width: i64,
    #[case] height: i64,
    #[case] expected_message: &str,
) {
    let error = CellBuffer::new(width, height).expect_err("invalid dimensions");
    assert!(matches!(error, Exception::InvalidArgument(_)));
    assert!(error.message().contains(expected_message));
}

#[test]
fn testMinimalValidBuffer() {
    let buffer = buffer(1, 1);

    assert_eq!(buffer.get_width(), 1);
    assert_eq!(buffer.get_height(), 1);

    let lines = buffer.to_lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0], b" ");
}

#[test]
fn testEmptyBuffer() {
    let buf = buffer(10, 3);
    let lines = buf.to_lines();

    assert_eq!(lines.len(), 3);
    for line in &lines {
        assert_eq!(line, b"          "); // 10 spaces
    }
}

#[test]
fn testWritePlainText() {
    let mut buf = buffer(20, 3);
    buf.write_ansi_lines(&["Hello, World!"], 0, 0, false);

    let lines = buf.to_lines();
    assert_eq!(lines[0], b"Hello, World!       ");
    assert_eq!(lines[1], b"                    ");
}

#[test]
fn testWriteMultipleLines() {
    let mut buf = buffer(20, 5);
    buf.write_ansi_lines(&["Line 1", "Line 2", "Line 3"], 0, 0, false);

    let lines = buf.to_lines();
    assert!(lines[0].starts_with(b"Line 1"));
    assert!(lines[1].starts_with(b"Line 2"));
    assert!(lines[2].starts_with(b"Line 3"));
}

#[test]
fn testWriteAtOffset() {
    let mut buf = buffer(20, 5);
    buf.write_ansi_lines(&["Offset"], 2, 5, false);

    let lines = buf.to_lines();
    // Row 0 and 1 should be all spaces
    assert_eq!(lines[0], b"                    ");
    assert_eq!(lines[1], b"                    ");
    // Row 2 should have 5 spaces then "Offset"
    assert_eq!(lines[2], b"     Offset         ");
}

#[rstest]
#[case::red_foreground("\x1b[31mRed\x1b[0m Normal", 20, &["31", "Red", "Normal"])]
#[case::bold_attribute("\x1b[1mBold\x1b[0m", 10, &["\x1b[", "1", "Bold"])]
#[case::true_color_foreground("\x1b[38;2;255;128;0mHi\x1b[0m", 10, &["38;2;255;128;0", "Hi"])]
#[case::true_color_background("\x1b[48;2;30;30;46mBg\x1b[0m", 10, &["48;2;30;30;46", "Bg"])]
#[case::color_256_foreground("\x1b[38;5;196mHi\x1b[0m", 10, &["38;5;196"])]
fn testAnsiStylePreserved(
    #[case] input: &str,
    #[case] width: i64,
    #[case] expected_substrings: &[&str],
) {
    let mut buf = buffer(width, 1);
    buf.write_ansi_lines(&[input], 0, 0, false);

    let lines = buf.to_lines();
    for expected in expected_substrings {
        assert!(contains(&lines[0], expected.as_bytes()), "{expected:?}");
    }
}

#[test]
fn testOverlayCompositing() {
    let mut buf = buffer(20, 5);

    // Write base content
    buf.write_ansi_lines(
        &[
            "Background content  ",
            "Line 2 of base      ",
            "Line 3 of base      ",
            "Line 4 of base      ",
        ],
        0,
        0,
        false,
    );

    // Write overlay on top at position (1, 5)
    buf.write_ansi_lines(&["OVERLAY", "DATA   "], 1, 5, false);

    let lines = buf.to_lines();
    let plain: Vec<_> = lines.iter().map(|l| plain(l)).collect();

    assert_eq!(plain[0], b"Background content  ");
    assert_eq!(plain[1], b"Line OVERLAYse      "); // Overlay overwrites cols 5-11
    assert_eq!(plain[2], b"Line DATA   se      "); // "DATA   " overwrites cols 5-11
    assert_eq!(plain[3], b"Line 4 of base      ");
}

#[test]
fn testStyleOnlyChangesOnDifference() {
    let mut buf = buffer(10, 1);
    // All same color: should produce one SGR, not 5
    buf.write_ansi_lines(&["\x1b[31mAAAAA\x1b[0m"], 0, 0, false);

    let lines = buf.to_lines();
    // Count SGR sequences: should be exactly 2 (set + reset at end)
    assert_eq!(count_sgr(&lines[0]), 2);
}

#[test]
fn testCursorMarkerDetected() {
    let mut buf = buffer(20, 3);
    buf.write_ansi_lines(&["Hello\x1b_pi:c\x07 World"], 0, 0, false);

    let cursor = buf.get_cursor_position().expect("a cursor");
    assert_eq!(cursor.row, 0);
    assert_eq!(cursor.col, 5);

    // Cursor marker should NOT appear in toLines, position is handled separately
    let lines = buf.to_lines();
    assert!(!contains(&lines[0], b"\x1b_pi:c\x07"));
}

#[test]
fn testCursorMarkerWithOffset() {
    let mut buf = buffer(20, 5);
    buf.write_ansi_lines(&["Test\x1b_pi:c\x07!"], 2, 3, false);

    let cursor = buf.get_cursor_position().expect("a cursor");
    assert_eq!(cursor.row, 2);
    assert_eq!(cursor.col, 7); // 3 (startCol) + 4 ("Test")
}

#[test]
fn testLineBeyondBufferIgnored() {
    let mut buf = buffer(10, 2);
    // Writing 5 lines into a 2-row buffer: only first 2 should be written
    buf.write_ansi_lines(
        &["Line 1", "Line 2", "Line 3", "Line 4", "Line 5"],
        0,
        0,
        false,
    );

    let lines = buf.to_lines();
    assert_eq!(lines.len(), 2);
}

#[test]
fn testTextTruncatedAtWidth() {
    let mut buf = buffer(5, 1);
    buf.write_ansi_lines(&["Hello World"], 0, 0, false);

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), b"Hello");
}

#[test]
fn testResetBetweenDifferentStyles() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["\x1b[31mR\x1b[32mG\x1b[0m"], 0, 0, false);

    let lines = buf.to_lines();
    // Should have style change between R and G
    assert!(contains(&lines[0], b"R"));
    assert!(contains(&lines[0], b"G"));
    // Should have at least 3 SGR sequences (red, green, reset)
    assert!(count_sgr(&lines[0]) >= 3);
}

#[test]
fn testTabExpansion() {
    let mut buf = buffer(20, 1);
    buf.write_ansi_lines(&["A\tB"], 0, 0, false);

    let lines = buf.to_lines();
    // Tab should expand to 3 spaces
    assert_eq!(plain(&lines[0]), b"A   B               ");
}

#[test]
fn testMultipleStyleAttributes() {
    let mut buf = buffer(10, 1);
    // Bold + italic + red
    buf.write_ansi_lines(&["\x1b[1;3;31mHi\x1b[0m"], 0, 0, false);

    let lines = buf.to_lines();
    // The output SGR should contain bold (1), italic (3), and red (31)
    assert!(contains(&lines[0], b"1"));
    assert!(contains(&lines[0], b"3"));
    assert!(contains(&lines[0], b"31"));
}

#[test]
fn testStyleResetsAtEachLine() {
    let mut buf = buffer(10, 2);
    // Set red on first line, don't reset; but each line starts fresh
    buf.write_ansi_lines(&["\x1b[31mLine1", "Line2"], 0, 0, false);

    let lines = buf.to_lines();
    // Line 2 should NOT have red foreground: state resets per line
    assert!(!contains(&lines[1], b"31"));
}

#[test]
fn testOverlayDoesNotAffectSurroundingCells() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["ABCDEFGHIJ"], 0, 0, false);
    buf.write_ansi_lines(&["XY"], 0, 3, false);

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), b"ABCXYFGHIJ");
}

#[test]
fn testRoundtripPlainText() {
    // Write plain lines, read back; should match (with padding)
    let mut buf = buffer(10, 3);
    buf.write_ansi_lines(&["Hello", "World", "!"], 0, 0, false);

    let lines = buf.to_lines();
    let plain: Vec<_> = lines.iter().map(|l| plain(l)).collect();

    assert_eq!(plain[0], b"Hello     ");
    assert_eq!(plain[1], b"World     ");
    assert_eq!(plain[2], b"!         ");
}

#[test]
fn testOscHyperlinkStripped() {
    let mut buf = buffer(20, 1);
    // OSC 8 hyperlink should be consumed (not rendered as visible chars)
    buf.write_ansi_lines(
        &["\x1b]8;;https://example.com\x07Link\x1b]8;;\x07 Text"],
        0,
        0,
        false,
    );

    let lines = buf.to_lines();
    // Only "Link Text" should be visible
    assert!(plain(&lines[0]).starts_with(b"Link Text"));
}

#[test]
fn testBrightForegroundColors() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["\x1b[91mHi\x1b[0m"], 0, 0, false);

    let lines = buf.to_lines();
    assert!(contains(&lines[0], b"91"));
}

#[test]
fn testClearCursorPosition() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["A\x1b_pi:c\x07B"], 0, 0, false);

    let cursor = buf.get_cursor_position().expect("a cursor");
    assert_eq!(cursor.row, 0);
    assert_eq!(cursor.col, 1);

    buf.clear_cursor_position();
    assert_eq!(buf.get_cursor_position(), None);
}

#[rstest]
#[case::plain_text("Hello", -3, "Hello     ", None)]
#[case::with_ansi_styles("\x1b[31mRed\x1b[0m", -5, "Red       ", Some("31"))]
#[case::with_tab("A\tB", -2, "A   B     ", None)]
fn testNegativeStartColIsClamped(
    #[case] input: &str,
    #[case] start_col: i64,
    #[case] expected_plain: &str,
    #[case] expected_substring: Option<&str>,
) {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&[input], 0, start_col, false);

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), expected_plain.as_bytes());
    if let Some(expected_substring) = expected_substring {
        assert!(contains(&lines[0], expected_substring.as_bytes()));
    }
}

#[test]
fn testNegativeStartColDoesNotCorruptBuffer() {
    let mut buf = buffer(10, 2);
    buf.write_ansi_lines(&["ABCDEFGHIJ"], 0, 0, false); // fill row 0
    buf.write_ansi_lines(&["XY"], 0, -1, false); // negative startCol, should clamp to 0

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), b"XYCDEFGHIJ");
    // Row 1 should be untouched
    assert_eq!(plain(&lines[1]), b"          ");
}

#[test]
fn testUnicodeGraphemesWrittenCorrectly() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["café"], 0, 0, false);

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), "café      ".as_bytes());
}

#[test]
fn testWideCharactersTakesTwoCells() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["A漢B"], 0, 0, false);

    let lines = buf.to_lines();
    // '漢' is 2 cells wide, so: A(1) + 漢(2) + B(1) = 4 cells, plus 6 spaces
    assert_eq!(plain(&lines[0]), "A漢B      ".as_bytes());
}

#[test]
fn testUnicodeAtOffset() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["café"], 0, 3, false);

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), "   café   ".as_bytes());
}

#[test]
fn testWideCharTruncatedAtBoundary() {
    // Buffer width 5, write a wide char that would start at col 4
    // (needs 2 cells but only 1 available), should be replaced with a space
    let mut buf = buffer(5, 1);
    buf.write_ansi_lines(&["ABCD漢"], 0, 0, false);

    let lines = buf.to_lines();
    assert_eq!(plain(&lines[0]), b"ABCD ");
}

#[test]
fn testCombiningMarkStaysInTheCellOfItsBaseCharacter() {
    let mut buf = buffer(4, 1);
    buf.write_ansi_lines(&["e\u{0301}x"], 0, 0, false);

    assert_eq!(buf.to_lines()[0], "e\u{0301}x  ".as_bytes());
}

#[test]
fn testZeroWidthCharacterGoesInTheCellBeforeIt() {
    let mut buf = buffer(6, 1);
    buf.write_ansi_lines(&["......"], 0, 0, false);
    buf.write_ansi_lines(&["a\u{2067}漢\u{2069}b"], 0, 0, false);

    assert_eq!(buf.to_lines()[0], "a\u{2067}漢\u{2069}b..".as_bytes());

    buf.write_ansi_lines(&["cd\u{2069}"], 0, 0, false);

    assert_eq!(buf.to_lines()[0], "cd\u{2069} b..".as_bytes());
}

#[test]
fn testCombiningMarkSplitFromItsBaseCharacterStaysInTheCellOfIt() {
    let mut buf = buffer(4, 1);
    buf.write_ansi_lines(&["e\x1b[1m\u{0301}\x1b[0mx"], 0, 0, false);

    assert_eq!(buf.to_lines()[0], "e\u{0301}x  ".as_bytes());
}

#[test]
fn testZeroWidthCharacterAtTheStartOfARowIsDropped() {
    let mut buf = buffer(4, 1);
    buf.write_ansi_lines(&["\u{2068}ab\u{2069}"], 0, 0, false);

    assert_eq!(buf.to_lines()[0], "ab\u{2069}  ".as_bytes());
}

#[test]
fn testCursorMarkerAfterZeroWidthCharacters() {
    let mut buf = buffer(10, 1);
    let mut line = "\u{2068}ab\u{2069}\u{200B}".as_bytes().to_vec();
    line.extend(ansi_utils::cursor_marker(CursorShape::Block));
    line.push(b'c');
    buf.write_ansi_lines(&[line], 0, 0, false);

    assert_eq!(
        buf.get_cursor_position(),
        Some(CursorPosition { row: 0, col: 2 })
    );
}

#[test]
fn testEmojiSequenceTakesTwoCells() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let mut buf = buffer(5, 1);
    buf.write_ansi_lines(&[format!("{family}xyz")], 0, 0, false);

    assert_eq!(buf.to_lines()[0], format!("{family}xyz").as_bytes());
}

#[test]
fn testWritingOverTheSecondCellOfAWideCharKeepsTheLineWidth() {
    let mut buf = buffer(4, 1);
    buf.write_ansi_lines(&["漢字"], 0, 0, false);
    buf.write_ansi_lines(&["x"], 0, 1, false);

    assert_eq!(buf.to_lines()[0], " x字".as_bytes());
}

#[test]
fn testWritingOverTheFirstCellOfAWideCharKeepsTheLineWidth() {
    let mut buf = buffer(4, 1);
    buf.write_ansi_lines(&["漢字"], 0, 0, false);
    buf.write_ansi_lines(&["x"], 0, 0, false);

    assert_eq!(buf.to_lines()[0], "x 字".as_bytes());
}

#[test]
fn testTabTakesTheSameWidthAsInAnsiUtils() {
    let mut buf = buffer(10, 1);
    buf.write_ansi_lines(&["a\tb"], 0, 0, false);

    let line = &buf.to_lines()[0];
    let trimmed = line.trim_ascii_end();
    assert_eq!(
        ansi_utils::visible_width(b"a\tb"),
        ansi_utils::visible_width(trimmed)
    );
}

#[test]
fn testWritingAWideCharAcrossTwoWideCharsKeepsTheLineWidth() {
    let mut buf = buffer(4, 1);
    buf.write_ansi_lines(&["漢字"], 0, 0, false);
    buf.write_ansi_lines(&["漢"], 0, 1, false);

    assert_eq!(buf.to_lines()[0], " 漢 ".as_bytes());
}

#[rstest]
#[case::after_ascii(b"ab\xFFcd \xC3\xA9", "abcd é")]
#[case::after_a_non_ascii_character(b"\xC3\xA9\xFFx", "éx")]
#[case::overlong_sequence(b"h\xC3\xA9llo \xC0\x80w\xC3\xB6rld", "héllo wörld")]
#[case::at_the_end(b"e\xCC\x81 ok\xFF", "e\u{301} ok")]
#[case::before_an_escape_sequence(b"a\xFF\x1b[0mb", "ab")]
fn testIllFormedUtf8KeepsTheTextAroundIt(#[case] input: &[u8], #[case] expected: &str) {
    let mut buf = buffer(20, 1);
    buf.write_ansi_lines(&[input], 0, 0, false);

    assert_eq!(expected.as_bytes(), buf.to_lines()[0].trim_ascii_end());
}

#[rstest]
#[case::curly_underline("\x1b[4:3m", "\x1b[0;4mx\x1b[0m")]
#[case::curly_underline_between_other_styles("\x1b[1;4:3;31m", "\x1b[0;1;4;31mx\x1b[0m")]
#[case::no_underline("\x1b[1;4m\x1b[4:0m", "\x1b[0;1mx\x1b[0m")]
#[case::rgb_fg_with_an_empty_color_space("\x1b[38:2::255:0:0m", "\x1b[0;38:2::255:0:0mx\x1b[0m")]
#[case::rgb_bg_without_a_color_space("\x1b[48:2:1:2:3m", "\x1b[0;48:2:1:2:3mx\x1b[0m")]
#[case::_256_color_fg_and_bg("\x1b[38:5:82;48:5:0m", "\x1b[0;38:5:82;48:5:0mx\x1b[0m")]
#[case::colors_turned_off("\x1b[38:5:82;48:5:0;39;49m", "x")]
#[case::underline_color("\x1b[4;58:2::255:0:0m", "\x1b[0;4mx\x1b[0m")]
#[case::_256_color_underline_with_semicolons("\x1b[4;58;5;1;3m", "\x1b[0;3;4mx\x1b[0m")]
#[case::rgb_underline_with_semicolons("\x1b[4;58;2;0;0;1;3m", "\x1b[0;3;4mx\x1b[0m")]
#[case::missing_rgb_component("\x1b[38:2:255:0;1m", "\x1b[0;1mx\x1b[0m")]
#[case::other_parameter_with_colons("\x1b[31:5;1m", "\x1b[0;1mx\x1b[0m")]
fn testUnderlineStylesAndColonColors(#[case] sequence: &str, #[case] expected: &str) {
    let mut buf = buffer(1, 1);
    buf.write_ansi_lines(&[format!("{sequence}x")], 0, 0, false);

    assert_eq!(expected.as_bytes(), buf.to_lines()[0]);
}
