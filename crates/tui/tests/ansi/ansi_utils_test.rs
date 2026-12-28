//! Upstream: symfony/tui Tests/Ansi/AnsiUtilsTest.php

use php2rs_rustfony_tui::ansi::AnsiUtils;
use php2rs_rustfony_tui::ansi::ansi_utils::{Slice, TAB_WIDTH};
use php2rs_rustfony_tui::ansi::text_wrapper::TextWrapper;
use php2rs_rustfony_tui::style::CursorShape;
use rstest::rstest;

use crate::support::{cat, position};

fn width(s: impl AsRef<[u8]>) -> usize {
    AnsiUtils::visible_width(s.as_ref())
}

fn slice(text: &str, width: usize) -> Slice {
    Slice {
        text: text.as_bytes().to_vec(),
        width,
    }
}

#[rstest]
#[case::simple_word("Hello", 5)]
#[case::two_words("Hello World", 11)]
#[case::empty_string("", 0)]
fn testVisibleWidthSimple(#[case] input: &str, #[case] expected: usize) {
    assert_eq!(expected, width(input));
}

#[test]
fn testVisibleWidthWithAnsiCodes() {
    // Red "Hello" with reset
    assert_eq!(5, width("\x1b[31mHello\x1b[0m"));

    // Bold + colors
    assert_eq!(5, width("\x1b[1;31mHello\x1b[0m"));
}

#[test]
fn testVisibleWidthWithEmoji() {
    // Most emojis are 2 columns wide
    assert_eq!(2, width("😀"));
    assert_eq!(4, width("😀😀"));
}

#[test]
fn testVisibleWidthWithWideChars() {
    // CJK characters are 2 columns wide
    assert_eq!(2, width("日"));
    assert_eq!(4, width("日本"));
}

#[test]
fn testVisibleWidthConsistencyBetweenSlowPathAndGraphemeWidth() {
    for grapheme in ["A", "日", "本", "😀"] {
        assert_eq!(
            AnsiUtils::grapheme_width(grapheme.as_bytes()),
            width(grapheme),
            "Width mismatch for grapheme \"{grapheme}\""
        );
    }
}

#[test]
fn testStripAnsiCodes() {
    assert_eq!(
        b"Hello".to_vec(),
        AnsiUtils::strip_ansi_codes(b"\x1b[31mHello\x1b[0m")
    );
    assert_eq!(b"Hello".to_vec(), AnsiUtils::strip_ansi_codes(b"Hello"));
    assert_eq!(b"".to_vec(), AnsiUtils::strip_ansi_codes(b"\x1b[0m"));
}

#[test]
fn testStripAnsiCodesWithHyperlinks() {
    let hyperlink = b"\x1b]8;;https://example.com\x07Click\x1b]8;;\x07";
    assert_eq!(b"Click".to_vec(), AnsiUtils::strip_ansi_codes(hyperlink));
}

#[rstest]
#[case::csi_sgr("\x1b[31mHello", "\x1b[31m", 5)]
#[case::osc_with_bel("\x1b]8;;url\x07text", "\x1b]8;;url\x07", 9)]
#[case::osc_with_st("\x1b]8;;url\x1b\\text", "\x1b]8;;url\x1b\\", 10)]
#[case::apc_with_bel("\x1b_pi:c\x07rest", "\x1b_pi:c\x07", 7)]
#[case::apc_with_st("\x1b_Ga=T,f=100;AAAA\x1b\\rest", "\x1b_Ga=T,f=100;AAAA\x1b\\", 19)]
#[case::dcs_with_st("\x1bPq;data\x1b\\rest", "\x1bPq;data\x1b\\", 10)]
#[case::dcs_with_bel("\x1bPdata\x07rest", "\x1bPdata\x07", 7)]
#[case::pm_with_st("\x1b^message\x1b\\rest", "\x1b^message\x1b\\", 11)]
#[case::pm_with_bel("\x1b^message\x07rest", "\x1b^message\x07", 10)]
#[case::sos_with_st("\x1bXstring\x1b\\rest", "\x1bXstring\x1b\\", 10)]
#[case::cursor_up("\x1b[5A", "\x1b[5A", 4)]
#[case::cursor_down("\x1b[3B", "\x1b[3B", 4)]
#[case::cursor_forward("\x1b[2C", "\x1b[2C", 4)]
#[case::cursor_back("\x1b[1D", "\x1b[1D", 4)]
#[case::fe_ind("\x1bDrest", "\x1bD", 2)]
#[case::fe_ri("\x1bMrest", "\x1bM", 2)]
#[case::fe_nel("\x1bErest", "\x1bE", 2)]
#[case::fe_hts("\x1bHrest", "\x1bH", 2)]
#[case::fe_ss2("\x1bNrest", "\x1bN", 2)]
#[case::fe_ss3("\x1bOrest", "\x1bO", 2)]
#[case::fp_decsc("\x1b7rest", "\x1b7", 2)]
#[case::fp_decrc("\x1b8rest", "\x1b8", 2)]
#[case::fs_ris("\x1bcrest", "\x1bc", 2)]
#[case::nf_g0_us_ascii("\x1b(Brest", "\x1b(B", 3)]
#[case::nf_g0_dec_graphics("\x1b(0rest", "\x1b(0", 3)]
#[case::nf_g1_charset("\x1b)Brest", "\x1b)B", 3)]
#[case::nf_7_bit_c1_mode("\x1b Frest", "\x1b F", 3)]
fn testExtractAnsiCode(
    #[case] input: &str,
    #[case] expected_code: &str,
    #[case] expected_length: usize,
) {
    let result = AnsiUtils::extract_ansi_code(input.as_bytes(), 0).unwrap();

    assert_eq!(expected_code.as_bytes(), result.code);
    assert_eq!(expected_length, result.length);
}

