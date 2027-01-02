//! Upstream: symfony/tui Tests/Ansi/TextWrapperTest.php

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::ansi::text_wrapper::{Chunk, TextWrapper};
use rstest::rstest;

use crate::support::assert_contains;

fn wrap(text: impl AsRef<[u8]>, width: i64) -> Vec<Vec<u8>> {
    TextWrapper::wrap_text_with_ansi(text.as_ref(), width)
}

fn chunks(text: impl AsRef<[u8]>, width: i64) -> Vec<Chunk> {
    TextWrapper::wrap_line_into_chunks(text.as_ref(), width)
}

fn lines(expected: &[&str]) -> Vec<Vec<u8>> {
    expected.iter().map(|s| s.as_bytes().to_vec()).collect()
}

fn chunk(text: &str, start_index: usize, end_index: usize) -> Chunk {
    Chunk {
        text: text.as_bytes().to_vec(),
        start_index,
        end_index,
    }
}

fn width(s: impl AsRef<[u8]>) -> usize {
    AnsiUtils::visible_width(s.as_ref())
}

fn rtrim(s: &[u8]) -> &[u8] {
    let end = s
        .iter()
        .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
        .map_or(0, |i| i + 1);
    &s[..end]
}

#[test]
fn testAStyledUnderlineContinuesOnTheWrappedLines() {
    let lines = wrap("\x1b[4:3mcurly underline that wraps\x1b[4:0m", 10);

    assert_eq!(3, lines.len());
    for line in &lines {
        assert!(line.starts_with(b"\x1b[4:3m"));
    }
}

#[rstest]
#[case::short_line_fits("Hello", 20, &["Hello"])]
#[case::empty_string("", 20, &[""])]
#[case::long_line_wraps_at_word_boundary("Hello World", 5, &["Hello", "World"])]
#[case::newlines_preserved("Hello\nWorld", 20, &["Hello", "World"])]
#[case::CRLF_line_endings("Hello\r\nWorld", 20, &["Hello", "World"])]
#[case::CR_line_endings("Hello\rWorld\r", 20, &["Hello", "World", ""])]
#[case::mixed_line_endings("a\r\nb\rc\nd", 20, &["a", "b", "c", "d"])]
#[case::CR_line_endings_with_invalid_width("Hello\r\nWorld", 0, &["Hello", "World"])]
#[case::multiple_spaces_preserved("Hello   World", 20, &["Hello   World"])]
fn testWrapBasic(#[case] input: &str, #[case] width: i64, #[case] expected: &[&str]) {
    assert_eq!(lines(expected), wrap(input, width));
}

#[test]
fn testWrapWithAnsiCodes() {
    let lines = wrap("\x1b[31mHello World\x1b[0m", 5);

    assert_eq!(2, lines.len());
    // Each line should have <= 5 visible width
    assert!(width(&lines[0]) <= 5);
    assert!(width(&lines[1]) <= 5);
}

#[test]
fn testWrapWhitespaceOnlyLineWithTrailingAnsiCodeRespectsWidth() {
    // A syntax highlighter emits a color code around an indentation-only line
    // and closes it with a reset. The trailing reset must not keep the
    // whitespace from being trimmed, which would exceed the requested width.
    let styled = format!("\x1b[38;5;245m{}\x1b[0m", " ".repeat(82));
    for (i, line) in wrap(styled, 79).iter().enumerate() {
        assert!(
            width(line) <= 79,
            "Line {i} exceeds width: width={}",
            width(line)
        );
    }
}

#[test]
fn testWrapAnsiCodesPreservedAcrossLines() {
    // Bold text that wraps
    let lines = wrap("\x1b[1mHello World\x1b[0m", 6);

    // Second line should also have the bold code
    assert_contains("\x1b[1m", &lines[0]);
}

#[test]
fn testWrapVeryLongWord() {
    let lines = wrap("Supercalifragilistic", 5);

    // Should break the word into multiple lines
    assert!(lines.len() > 1);

    // Each line should be <= 5 visible chars
    for line in &lines {
        assert!(width(line) <= 5);
    }
}