#[rstest]
#[case::non_escape("Hello")]
#[case::osc_unterminated("\x1b]8;;url")]
#[case::apc_unterminated("\x1b_data")]
#[case::dcs_unterminated("\x1bPdata")]
#[case::nf_unterminated("\x1b(")]
#[case::lone_esc("\x1b")]
#[case::esc_control("\x1b\x01")]
fn testExtractAnsiCodeReturnsNull(#[case] input: &str) {
    assert!(AnsiUtils::extract_ansi_code(input.as_bytes(), 0).is_none());
}

#[test]
fn testTruncateToWidthNoTruncation() {
    assert_eq!(
        b"Hello".to_vec(),
        AnsiUtils::truncate_to_width(b"Hello", 10, b"...", false)
    );
    assert_eq!(
        b"Hello".to_vec(),
        AnsiUtils::truncate_to_width(b"Hello", 5, b"...", false)
    );
}

#[test]
fn testTruncateToWidthWithTruncation() {
    let result = AnsiUtils::truncate_to_width(b"Hello World", 8, b"...", false);
    assert_eq!(8, width(&result));
    assert!(result.ends_with(b"..."));
}

#[test]
fn testTruncateToWidthPreservesAnsi() {
    let styled = b"\x1b[31mHello World\x1b[0m";
    let result = AnsiUtils::truncate_to_width(styled, 8, b"...", false);

    // Should contain the red escape code
    assert!(position(&result, "\x1b[31m").is_some());
    // And be truncated
    assert_eq!(8, width(&result));
}

#[test]
fn testTruncateToWidthWithPadding() {
    let result = AnsiUtils::truncate_to_width(b"Hi", 10, b"...", true);
    assert_eq!(10, width(&result));
}

#[rstest]
#[case::unicode_ellipsis("…", 1, "…", 1)]
#[case::emoji_ellipsis("😀", 2, "😀", 2)]
#[case::emoji_ellipsis_too_wide("😀", 1, "", 0)]
fn testTruncateToWidthDoesNotSplitUnicodeEllipsis(
    #[case] ellipsis: &str,
    #[case] max_width: i64,
    #[case] expected_text: &str,
    #[case] expected_width: usize,
) {
    let result = AnsiUtils::truncate_to_width(b"Hello", max_width, ellipsis.as_bytes(), false);

    assert!(std::str::from_utf8(&result).is_ok());
    assert_eq!(expected_width, width(&result));
    assert_eq!(
        expected_text.as_bytes(),
        AnsiUtils::strip_ansi_codes(&result)
    );
}

#[test]
fn testSliceByColumn() {
    assert_eq!(
        b"llo".to_vec(),
        AnsiUtils::slice_by_column(b"Hello", 2, 3, false)
    );
    assert_eq!(
        b"He".to_vec(),
        AnsiUtils::slice_by_column(b"Hello", 0, 2, false)
    );
}

#[test]
fn testSliceByColumnWithAnsi() {
    let styled = b"\x1b[31mHello\x1b[0m";
    let result = AnsiUtils::slice_by_column(styled, 0, 3, false);

    // Should keep the first three columns with their ANSI codes
    assert_eq!(3, width(&result));
}

#[test]
fn testSliceByColumnPreservesCodeOrderWhenAColorChangeLandsOnStartColumn() {
    let line = b"\x1b[31mA\x1b[34mABB\x1b[0m";

    let result = AnsiUtils::slice_by_column(line, 1, 1, false);

    let red_pos = position(&result, "\x1b[31m").unwrap();
    let blue_pos = position(&result, "\x1b[34m").unwrap();

    assert!(
        red_pos < blue_pos,
        "The pending (earlier) color code must appear before the in-range (later) one, so blue is the last -- and therefore active -- code."
    );
    assert_eq!(b"A".to_vec(), AnsiUtils::strip_ansi_codes(&result));
}

#[rstest]
#[case::space(" ", true)]
#[case::tab("\t", true)]
#[case::newline("\n", true)]
#[case::ideographic_space("\u{3000}", true)]
#[case::no_break_space("\u{00A0}", true)]
#[case::letter("a", false)]
fn testIsWhitespace(#[case] char: &str, #[case] expected: bool) {
    assert_eq!(expected, AnsiUtils::is_whitespace(char.as_bytes()));
}

#[rstest]
#[case::period(".", true)]
#[case::comma(",", true)]
#[case::exclamation("!", true)]
#[case::letter("a", false)]
#[case::space(" ", false)]
#[case::ideographic_comma("，", true)]
#[case::ideographic_full_stop("。", true)]
#[case::corner_bracket("「", true)]
#[case::inverted_question_mark("¿", true)]
#[case::underscore("_", false)]
#[case::fullwidth_low_line("＿", false)]
#[case::cjk_ideograph("世", false)]
#[case::emoji("😀", false)]
fn testIsPunctuation(#[case] char: &str, #[case] expected: bool) {
    assert_eq!(expected, AnsiUtils::is_punctuation(char.as_bytes()));
}

#[rstest]
#[case::cursor_up("\x1b[5A", 0)]
#[case::cursor_down("\x1b[3B", 0)]
#[case::cursor_forward("\x1b[2C", 0)]
#[case::cursor_back("\x1b[1D", 0)]
#[case::cursor_up_text("\x1b[5AHello", 5)]
#[case::text_cursor_down("Hello\x1b[3B", 5)]
fn testVisibleWidthWithCursorMovement(#[case] input: &str, #[case] expected: usize) {
    assert_eq!(expected, width(input));
}

#[rstest]
#[case::cursor_up_only("\x1b[5A", "")]
#[case::cursor_up_text("\x1b[5AHello", "Hello")]
#[case::text_cursor_down("Hello\x1b[3B", "Hello")]
fn testStripAnsiCodesWithCursorMovement(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(
        expected.as_bytes(),
        AnsiUtils::strip_ansi_codes(input.as_bytes())
    );
}

#[test]
fn testVisibleWidthWithKittyImageAndCursorUp() {
    // Simulates Kitty converter output: cursor-up + Kitty graphics protocol
    let move_up = "\x1b[5A";
    let kitty_payload = "\x1b_Ga=T,f=100,q=2,c=80,r=6,i=12345,m=0;AAAA\x1b\\";
    assert_eq!(0, width(format!("{move_up}{kitty_payload}")));
}

#[test]
fn testContainsImage() {
    assert!(!AnsiUtils::contains_image(b"Hello"));
    assert!(AnsiUtils::contains_image(b"\x1b_Gdata\x1b\\"));
    assert!(AnsiUtils::contains_image(
        b"\x1b]1337;File=inline=1:data\x07"
    ));
}

#[test]
fn testStripAnsiCodesWithMixedSequenceTypes() {
    // SGR + OSC hyperlink + APC cursor marker all in one string
    let s = b"\x1b[1;31m\x1b]8;;https://example.com\x07Click\x1b]8;;\x07\x1b[0m\x1b_pi:c\x07";
    assert_eq!(b"Click".to_vec(), AnsiUtils::strip_ansi_codes(s));
}

#[test]
fn testStripAnsiCodesWithOnlyEscapeSequences() {
    // String with only ANSI sequences, no visible text
    let s = b"\x1b[31m\x1b]8;;url\x07\x1b]8;;\x07\x1b[0m\x1b_marker\x07";
    assert_eq!(b"".to_vec(), AnsiUtils::strip_ansi_codes(s));
}

#[test]
fn testVisibleWidthWithMixedAnsiAndUnicode() {
    // CJK text with SGR, hyperlink, and APC sequences: forces slow path
    let s = "\x1b[1;31m\x1b]8;;https://example.com\x07日本\x1b]8;;\x07\x1b[0m\x1b_pi:c\x07";
    assert_eq!(4, width(s));
}

#[test]
fn testVisibleWidthWithOnlyAnsiSequences() {
    // Only escape sequences, no visible content: slow path returns 0
    let s = "\x1b[31m\x1b]8;;url\x07\x1b]8;;\x07\x1b[0m\x1b_data\x07";
    assert_eq!(0, width(s));
}

#[rstest]
#[case::dcs("Hello\x1bPq;sixeldata\x1b\\World", "HelloWorld")]
#[case::pm("Hello\x1b^private\x1b\\World", "HelloWorld")]
#[case::sos("Hello\x1bXstring\x1b\\World", "HelloWorld")]
#[case::fe_ind_ri("\x1bDHello\x1bM", "Hello")]
#[case::fe_ris("\x1bcHello", "Hello")]
#[case::fp_decsc_decrc("\x1b7Hello\x1b8", "Hello")]
#[case::nf_g0_charset("\x1b(0Hello\x1b(B", "Hello")]
#[case::all_ecma_48_types(
    "\x1b[31m\x1b]8;;url\x07\x1b_pi:c\x07\x1bPdata\x1b\\\x1b^private\x1b\\\x1bXstring\x1b\\\x1bD\x1b7\x1b(BHello\x1b[0m",
    "Hello"
)]
fn testStripAnsiCodesWithSequenceTypes(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(
        expected.as_bytes(),
        AnsiUtils::strip_ansi_codes(input.as_bytes())
    );
}

#[rstest]
#[case::dcs("\x1bPq;sixeldata\x1b\\Hello", 5)]
#[case::fe_ind_only("\x1bD", 0)]
#[case::fe_ri_only("\x1bM", 0)]
#[case::fe_ind_ri_wrapping_text("\x1bDHello\x1bM", 5)]
#[case::fp_decsc_decrc("\x1b7Hello\x1b8", 5)]
#[case::nf_g0_charset("\x1b(0Hello\x1b(B", 5)]
#[case::all_ecma_48_types(
    "\x1b[31m\x1b]8;;url\x07\x1b_pi:c\x07\x1bPdata\x1b\\\x1b^pm\x1b\\\x1bXsos\x1b\\\x1bD\x1b7\x1b(BHello\x1b[0m",
    5
)]
fn testVisibleWidthWithSequenceTypes(#[case] input: &str, #[case] expected: usize) {
    assert_eq!(expected, width(input));
}

#[test]
fn testSliceByColumnWithDcsAndFeTwoByteSequences() {
    // DCS + Fe sequences should be skipped as zero-width in sliceByColumn
    let s = b"\x1b7\x1bPdata\x1b\\Hello\x1bM";
    let result = AnsiUtils::slice_by_column(s, 0, 3, false);
    assert_eq!(3, width(&result));
}

#[rstest]
#[case::gerard_7_bytes_6_columns("Gérard", 6)]
#[case::cafe_5_bytes_4_columns("Café", 4)]
#[case::naivete_8_bytes_7_columns("Naïveté", 7)]
#[case::muller_7_bytes_6_columns("Müller", 6)]
fn testVisibleWidthWithAccentedCharacters(#[case] text: &str, #[case] expected_width: usize) {
    assert_eq!(expected_width, width(text));
}

#[test]
fn testVisibleWidthConsistencyWithAccentedCharacters() {
    let text = "Gérard";
    let widths: Vec<usize> = (0..10).map(|_| width(text)).collect();

    let mut unique = widths.clone();
    unique.dedup();
    assert_eq!(
        1,
        unique.len(),
        "visibleWidth() should return consistent results"
    );
    assert_eq!(6, widths[0]);
}

#[test]
fn testVisibleWidthFooterScenario() {
    // Typical footer right-side text with accented agent name
    let right_text = "/Users/fabien/Code/test • Gérard";
    assert_eq!(32, width(right_text));

    // With branch name (also common in footer)
    let right_with_branch = "/Users/fabien/Code/test (main) • Gérard";
    assert_eq!(39, width(right_with_branch));
}

#[test]
fn testVisibleWidthFooterScenarioWithAnsiStyling() {
    let pwd = "/Users/fabien/Code/test";
    let agent_name = "Gérard";
    let right_plain = format!("{pwd} • {agent_name}");

    // Simulate footer styling: muted for pwd, colored for agent name
    let muted = "\x1b[90m";
    let agent_color = "\x1b[38;5;33m";
    let reset = "\x1b[0m";
    let right_styled = format!("{muted}{pwd} • {reset}{agent_color}{agent_name}{reset}");

    let plain_width = width(&right_plain);
    let styled_width = width(&right_styled);

    assert_eq!(
        plain_width, styled_width,
        "Styled and plain text should have same visible width"
    );
    assert_eq!(32, plain_width);
}