#[test]
fn testAllLinesRespectWidth() {
    let text = "This is a longer text that should be wrapped properly across multiple lines without exceeding the width.";
    for (i, line) in wrap(text, 20).iter().enumerate() {
        assert!(width(line) <= 20, "Line {i} exceeds width");
    }
}

// --- wrapLineIntoChunks tests ---

#[rstest]
#[case::empty_string("", 20, vec![chunk("", 0, 0)])]
#[case::short_line("Hello", 20, vec![chunk("Hello", 0, 5)])]
fn testChunksBasic(#[case] input: &str, #[case] width: i64, #[case] expected: Vec<Chunk>) {
    assert_eq!(expected, chunks(input, width));
}

#[test]
fn testChunksWordWrap() {
    // "hello world" at width 6 wraps to two chunks
    let chunks = chunks("hello world", 6);

    assert_eq!(2, chunks.len());

    // First chunk: "hello " (includes trailing space) at [0, 6)
    assert_eq!(0, chunks[0].start_index);
    assert_eq!(6, chunks[0].end_index);
    assert_contains("hello", &chunks[0].text);

    // Second chunk: "world" at [6, 11)
    assert_eq!(chunk("world", 6, 11), chunks[1]);
}

#[test]
fn testChunksMultipleWraps() {
    // "aa bb cc dd" at width 3 should produce 4 chunks
    let chunks = chunks("aa bb cc dd", 3);

    assert_eq!(4, chunks.len());

    // Each chunk's startIndex should match the start of its word
    // (the space between words is consumed by wrapping)
    assert_eq!(0, chunks[0].start_index);
    assert_eq!(3, chunks[1].start_index);
    assert_eq!(6, chunks[2].start_index);
    assert_eq!(9, chunks[3].start_index);

    // Verify text content
    assert_contains("aa", &chunks[0].text);
    assert_contains("bb", &chunks[1].text);
    assert_contains("cc", &chunks[2].text);
    assert_eq!(b"dd".to_vec(), chunks[3].text);
}

#[test]
fn testChunksLongWord() {
    // Long word that must be force-broken
    let chunks = chunks("abcdefghij", 4);

    assert!(chunks.len() > 1);

    // Chunks should cover the entire string
    assert_eq!(0, chunks[0].start_index);
    assert_eq!(10, chunks[chunks.len() - 1].end_index);

    // No gaps between chunks
    for pair in chunks.windows(2) {
        assert_eq!(
            pair[0].end_index, pair[1].start_index,
            "Chunks should be contiguous for force-broken words"
        );
    }
}

#[test]
fn testChunksMultipleSpaces() {
    // "abc   def" at width 4; spaces cause wrapping
    let chunks = chunks("abc   def", 4);

    // "def" should be in the last chunk starting at byte 6
    assert_eq!(Some(&chunk("def", 6, 9)), chunks.last());
}

#[test]
fn testChunksAllRespectWidth() {
    let text = "This is a longer text that should be wrapped properly across multiple lines";
    let chunks = chunks(text, 15);

    for (i, chunk) in chunks.iter().enumerate() {
        let visible_width = width(rtrim(&chunk.text));
        assert!(
            visible_width <= 15,
            "Chunk {i} exceeds width (width={visible_width})"
        );
    }

    // First chunk starts at 0, last chunk ends at string length
    assert_eq!(0, chunks[0].start_index);
    assert_eq!(text.len(), chunks[chunks.len() - 1].end_index);
}

#[test]
fn testChunksUtf8() {
    // "café world" at width 6: 'é' is 2 bytes
    let chunks = chunks("café world", 6);

    assert_eq!(2, chunks.len());
    assert_contains("café", &chunks[0].text);
    // "café " is 6 bytes (c=1, a=1, f=1, é=2, space=1)
    assert_eq!(6, chunks[1].start_index);
    assert_eq!(b"world".to_vec(), chunks[1].text);
}