#[rstest]
#[case::simple_accented_text("Hello Gérard, welcome!", 15, "...", "...")]
#[case::accented_agent_name("Gérard is testing truncation", 10, "…", "…")]
#[case::long_path_with_accent("/Users/fabien/Code/Gérard/project", 25, "...", "...")]
fn testTruncateToWidthWithAccentedCharacters(
    #[case] text: &str,
    #[case] max_width: i64,
    #[case] ellipsis: &str,
    #[case] expected_suffix: &str,
) {
    let result =
        AnsiUtils::truncate_to_width(text.as_bytes(), max_width, ellipsis.as_bytes(), false);
    let result_width = width(&result);

    // Result should fit within max width
    assert!(i64::try_from(result_width).unwrap() <= max_width);
    // Should end with the specified ellipsis
    assert!(result.ends_with(expected_suffix.as_bytes()));
}

#[rstest]
#[case::gerard_slice_first_3_cols("Gérard", 0, 3, 3)]
#[case::gerard_slice_from_col_2("Gérard", 2, 4, 4)]
#[case::cafe_full("Café", 0, 10, 4)]
fn testSliceByColumnWithAccentedCharacters(
    #[case] text: &str,
    #[case] start_col: i64,
    #[case] length: i64,
    #[case] expected_width: usize,
) {
    let result = AnsiUtils::slice_by_column(text.as_bytes(), start_col, length, false);
    assert_eq!(expected_width, width(&result));
}

#[test]
fn testVisibleWidthMixedAsciiAndAccented() {
    let text = "Hello Gérard from Café";
    // "Hello " (6) + "Gérard" (6) + " from " (6) + "Café" (4) = 22
    assert_eq!(22, width(text));
}

#[test]
fn testVisibleWidthCountsACombiningMarkWithItsBaseCharacter() {
    assert_eq!(1, width("e\u{0301}"));
    assert_eq!(4, width("cafe\u{0301}"));
    assert_eq!(2, width("a\u{0301}\u{0308}b"));
    assert_eq!(4, width("cafe\u{0301}\x1b[0m"));
}

#[test]
fn testSliceByColumnGivesTabsTheSameWidthAsVisibleWidth() {
    assert_eq!(
        b"a".to_vec(),
        AnsiUtils::slice_by_column(b"a\tb", 0, 2, false)
    );
    assert_eq!(
        b"a\t".to_vec(),
        AnsiUtils::slice_by_column(b"a\tb", 0, 4, false)
    );
    assert_eq!(
        b"a\tb".to_vec(),
        AnsiUtils::slice_by_column(b"a\tb", 0, 5, false)
    );
}

#[test]
fn testTruncateToWidthNeverExceedsTheWidthWithTabs() {
    assert_eq!(
        3,
        width(AnsiUtils::truncate_to_width(b"\t\t\t", 3, b"", false))
    );
    assert_eq!(
        4,
        width(AnsiUtils::truncate_to_width(b"a\tb\tc", 4, b"", false))
    );
    // A tab is never split, so the result stops below the limit here.
    assert_eq!(
        4,
        width(AnsiUtils::truncate_to_width(b"\tx\t\t", 6, b"", false))
    );
}

#[test]
fn testSlicingCountsACombiningMarkAsNoColumn() {
    // A decomposed "é" (e + U+0301) is one column; the escape after it
    // ends the segment, so the segment fits and takes the fast path.
    let line = "cafe\u{0301}\x1b[1m latte\x1b[0m".as_bytes();

    assert_eq!(
        "cafe\u{0301}\x1b[1m la".as_bytes(),
        AnsiUtils::slice_by_column(line, 0, 7, false)
    );
    assert_eq!(
        slice("cafe\u{0301}\x1b[1m la", 7),
        AnsiUtils::slice_with_width(line, 0, 7, false)
    );
    assert_eq!(7, width(AnsiUtils::truncate_to_width(line, 7, b"", false)));

    // A zero-width joiner takes no column either.
    assert_eq!(
        "ab\u{200D}cd\x1b[1m e".as_bytes(),
        AnsiUtils::slice_by_column("ab\u{200D}cd\x1b[1m ef\x1b[0m".as_bytes(), 0, 6, false)
    );
}

#[test]
fn testSliceByColumnStopsAtAWideCharacterInsteadOfTakingLaterColumns() {
    let line = "\x1b[31m東京\x1b[0m OK".as_bytes();

    let s = |length| String::from_utf8(AnsiUtils::slice_by_column(line, 0, length, false)).unwrap();
    assert_eq!("\x1b[31m", s(1));
    assert_eq!("\x1b[31m東", s(2));
    assert_eq!("\x1b[31m東", s(3));
    assert_eq!("\x1b[31m東京", s(4));
    assert_eq!("\x1b[31m東京\x1b[0m ", s(5));
    assert_eq!("\x1b[31m東京\x1b[0m O", s(6));
}

#[test]
fn testTruncateToWidthDoesNotPullInCharactersPastAWideCharacter() {
    assert_eq!(
        "\x1b[31m東\x1b[0m…".as_bytes(),
        AnsiUtils::truncate_to_width(
            "\x1b[31m東京\x1b[0m OK".as_bytes(),
            4,
            "…".as_bytes(),
            false
        )
    );
}

#[test]
fn testVisibleWidthOfAJoinedSequenceMatchesItsGraphemeWidth() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

    assert_eq!(AnsiUtils::grapheme_width(family.as_bytes()), width(family));
}

#[test]
fn testVisibleWidthIsAdditiveOverGraphemes() {
    let line = "a\u{1F44B}b\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}c";

    let sum: usize = symfony_string::intl::str_split(line)
        .into_iter()
        .map(width)
        .sum();

    assert_eq!(sum, width(line));
}