#[rstest]
#[case::word_after_a_leading_space(" aＡ", 2, vec![
    chunk(" ", 0, 1),
    chunk("a", 1, 2),
    chunk("Ａ", 2, 5),
])]
#[case::word_after_a_word_that_fills_the_width("abcd efgＡ", 4, vec![
    chunk("abcd", 0, 4),
    chunk(" ", 4, 5),
    chunk("efg", 5, 8),
    chunk("Ａ", 8, 11),
])]
#[case::word_that_fits_the_width_once_wrapped("a bcＡ", 4, vec![
    chunk("a ", 0, 2),
    chunk("bcＡ", 2, 7),
])]
#[case::character_wider_than_the_width(" Ａ", 1, vec![
    chunk(" ", 0, 1),
    chunk("Ａ", 1, 4),
])]
fn testChunksWrapAtASpaceBeforeAWideCharacter(
    #[case] input: &str,
    #[case] width: i64,
    #[case] expected: Vec<Chunk>,
) {
    assert_eq!(expected, chunks(input, width));
}

#[rstest]
#[case::CJK_after_a_word("This is 中文汉字测试", 12, &["This is 中文", "汉字测试"])]
#[case::word_after_CJK("中文汉字ab", 9, &["中文汉字", "ab"])]
#[case::kana("ひらがなカタカナ", 10, &["ひらがなカ", "タカナ"])]
#[case::CJK_punctuation("中文、汉字。测试", 8, &["中文、汉", "字。测试"])]
fn testCjkTextBreaksBetweenCharacters(
    #[case] input: &str,
    #[case] width: i64,
    #[case] expected: &[&str],
) {
    assert_eq!(lines(expected), wrap(input, width));
    let trimmed: Vec<Vec<u8>> = chunks(input, width)
        .iter()
        .map(|c| rtrim(&c.text).to_vec())
        .collect();
    assert_eq!(lines(expected), trimmed);
}

#[test]
fn testCjkTextKeepsItsStyleAcrossBreaks() {
    assert_eq!(
        lines(&["This is \x1b[31m中文", "\x1b[31m汉字\x1b[39m"]),
        wrap("This is \x1b[31m中文汉字\x1b[39m", 12)
    );
}

#[test]
fn testStyleAtACjkBreakOnlyCoversItsCharacters() {
    assert_eq!(
        lines(&["\x1b[44m中\x1b[49m", "文"]),
        wrap("\x1b[44m中\x1b[49m文", 2)
    );
    assert_eq!(
        lines(&["\x1b[44mab\x1b[49m", "中"]),
        wrap("\x1b[44mab\x1b[49m中", 2)
    );
    assert_eq!(
        lines(&["中", "\x1b[44m文\x1b[49m"]),
        wrap("中\x1b[44m文\x1b[49m", 2)
    );
}

#[test]
fn testStyleAtABreakInALongWordOnlyCoversItsCharacters() {
    assert_eq!(
        lines(&["abc", "\x1b[44mdef\x1b[49m"]),
        wrap("abc\x1b[44mdef\x1b[49m", 3)
    );
    assert_eq!(
        lines(&["\x1b[44mabc\x1b[49m", "def"]),
        wrap("\x1b[44mabc\x1b[49mdef", 3)
    );
}

#[test]
fn testUnderlineAtANewlineOnlyCoversItsCharacters() {
    assert_eq!(
        lines(&[
            "\x1b[4mab\x1b[24m",
            "\x1b[4mcd\x1b[24m",
            "\x1b[4mef\x1b[24m",
            "\x1b[4mgh\x1b[24m"
        ]),
        wrap("\x1b[4mab cd\nef gh\x1b[24m", 2)
    );
}

// --- Tab as word-wrap boundary tests ---

#[test]
fn testWrapAtTabBoundaryAsciiPath() {
    // "Hello\tWorld": tab is 3 columns, so visible width = 5+3+5 = 13
    // At width 10, should wrap at the tab boundary
    assert_eq!(lines(&["Hello", "World"]), wrap("Hello\tWorld", 10));
}

#[test]
fn testWrapAtTabBoundaryWithAnsiCodes() {
    // ANSI-styled text with tab: takes the ANSI-aware code path
    let lines = wrap("\x1b[31mHello\tWorld\x1b[0m", 10);

    assert_eq!(2, lines.len());
    assert_eq!(5, width(&lines[0]));
    assert_eq!(5, width(&lines[1]));
    // ANSI red code should be present on both lines
    assert_contains("\x1b[31m", &lines[0]);
    assert_contains("\x1b[31m", &lines[1]);
}

#[test]
fn testChunksWrapAtTabBoundary() {
    // "Hello\tWorld" at width 9: "Hello\t" is 5+3=8 cols, "World" is 5 cols
    // Total 13 cols, should wrap at the tab boundary
    let chunks = chunks("Hello\tWorld", 9);

    assert_eq!(2, chunks.len());
    assert_contains("Hello", &chunks[0].text);
    assert_eq!(b"World".to_vec(), chunks[1].text);
}

#[test]
fn testTabTreatedAsWhitespaceNotPartOfWord() {
    // "ab\tcd" at width 5: tab is 3 cols, so "ab\t" = 5 cols, "cd" = 2 cols
    assert_eq!(lines(&["ab", "cd"]), wrap("ab\tcd", 5));
}

#[test]
fn testMultipleTabsAsWhitespace() {
    // Consecutive tabs should be grouped as whitespace
    assert_eq!(lines(&["Hello", "World"]), wrap("Hello\t\tWorld", 10));
}

#[test]
fn testBreakingALongWordThatCarriesMalformedUtf8() {
    let word: &[u8] = b"aaaaa\xC3\xCC\x81aaaaaaaaaa";
    let lines = wrap(word, 5);

    assert_eq!(word.to_vec(), lines.concat());

    for line in &lines {
        assert!(width(line) <= 5);
    }
}

#[test]
fn testBreakingAWordOfEmojiSequences() {
    let thumbs = "\u{1F44D}\u{1F3FD}";

    assert_eq!(
        vec![
            format!("{thumbs}{thumbs}").into_bytes(),
            thumbs.as_bytes().to_vec()
        ],
        wrap(thumbs.repeat(3), 4)
    );
}

#[test]
fn testStyleEndingAtWrapIsNotCarriedToNextLine() {
    assert_eq!(
        lines(&["ab \x1b[4mcd\x1b[24m", "ef"]),
        wrap("ab \x1b[4mcd\x1b[24m ef", 5)
    );
    assert_eq!(
        lines(&["ab \x1b[44;4mcd\x1b[24;49m", "ef"]),
        wrap("ab \x1b[44;4mcd\x1b[24;49m ef", 5)
    );
    assert_eq!(
        lines(&["ab \x1b[4mcd\x1b[24m"]),
        wrap("ab \x1b[4mcd\x1b[24m ", 5)
    );
}

#[test]
fn testStrikethroughIsTurnedOffAtLineEndAndOnAgainOnTheNextLine() {
    assert_eq!(
        lines(&["aaaa \x1b[9mstrike\x1b[29m", "\x1b[9mme\x1b[29m next"]),
        wrap("aaaa \x1b[9mstrike me\x1b[29m next", 12)
    );
    assert_eq!(
        lines(&["\x1b[41;9mstrike\x1b[29m\x1b[49m", "\x1b[9;41mme\x1b[0m"]),
        wrap("\x1b[41;9mstrike me\x1b[0m", 6)
    );
}

#[test]
fn testBackgroundIsTurnedOffAtLineEndAndOnAgainOnTheNextLine() {
    assert_eq!(
        lines(&["\x1b[41mred bg\x1b[49m", "\x1b[41mme\x1b[49m"]),
        wrap("\x1b[41mred bg me\x1b[49m", 8)
    );
    assert_eq!(
        lines(&["\x1b[41mab\x1b[49m", "\x1b[41mcd\x1b[49m"]),
        wrap("\x1b[41mab\ncd\x1b[49m", 8)
    );
}

#[test]
fn testInverseIsTurnedOffAtLineEndAndOnAgainOnTheNextLine() {
    assert_eq!(
        lines(&["\x1b[7minverse\x1b[27m", "\x1b[7mme\x1b[27m"]),
        wrap("\x1b[7minverse me\x1b[27m", 8)
    );
}