#[test]
fn testWrappedChunksNeverExceedTheRequestedWidth() {
    let line = "a\u{1F44B}b\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}c";

    for chunk in TextWrapper::wrap_text_with_ansi(line.as_bytes(), 8) {
        assert!(width(&chunk) <= 8);
    }
}

#[rstest]
#[case::zwj_sequence("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}")]
#[case::zwj_sequence_with_a_text_default_base("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}")]
#[case::zwj_sequence_ending_with_a_variation_selector("\u{1F3F4}\u{200D}\u{2620}\u{FE0F}")]
#[case::modifier_sequence("\u{1F44D}\u{1F3FD}")]
#[case::modifier_sequence_with_a_text_default_base("\u{261D}\u{1F3FD}")]
#[case::modifier_sequence_with_a_presentation_selector("\u{261D}\u{FE0F}\u{1F3FD}")]
#[case::modifier_and_zwj_sequence("\u{1F469}\u{1F3FD}\u{200D}\u{1F4BB}")]
#[case::tag_sequence("\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}")]
fn testGraphemeWidthOfAnEmojiSequenceIsTwoColumns(#[case] grapheme: &str) {
    assert_eq!(2, AnsiUtils::grapheme_width(grapheme.as_bytes()));
}

#[rstest]
#[case::zwj_sequence("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}")]
#[case::zwj_sequence_with_a_text_default_base("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}")]
#[case::zwj_sequence_ending_with_a_variation_selector("\u{1F3F4}\u{200D}\u{2620}\u{FE0F}")]
#[case::modifier_sequence("\u{1F44D}\u{1F3FD}")]
#[case::modifier_sequence_with_a_text_default_base("\u{261D}\u{1F3FD}")]
#[case::modifier_sequence_with_a_presentation_selector("\u{261D}\u{FE0F}\u{1F3FD}")]
#[case::modifier_and_zwj_sequence("\u{1F469}\u{1F3FD}\u{200D}\u{1F4BB}")]
#[case::tag_sequence("\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}")]
fn testVisibleWidthOfAnEmojiSequenceIsTwoColumns(#[case] grapheme: &str) {
    assert_eq!(2, width(grapheme));
    assert_eq!(6, width(format!("a \x1b[1m{grapheme}\x1b[0m b")));
}

#[rstest]
#[case::keycap(2, "1\u{FE0F}\u{20E3}")]
#[case::emoji_presentation_selector(2, "\u{2764}\u{FE0F}")]
#[case::text_presentation_selector(1, "\u{263A}\u{FE0E}")]
#[case::combining_mark(1, "e\u{0301}")]
#[case::conjunct(2, "\u{0915}\u{094D}\u{0937}")]
#[case::hangul_jamo(2, "\u{1100}\u{1161}\u{11A8}")]
#[case::modifier_after_a_letter(3, "a\u{1F3FD}")]
#[case::symbol_with_a_trailing_joiner(1, "\u{26A0}\u{200D}")]
#[case::joiner_before_a_combining_mark(1, "e\u{200D}\u{0301}")]
#[case::kitty_placeholder(1, "\u{10EEEE}\u{0305}\u{030D}")]
fn testGraphemeWidthOfOtherClusters(#[case] expected: usize, #[case] grapheme: &str) {
    assert_eq!(expected, AnsiUtils::grapheme_width(grapheme.as_bytes()));
}

#[test]
fn testVisibleWidthOfConjoiningJamoMatchesItsGraphemeWidth() {
    let syllable = "\u{1100}\u{1161}\u{11A8}";

    assert_eq!(2, width(syllable));
    for line in TextWrapper::wrap_text_with_ansi(syllable.repeat(3).as_bytes(), 4) {
        assert!(width(&line) <= 4);
    }
}

#[test]
fn testSlicingMeasuresAnEmojiSequenceAsTwoColumns() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

    assert_eq!(
        format!("{family}x").as_bytes(),
        AnsiUtils::slice_by_column(format!("{family}xyz").as_bytes(), 0, 3, false)
    );
    assert_eq!(
        slice(family, 2),
        AnsiUtils::slice_with_width(format!("a{family}bc").as_bytes(), 1, 2, false)
    );

    let line = "\u{1F44D}\u{1F3FD}\x1b[1m ab\x1b[0m".as_bytes();

    assert_eq!(
        "\u{1F44D}\u{1F3FD}\x1b[1m a".as_bytes(),
        AnsiUtils::slice_by_column(line, 0, 4, false)
    );
    assert_eq!(
        slice("\u{1F44D}\u{1F3FD}\x1b[1m a", 4),
        AnsiUtils::slice_with_width(line, 0, 4, false)
    );
}

#[rstest]
#[case::left_to_right_isolate(0, "\u{2066}")]
#[case::right_to_left_isolate(0, "\u{2067}")]
#[case::first_strong_isolate(0, "\u{2068}")]
#[case::pop_directional_isolate(0, "\u{2069}")]
#[case::byte_order_mark(0, "\u{FEFF}")]
#[case::zero_width_space(0, "\u{200B}")]
#[case::arabic_letter_mark(0, "\u{061C}")]
#[case::lone_combining_mark(0, "\u{0301}")]
#[case::lone_combining_mark_in_a_wide_block(0, "\u{302A}")]
#[case::soft_hyphen(1, "\u{00AD}")]
#[case::accented_letter(1, "\u{00E9}")]
#[case::wide_character(2, "\u{6771}")]
#[case::emoji(2, "\u{1F600}")]
#[case::watch(2, "\u{231A}")]
#[case::newer_wide_character(2, "\u{1FA8B}")]
#[case::newer_combining_mark(0, "\u{1E4EC}")]
#[case::unassigned_format_character(0, "\u{2065}")]
#[case::unassigned_interlinear_annotation_character(0, "\u{FFF0}")]
#[case::line_separator(0, "\u{2028}")]
#[case::paragraph_separator(0, "\u{2029}")]
fn testGraphemeWidthOfASingleCodePoint(#[case] expected: usize, #[case] grapheme: &str) {
    assert_eq!(expected, AnsiUtils::grapheme_width(grapheme.as_bytes()));
}

#[rstest]
#[case::left_to_right_isolate(0, "\u{2066}")]
#[case::right_to_left_isolate(0, "\u{2067}")]
#[case::first_strong_isolate(0, "\u{2068}")]
#[case::pop_directional_isolate(0, "\u{2069}")]
#[case::byte_order_mark(0, "\u{FEFF}")]
#[case::zero_width_space(0, "\u{200B}")]
#[case::arabic_letter_mark(0, "\u{061C}")]
#[case::lone_combining_mark(0, "\u{0301}")]
#[case::lone_combining_mark_in_a_wide_block(0, "\u{302A}")]
#[case::soft_hyphen(1, "\u{00AD}")]
#[case::accented_letter(1, "\u{00E9}")]
#[case::wide_character(2, "\u{6771}")]
#[case::emoji(2, "\u{1F600}")]
#[case::watch(2, "\u{231A}")]
#[case::newer_wide_character(2, "\u{1FA8B}")]
#[case::newer_combining_mark(0, "\u{1E4EC}")]
#[case::unassigned_format_character(0, "\u{2065}")]
#[case::unassigned_interlinear_annotation_character(0, "\u{FFF0}")]
#[case::line_separator(0, "\u{2028}")]
#[case::paragraph_separator(0, "\u{2029}")]
fn testVisibleWidthOfASingleCodePoint(#[case] expected: usize, #[case] grapheme: &str) {
    assert_eq!(expected, width(grapheme));
    assert_eq!(4 + expected, width(format!("a \x1b[1m{grapheme}\x1b[0m b")));
}

#[test]
fn testWidthOfANewerWideCharacterDoesNotChangeWithACombiningMark() {
    for grapheme in ["\u{1FA8B}", "\u{1FA8B}\u{0301}"] {
        assert_eq!(2, AnsiUtils::grapheme_width(grapheme.as_bytes()));
        assert_eq!(2, width(grapheme));
        assert_eq!(
            slice(&format!("{grapheme}b"), 3),
            AnsiUtils::slice_with_width(format!("a{grapheme}bc").as_bytes(), 1, 3, true)
        );
    }
}

#[test]
fn testVisibleWidthGivesNoColumnToFormatCharacters() {
    assert_eq!(3, width("a\u{2067}b\u{2069}c"));
    assert_eq!(11, width("\u{2068}Alice\u{2069} wrote"));
    assert_eq!(4, width("\u{2068}\x1b[1m東京\x1b[0m\u{2069}"));
    assert_eq!(3, width("\u{FEFF}abc"));
    assert_eq!(2, width("a\u{200B}b"));
    assert_eq!(1, width("\u{0301}a"));
}

#[test]
fn testSlicingGivesNoColumnToFormatCharacters() {
    let line = "\u{2068}Alice\u{2069} wrote".as_bytes();

    assert_eq!(
        "\u{2068}Alice\u{2069} ".as_bytes(),
        AnsiUtils::slice_by_column(line, 0, 6, false)
    );
    assert_eq!(
        slice("\u{2069} wr", 3),
        AnsiUtils::slice_with_width(line, 5, 3, false)
    );
    assert_eq!(
        "\u{2068}Alice\u{2069}\x1b[0m…".as_bytes(),
        AnsiUtils::truncate_to_width(line, 6, "…".as_bytes(), false)
    );
}

#[test]
fn testSlicingGivesNoColumnToACombiningMarkSplitFromItsBase() {
    let line = "e\x1b[1m\u{0301}\x1b[0mx".as_bytes();

    assert_eq!(
        line,
        AnsiUtils::slice_by_column(line, 0, i64::try_from(width(line)).unwrap(), false)
    );
    assert_eq!(
        slice("\x1b[1m\u{0301}\x1b[0mx", 1),
        AnsiUtils::slice_with_width(line, 1, 1, false)
    );
}

fn wrap(text: &str, width: i64) -> Vec<String> {
    TextWrapper::wrap_text_with_ansi(text.as_bytes(), width)
        .into_iter()
        .map(|l| String::from_utf8(l).unwrap())
        .collect()
}