#[test]
fn testLineBeforeALongWordIsTrimmedBeforeTheLineEndReset() {
    assert_eq!(
        lines(&[
            "aaa\x1b[4m\x1b[24m",
            "\x1b[4mabcdefghi\x1b[24m",
            "\x1b[4mj\x1b[24m"
        ]),
        wrap("aaa\x1b[4m    abcdefghij\x1b[24m", 9)
    );
    assert_eq!(
        lines(&[
            "aaa\x1b[9m\x1b[29m",
            "\x1b[9mabcdefghi\x1b[29m",
            "\x1b[9mj\x1b[29m"
        ]),
        wrap("aaa\x1b[9m    abcdefghij\x1b[29m", 9)
    );
}

#[test]
fn testStyleStartingInWhitespaceAtWrapGoesOnWithNextWord() {
    assert_eq!(
        lines(&["ab\x1b[1m", "\x1b[1mef\x1b[22m"]),
        wrap("ab \x1b[1m ef\x1b[22m", 3)
    );
}

#[test]
fn testLinkThatWrapsIsClosedAndReopenedOnEachLine() {
    assert_eq!(
        lines(&[
            "see \x1b]8;;https://x.org\x07the\x1b]8;;\x07",
            "\x1b]8;;https://x.org\x07link text\x1b]8;;\x07",
            "end",
        ]),
        wrap(
            "see \x1b]8;;https://x.org\x07the link text\x1b]8;;\x07 end",
            10
        )
    );
    assert_eq!(
        lines(&[
            "\x1b]8;;https://x.org\x07\x1b[4mthe link\x1b[24m\x1b]8;;\x07",
            "\x1b[4m\x1b]8;;https://x.org\x07text\x1b[24m\x1b]8;;\x07 end",
        ]),
        wrap(
            "\x1b]8;;https://x.org\x07\x1b[4mthe link text\x1b[24m\x1b]8;;\x07 end",
            10
        )
    );
}

#[test]
fn testLinkEndingAtWrapIsNotReopenedOnNextLine() {
    assert_eq!(
        lines(&["ab \x1b]8;;https://x.org\x07cd\x1b]8;;\x07", "ef"]),
        wrap("ab \x1b]8;;https://x.org\x07cd\x1b]8;;\x07 ef", 5)
    );
    assert_eq!(
        lines(&["ab \x1b]8;;https://x.org\x1b\\cd\x1b]8;;\x1b\\", "ef"]),
        wrap("ab \x1b]8;;https://x.org\x1b\\cd\x1b]8;;\x1b\\ ef", 5)
    );
}

#[test]
fn testColorsWrittenWithColonsContinueOnTheWrappedLines() {
    assert_eq!(
        lines(&["\x1b[38:2::255:0:0maaa", "\x1b[38:2::255:0:0mbbb\x1b[0m"]),
        wrap("\x1b[38:2::255:0:0maaa bbb\x1b[0m", 3)
    );
    assert_eq!(
        lines(&["\x1b[48:5:1maaa\x1b[49m", "\x1b[48:5:1mbbb\x1b[0m"]),
        wrap("\x1b[48:5:1maaa bbb\x1b[0m", 3)
    );
}

#[rstest]
#[case::before_a_long_word(
    "\x1b[31mabc abcdef\x1b[0m",
    &["\x1b[31mabc", "\x1b[31mabc", "\x1b[31mdef\x1b[0m"]
)]
#[case::style_starting_in_the_space(
    "abc\x1b[31m abcdef\x1b[0m",
    &["abc\x1b[31m", "\x1b[31mabc", "\x1b[31mdef\x1b[0m"]
)]
#[case::hyperlink_before_a_long_word(
    "\x1b]8;;https://x.org\x07abc abcdef\x1b]8;;\x07",
    &[
        "\x1b]8;;https://x.org\x07abc\x1b]8;;\x07",
        "\x1b]8;;https://x.org\x07abc\x1b]8;;\x07",
        "\x1b]8;;https://x.org\x07def\x1b]8;;\x07",
    ]
)]
#[case::space_at_the_end("\x1b[31mabc abc ", &["\x1b[31mabc", "\x1b[31mabc"])]
#[case::space_before_a_newline("\x1b[31mabc \nabc", &["\x1b[31mabc", "\x1b[31mabc"])]
fn testStyledTextGetsNoBlankLineAtALineBreak(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(lines(expected), wrap(text, 3));
}