#[test]
fn testWrappingGivesNoColumnToFormatCharacters() {
    assert_eq!(
        vec!["\u{2068}Alice\u{2069} \u{2068}Bob\u{2069}"],
        wrap("\u{2068}Alice\u{2069} \u{2068}Bob\u{2069}", 9)
    );
    assert_eq!(
        vec!["\u{2068}Alice\u{2069}", "\u{2068}Bob\u{2069}"],
        wrap("\u{2068}Alice\u{2069} \u{2068}Bob\u{2069}", 5)
    );
    assert_eq!(
        vec!["ab\u{200B}c", "d\u{200B}ef"],
        wrap("ab\u{200B}cd\u{200B}ef", 3)
    );
    assert_eq!(
        vec!["abcde\u{0301}".as_bytes().to_vec(), b"fgh".to_vec()],
        TextWrapper::wrap_text_with_ansi("abcde\x1b[1m\u{0301}\x1b[0mfgh".as_bytes(), 5)
            .iter()
            .map(|l| AnsiUtils::strip_ansi_codes(l))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testGraphemeWidthOfMalformedUtf8() {
    assert_eq!(
        1,
        AnsiUtils::grapheme_width(&cat(&[b"\xC3", "\u{0301}".as_bytes()]))
    );
}

#[test]
fn testGraphemeWidthCountsAColumnPerInvalidSequence() {
    assert_eq!(2, AnsiUtils::grapheme_width(b"\xC3\xC3"));
}

#[rstest]
// "crème café" in ISO-8859-1
#[case::ending_with_an_invalid_byte(b"cr\xE8me caf\xE9".to_vec(), 10)]
#[case::followed_by_spaces(b"cr\xE8me caf\xE9   ".to_vec(), 13)]
#[case::with_ansi_codes(b"\x1b[90mcr\xE8me caf\xE9\x1b[0m".to_vec(), 10)]
#[case::truncated_sequence(b"a\xF0\x9F\x98".to_vec(), 2)]
#[case::with_a_wide_character(cat(&[b"\xE9", "\u{65E5}".as_bytes()]), 3)]
fn testVisibleWidthCountsAColumnPerInvalidSequence(#[case] text: Vec<u8>, #[case] expected: usize) {
    assert_eq!(expected, width(text));
}

#[test]
fn testSliceByColumnKeepsSlicingMalformedUtf8() {
    let line = cat(&[b"ab\xC3", "\u{0301}".as_bytes(), b"cdef"]);

    assert_eq!(
        b"ab".to_vec(),
        AnsiUtils::slice_by_column(&line, 0, 2, false)
    );
    assert_eq!(
        b"cdef".to_vec(),
        AnsiUtils::slice_by_column(&line, 3, 4, false)
    );
    assert!(width(AnsiUtils::slice_by_column(&line, 0, 4, false)) <= 4);
}

#[test]
fn testTruncateToWidthKeepsTruncatingMalformedUtf8() {
    let truncated = AnsiUtils::truncate_to_width(
        &cat(&[b"ab\xC3", "\u{0301}".as_bytes(), b"cdefghij"]),
        6,
        b"...",
        false,
    );

    assert!(truncated.starts_with(&cat(&[b"ab\xC3", "\u{0301}".as_bytes()])));
    assert!(truncated.ends_with(b"..."));
    assert!(width(&truncated) <= 6);
}

#[rstest]
#[case::bel_terminator(
    "\x1b]8;;https://example.com\x07click here please\x1b]8;;\x07",
    "\x1b]8;;https://example.com\x07click h\x1b]8;;\x07\x1b[0m..."
)]
#[case::st_terminator(
    "\x1b]8;;https://example.com\x1b\\click here please\x1b]8;;\x1b\\",
    "\x1b]8;;https://example.com\x1b\\click h\x1b]8;;\x1b\\\x1b[0m..."
)]
#[case::link_already_closed(
    "\x1b]8;;https://example.com\x07ab\x1b]8;;\x07 then more",
    "\x1b]8;;https://example.com\x07ab\x1b]8;;\x07 then\x1b[0m..."
)]
fn testTruncateClosesTheHyperlinkItCuts(#[case] text: &str, #[case] expected: &str) {
    assert_eq!(
        expected.as_bytes(),
        AnsiUtils::truncate_to_width(text.as_bytes(), 10, b"...", false)
    );
}

#[test]
fn testMeasuringAndTruncatingKeepGraphemesWholeAcrossChunks() {
    // 5 columns per unit: a with two combining marks, a family emoji, an ideograph
    let unit = "a\u{301}\u{302}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}中";
    let text = unit.repeat(2000);

    assert_eq!(10000, width(&text));
    // The last ideograph does not fit in the last column
    assert_eq!(
        format!(
            "{}a\u{301}\u{302}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}\x1b[0m",
            unit.repeat(1999)
        )
        .as_bytes(),
        AnsiUtils::truncate_to_width(text.as_bytes(), 9999, b"", false)
    );
}

#[test]
fn testMeasuringAndTruncatingKeepZwjSequencesWholeAcrossChunks() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

    // Each iteration moves the end of the first 8192 bytes one byte further into the sequence
    for i in 0..family.len() {
        let text = format!("{}{family}yz", "x".repeat(8192 - i));

        assert_eq!(8196 - i, width(&text));
        assert_eq!(
            format!("{}{family}y\x1b[0m", "x".repeat(8192 - i)).as_bytes(),
            AnsiUtils::truncate_to_width(
                text.as_bytes(),
                i64::try_from(8195 - i).unwrap(),
                b"",
                false
            )
        );
    }
}

#[rstest]
#[case::plain_ascii(b"hello world")]
#[case::empty_string(b"")]
#[case::csi_colors(b"\x1b[1;31mred\x1b[0m plain")]
#[case::wide_characters("日本語テキスト".as_bytes())]
#[case::mixed_widths("a\x1b[42m日b本\x1b[49mc".as_bytes())]
#[case::combining_mark("e\u{301}cole".as_bytes())]
#[case::osc_8_hyperlink(b"\x1b]8;;https://symfony.com\x07link\x1b]8;;\x07 after")]
#[case::apc_cursor_marker(&cat(&[&AnsiUtils::cursor_marker(CursorShape::Block), b"ab"]))]
#[case::tab(b"a\tb")]
#[case::emoji("😀x".as_bytes())]
#[case::trailing_escape(b"ab\x1b[0m")]
#[case::lone_trailing_esc_byte(b"ab\x1b")]
#[case::charset_designation(b"\x1b(Bab")]
fn testWalkCellsRebuildsTheLine(#[case] line: &[u8]) {
    let rebuilt: Vec<u8> = AnsiUtils::walk_cells(line)
        .flat_map(|token| token.text.to_vec())
        .collect();

    assert_eq!(line, rebuilt);
}

/// `iterator_to_array(AnsiUtils::walkCells($line), false)`, as tuples of
/// the text, the column, the width and the background.
fn cells(line: &str) -> Vec<(String, i64, i64, bool)> {
    AnsiUtils::walk_cells(line.as_bytes())
        .map(|cell| {
            (
                String::from_utf8(cell.text.to_vec()).unwrap(),
                cell.col,
                cell.width,
                cell.bg,
            )
        })
        .collect()
}

#[test]
fn testWalkCellsReportsColumnsAndWidths() {
    assert_eq!(
        vec![
            ("a".to_owned(), 0, 1, false),
            ("日".to_owned(), 1, 2, false),
            ("b".to_owned(), 3, 1, false),
        ],
        cells("a日b")
    );
}

#[test]
fn testWalkCellsKeepsACombiningMarkWithItsBase() {
    assert_eq!(
        vec![
            ("e\u{301}".to_owned(), 0, 1, false),
            ("c".to_owned(), 1, 1, false),
        ],
        cells("e\u{301}c")
    );
}

#[test]
fn testWalkCellsYieldsEscapeSequencesAsZeroWidthTokens() {
    let marker = String::from_utf8(AnsiUtils::cursor_marker(CursorShape::Block)).unwrap();
    let line = format!("\x1b]8;;https://symfony.com\x07li\x1b]8;;\x07{marker}nk");
    let (escapes, cells): (Vec<_>, Vec<_>) = cells(&line)
        .into_iter()
        .partition(|(_, _, width, _)| *width == 0);
    let cells: Vec<_> = cells
        .iter()
        .map(|(text, col, _, _)| (text.as_str(), *col))
        .collect();

    assert_eq!(3, escapes.len());
    assert_eq!(vec![("l", 0), ("i", 1), ("n", 2), ("k", 3)], cells);
}

#[test]
fn testWalkCellsCountsATabAsTabWidthColumns() {
    let tab_width = i64::try_from(TAB_WIDTH).unwrap();

    assert_eq!(
        vec![
            ("a".to_owned(), 0, 1, false),
            ("\t".to_owned(), 1, tab_width, false),
            ("b".to_owned(), 1 + tab_width, 1, false),
        ],
        cells("a\tb")
    );
}

/// `$bgByCell`: the background of each cell with a width.
fn bg_by_cell(line: &str) -> Vec<(String, bool)> {
    cells(line)
        .into_iter()
        .filter(|(_, _, width, _)| *width != 0)
        .map(|(text, _, _, bg)| (text, bg))
        .collect()
}

#[test]
fn testWalkCellsTracksTheActiveBackground() {
    let line = "a\x1b[41mb\x1b[49mc\x1b[48;2;10;20;30md\x1b[0me\x1b[38;2;0;0;0mf\x1b[107mg\x1b[mh";

    assert_eq!(
        vec![
            ("a".to_owned(), false), // nothing set yet
            ("b".to_owned(), true),  // standard bg color
            ("c".to_owned(), false), // SGR 49 resets the background
            ("d".to_owned(), true),  // truecolor bg
            ("e".to_owned(), false), // SGR 0 full reset
            ("f".to_owned(), false), // truecolor fg: the 0 channels are payload, not SGR 0
            ("g".to_owned(), true),  // bright bg color
            ("h".to_owned(), false), // bare ESC[m is SGR 0
        ],
        bg_by_cell(line)
    );
}

#[test]
fn testWalkCellsLeavesTheBackgroundUntouchedForNonSgrSequences() {
    // ESC[2K and ESC[0K are erase sequences, not SGR: their parameters
    // must not be read as color codes even though 0 would mean a reset
    let line = "\x1b[41ma\x1b[2Kb\x1b[0Kc\x1b]8;;x\x07d";

    assert_eq!(
        vec![
            ("a".to_owned(), true),
            ("b".to_owned(), true),
            ("c".to_owned(), true),
            ("d".to_owned(), true),
        ],
        bg_by_cell(line)
    );
}

#[rstest]
#[case::ascii_inner_range("abcdef", 1, 3, "bcd")]
#[case::ascii_full_line("abc", 0, 3, "abc")]
#[case::short_line_is_padded("ab", 0, 5, "ab   ")]
#[case::range_past_the_end_is_spaces("ab", 4, 3, "   ")]
#[case::zero_length("abc", 0, 0, "")]
#[case::wide_char_fully_inside("a日b", 1, 2, "日")]
#[case::wide_char_cut_at_the_right_edge("a日b", 0, 2, "a ")]
#[case::wide_char_cut_at_the_left_edge("a日b", 2, 2, " b")]
#[case::wide_char_cut_on_both_sides("日本語", 1, 2, "  ")]
#[case::ansi_codes_before_the_range_still_apply("\x1b[31mabc\x1b[0mdef", 1, 2, "\x1b[31mbc")]
#[case::ansi_codes_inside_the_range_are_kept("ab\x1b[31mcd", 1, 2, "b\x1b[31mc")]
#[case::tab_cut_at_the_right_edge("\tx", 0, 2, "  ")]
fn testSliceToWidth(
    #[case] line: &str,
    #[case] start_col: i64,
    #[case] length: i64,
    #[case] expected: &str,
) {
    assert_eq!(
        expected.as_bytes(),
        AnsiUtils::slice_to_width(line.as_bytes(), start_col, length)
    );
}

#[test]
fn testSliceToWidthAlwaysReturnsTheRequestedWidth() {
    let lines = [
        "日本語テキスト",
        "a日b本c語d",
        "\x1b[31m日本\x1b[42m語テ\x1b[0mキ",
        "😀😀😀",
        "e\u{301}日e\u{301}本",
        "ab\tcd日",
    ];

    for line in lines {
        let line_width = i64::try_from(width(line)).unwrap();
        for start_col in 0..=line_width + 2 {
            for length in 1..=6 {
                let slice = AnsiUtils::slice_to_width(line.as_bytes(), start_col, length);
                assert_eq!(
                    usize::try_from(length).unwrap(),
                    width(&slice),
                    "sliceToWidth({line:?}, {start_col}, {length}) returned {:?}",
                    String::from_utf8_lossy(&slice)
                );
            }
        }
    }
}

#[test]
fn testSlicesToWidthComposeIntoTheFullLine() {
    // Cutting a line into adjacent fixed-width slices must cover every
    // column exactly once: this is what a transition or a split-screen
    // widget relies on to keep neighbouring regions aligned.
    let line = "a日b本c".as_bytes();
    for split in [1, 2, 3, 4] {
        let left = AnsiUtils::slice_to_width(line, 0, split);
        let right = AnsiUtils::slice_to_width(line, split, 7 - split);
        assert_eq!(7, width(cat(&[&left, &right])), "split at {split}");
    }
}
