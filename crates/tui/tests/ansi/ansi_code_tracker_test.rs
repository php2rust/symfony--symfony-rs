//! Upstream: symfony/tui Tests/Ansi/AnsiCodeTrackerTest.php

use php2rs_rustfony_tui::ansi::AnsiCodeTracker;
use rstest::{fixture, rstest};

#[fixture]
fn tracker() -> AnsiCodeTracker {
    AnsiCodeTracker::new()
}

fn active(tracker: &AnsiCodeTracker) -> String {
    String::from_utf8_lossy(&tracker.get_active_codes()).into_owned()
}

fn line_end_reset(tracker: &AnsiCodeTracker) -> String {
    String::from_utf8_lossy(&tracker.get_line_end_reset()).into_owned()
}

// --------------------------------------------------
// Basic SGR attributes on/off
// --------------------------------------------------

#[rstest]
#[case::bold(1, 22)]
#[case::dim(2, 22)]
#[case::italic(3, 23)]
#[case::underline(4, 24)]
#[case::blink(5, 25)]
#[case::inverse(7, 27)]
#[case::hidden(8, 28)]
#[case::strikethrough(9, 29)]
fn testSgrAttributeOnAndOff(
    mut tracker: AnsiCodeTracker,
    #[case] on_code: i32,
    #[case] off_code: i32,
) {
    tracker.process(format!("\x1b[{on_code}m").as_bytes());
    assert!(tracker.has_active_codes());
    assert_eq!(format!("\x1b[{on_code}m"), active(&tracker));

    tracker.process(format!("\x1b[{off_code}m").as_bytes());
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testBoldAndDimResetTogether(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1m");
    tracker.process(b"\x1b[2m");
    assert_eq!("\x1b[1;2m", active(&tracker));

    // SGR 22 resets both bold and dim
    tracker.process(b"\x1b[22m");
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testStyledUnderlinesAreKeptAcrossLines(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[4m");
    tracker.process(b"\x1b[4:3m");
    assert_eq!(
        "\x1b[4:3m",
        active(&tracker),
        "The curly underline, not a plain one."
    );

    tracker.process(b"\x1b[4:0m");
    assert_eq!("", active(&tracker));

    tracker.process(b"\x1b[21m");
    tracker.process(b"\x1b[4:3m");
    assert_eq!(
        "\x1b[4:3m",
        active(&tracker),
        "The curly underline replaces the double one."
    );

    tracker.process(b"\x1b[0m");
    assert_eq!("", active(&tracker));

    tracker.process(b"\x1b[4:4;58;5;1m");
    tracker.process(b"\x1b[4m");
    assert_eq!(
        "\x1b[4;58;5;1m",
        active(&tracker),
        "A plain underline replaces the dotted one."
    );

    tracker.process_text(b"x\x1b[4:5my");
    assert_eq!(
        "\x1b[4:5;58;5;1m",
        active(&tracker),
        "Also when scanning text."
    );

    tracker.process_text(b"\x1b[31:5;5m");
    assert_eq!(
        "\x1b[4:5;5;58;5;1m",
        active(&tracker),
        "Other colon forms are skipped, not the parameters after them."
    );

    tracker.process(b"\x1b[24m");
    assert_eq!("\x1b[5;58;5;1m", active(&tracker));
}

#[rstest]
fn testSgr21SetsDoubleUnderline(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[21m");
    assert!(tracker.has_active_codes());
    assert_eq!("\x1b[21m", active(&tracker));
}

#[rstest]
fn testSgr21DoesNotTurnOffBold(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1m");
    assert!(tracker.has_active_codes());

    // SGR 21 is "doubly underlined" per ECMA-48, not bold-off.
    // SGR 22 is the correct code to turn off bold.
    tracker.process(b"\x1b[21m");
    assert!(tracker.has_active_codes());
    assert_eq!("\x1b[1;21m", active(&tracker));
}

#[rstest]
fn testSgr24ResetsDoubleUnderline(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[21m");
    assert!(tracker.has_active_codes());

    tracker.process(b"\x1b[24m");
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testSgr24ResetsBothUnderlineAndDoubleUnderline(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[4m");
    tracker.process(b"\x1b[21m");
    assert_eq!("\x1b[4;21m", active(&tracker));

    tracker.process(b"\x1b[24m");
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testGetLineEndResetWithDoubleUnderline(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[21m");
    assert_eq!("\x1b[24m", line_end_reset(&tracker));
}

// --------------------------------------------------
// Color tracking
// --------------------------------------------------

#[rstest]
#[case::standard_fg_replaces_previous(&["\x1b[31m", "\x1b[37m"], "\x1b[37m")]
#[case::bright_fg_replaces_previous(&["\x1b[91m", "\x1b[97m"], "\x1b[97m")]
#[case::standard_bg_replaces_previous(&["\x1b[41m", "\x1b[47m"], "\x1b[47m")]
#[case::bright_bg_replaces_previous(&["\x1b[101m", "\x1b[107m"], "\x1b[107m")]
#[case::fg_and_bg_together(&["\x1b[31m", "\x1b[42m"], "\x1b[31;42m")]
#[case::_256_color_fg(&["\x1b[38;5;196m"], "\x1b[38;5;196m")]
#[case::_256_color_bg(&["\x1b[48;5;82m"], "\x1b[48;5;82m")]
#[case::_256_color_fg_and_bg(&["\x1b[38;5;196m", "\x1b[48;5;82m"], "\x1b[38;5;196;48;5;82m")]
#[case::RGB_fg(&["\x1b[38;2;255;0;0m"], "\x1b[38;2;255;0;0m")]
#[case::RGB_bg(&["\x1b[48;2;0;255;0m"], "\x1b[48;2;0;255;0m")]
#[case::RGB_fg_and_bg(
    &["\x1b[38;2;255;0;0m", "\x1b[48;2;0;255;0m"],
    "\x1b[38;2;255;0;0;48;2;0;255;0m"
)]
fn testColorTracking(
    mut tracker: AnsiCodeTracker,
    #[case] sequences: &[&str],
    #[case] expected: &str,
) {
    for seq in sequences {
        tracker.process(seq.as_bytes());
    }
    assert_eq!(expected, active(&tracker));
}

// --------------------------------------------------
// Reset behavior
// --------------------------------------------------

#[rstest]
fn testSgr0ResetsEverything(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1m"); // bold
    tracker.process(b"\x1b[3m"); // italic
    tracker.process(b"\x1b[31m"); // red fg
    tracker.process(b"\x1b[42m"); // green bg
    assert!(tracker.has_active_codes());

    tracker.process(b"\x1b[0m");
    assert!(!tracker.has_active_codes());
    assert_eq!("", active(&tracker));
}

#[rstest]
fn testSgr39ResetsForegroundOnly(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[31m"); // red fg
    tracker.process(b"\x1b[42m"); // green bg
    assert_eq!("\x1b[31;42m", active(&tracker));

    tracker.process(b"\x1b[39m"); // reset fg
    assert_eq!("\x1b[42m", active(&tracker));
}

#[rstest]
fn testSgr49ResetsBackgroundOnly(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[31m"); // red fg
    tracker.process(b"\x1b[42m"); // green bg
    assert_eq!("\x1b[31;42m", active(&tracker));

    tracker.process(b"\x1b[49m"); // reset bg
    assert_eq!("\x1b[31m", active(&tracker));
}

// --------------------------------------------------
// Combined codes
// --------------------------------------------------

#[rstest]
#[case::bold_red_fg(&["\x1b[1;31m"], "\x1b[1;31m")]
#[case::bold_italic_underline_red_fg_green_bg(&["\x1b[1;3;4;31;42m"], "\x1b[1;3;4;31;42m")]
#[case::reset_then_green(&["\x1b[1;31m", "\x1b[0;32m"], "\x1b[32m")]
#[case::bold_256_color_red(&["\x1b[1;38;5;196m"], "\x1b[1;38;5;196m")]
#[case::bold_RGB_red(&["\x1b[1;38;2;255;0;0m"], "\x1b[1;38;2;255;0;0m")]
fn testCombinedCodes(
    mut tracker: AnsiCodeTracker,
    #[case] sequences: &[&str],
    #[case] expected: &str,
) {
    for seq in sequences {
        tracker.process(seq.as_bytes());
    }
    assert_eq!(expected, active(&tracker));
}

// --------------------------------------------------
// getActiveCodes()
// --------------------------------------------------

#[rstest]
fn testGetActiveCodesPreservesOrder(mut tracker: AnsiCodeTracker) {
    // Order should always be: bold, dim, italic, underline, blink, inverse, hidden, strikethrough, fg, bg
    tracker.process(b"\x1b[42m"); // bg first
    tracker.process(b"\x1b[1m"); // then bold
    tracker.process(b"\x1b[31m"); // then fg
    tracker.process(b"\x1b[4m"); // then underline

    // Output is always in canonical order regardless of input order
    assert_eq!("\x1b[1;4;31;42m", active(&tracker));
}

// --------------------------------------------------
// hasActiveCodes()
// --------------------------------------------------

#[rstest]
#[case::attribute_bold("\x1b[1m")]
#[case::foreground_color("\x1b[31m")]
#[case::background_color("\x1b[42m")]
fn testHasActiveCodesReturnsTrueWithCode(mut tracker: AnsiCodeTracker, #[case] code: &str) {
    tracker.process(code.as_bytes());
    assert!(tracker.has_active_codes());
}

#[rstest]
fn testHasActiveCodesReturnsFalseAfterReset(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1;31;42m");
    assert!(tracker.has_active_codes());

    tracker.process(b"\x1b[0m");
    assert!(!tracker.has_active_codes());
}

// --------------------------------------------------
// getLineEndReset()
// --------------------------------------------------

#[rstest]
fn testGetLineEndResetReturnsEmptyWhenNoUnderline(mut tracker: AnsiCodeTracker) {
    assert_eq!("", line_end_reset(&tracker));

    tracker.process(b"\x1b[1m"); // bold, not underline
    assert_eq!("", line_end_reset(&tracker));
}

#[rstest]
fn testGetLineEndResetReturnsResetWhenUnderlineActive(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[4m");
    assert_eq!("\x1b[24m", line_end_reset(&tracker));
}

#[rstest]
fn testGetLineEndResetReturnsResetWhenUnderlineActiveWithOtherCodes(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1;4;31m"); // bold + underline + red
    assert_eq!("\x1b[24m", line_end_reset(&tracker));
}

#[rstest]
fn testGetLineEndResetReturnsEmptyAfterUnderlineOff(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[4m");
    assert_eq!("\x1b[24m", line_end_reset(&tracker));

    tracker.process(b"\x1b[24m");
    assert_eq!("", line_end_reset(&tracker));
}

#[rstest]
fn testGetLineEndResetTurnsOffStrikethroughAndBackground(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[41;9m");
    assert_eq!("\x1b[29m\x1b[49m", line_end_reset(&tracker));
    assert_eq!("\x1b[9;41m", active(&tracker));

    tracker.process(b"\x1b[29m");
    assert_eq!("\x1b[49m", line_end_reset(&tracker));

    tracker.process(b"\x1b[48;2;0;0;255m");
    assert_eq!("\x1b[49m", line_end_reset(&tracker));

    tracker.process(b"\x1b[49m");
    assert_eq!("", line_end_reset(&tracker));
}

#[rstest]
fn testGetLineEndResetTurnsOffInverse(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[7;9m");
    assert_eq!("\x1b[29m\x1b[27m", line_end_reset(&tracker));

    tracker.process(b"\x1b[27m");
    assert_eq!("\x1b[29m", line_end_reset(&tracker));
}

// --------------------------------------------------
// processText()
// --------------------------------------------------

#[rstest]
fn testProcessTextUpdatesStateFromAnsiCodes(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"Hello \x1b[1;31mworld\x1b[0m");
    // After processing, the reset at the end clears everything
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testProcessTextTracksActiveCodesAtEnd(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"Hello \x1b[1;31mworld");
    // bold + red is still active (no reset at end)
    assert!(tracker.has_active_codes());
    assert_eq!("\x1b[1;31m", active(&tracker));
}

#[rstest]
fn testProcessTextWithMultipleSequences(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"\x1b[1mHello \x1b[31mworld \x1b[42mfoo");
    // bold + red fg + green bg
    assert_eq!("\x1b[1;31;42m", active(&tracker));
}

#[rstest]
fn testProcessTextWithNoAnsiCodes(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"Hello world");
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testProcessTextWithEmptyString(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"");
    assert!(!tracker.has_active_codes());
}

// --------------------------------------------------
// Edge cases
// --------------------------------------------------

#[rstest]
fn testEmptyParamsActsAsReset(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1;31m"); // bold + red
    assert!(tracker.has_active_codes());

    tracker.process(b"\x1b[m"); // empty params = reset
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testNonSgrSequencesAreIgnored(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[2J"); // clear screen - not an SGR code
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testCursorMovementSequencesAreIgnored(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[10G"); // cursor to column 10
    assert!(!tracker.has_active_codes());

    tracker.process(b"\x1b[5A"); // cursor up 5
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testResetMethod(mut tracker: AnsiCodeTracker) {
    tracker.process(b"\x1b[1;3;4;31;42m");
    assert!(tracker.has_active_codes());

    tracker.reset();
    assert!(!tracker.has_active_codes());
    assert_eq!("", active(&tracker));
}

#[rstest]
#[case::standard_replaces_standard("\x1b[31m", "\x1b[32m", "\x1b[32m")]
#[case::_256_color_replaces_standard("\x1b[31m", "\x1b[38;5;82m", "\x1b[38;5;82m")]
#[case::RGB_replaces_256_color("\x1b[38;5;82m", "\x1b[38;2;255;128;0m", "\x1b[38;2;255;128;0m")]
fn testColorReplacementOverwritesPreviousColor(
    mut tracker: AnsiCodeTracker,
    #[case] first: &str,
    #[case] second: &str,
    #[case] expected: &str,
) {
    tracker.process(first.as_bytes());
    tracker.process(second.as_bytes());

    assert_eq!(expected, active(&tracker));
}

#[rstest]
fn testProcessTextIgnoresNonSgrSequencesInText(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"\x1b[2JHello\x1b[1mworld");
    // Only bold should be active, \x1b[2J is not SGR
    assert_eq!("\x1b[1m", active(&tracker));
}

// --------------------------------------------------
// Malformed extended color sequences
// --------------------------------------------------

#[rstest]
#[case::_256_color_fg_missing_color_number_38_5("\x1b[38;5m")]
#[case::_256_color_bg_missing_color_number_48_5("\x1b[48;5m")]
#[case::RGB_fg_missing_component_38_2_255_0("\x1b[38;2;255;0m")]
#[case::RGB_bg_missing_components_48_2_255("\x1b[48;2;255m")]
#[case::RGB_fg_no_components_38_2("\x1b[38;2m")]
#[case::_38_alone("\x1b[38m")]
#[case::_48_alone("\x1b[48m")]
fn testMalformedExtendedColorIsIgnored(mut tracker: AnsiCodeTracker, #[case] sequence: &str) {
    tracker.process(sequence.as_bytes());
    assert!(!tracker.has_active_codes());
}

#[rstest]
fn testMalformed256ColorDoesNotAffectSubsequentCodes(mut tracker: AnsiCodeTracker) {
    // Bold should still be set from a previous valid code
    tracker.process(b"\x1b[1m");
    tracker.process(b"\x1b[38;5m"); // malformed; should be ignored
    assert!(tracker.has_active_codes());
    assert_eq!("\x1b[1m", active(&tracker));
}

#[rstest]
fn testAHyperlinkStaysOpenUntilClosed(mut tracker: AnsiCodeTracker) {
    tracker.process_text(b"\x1b]8;id=1;https://example.com\x07\x1b[1mlink\x1b[0m");
    assert_eq!(
        "\x1b]8;id=1;https://example.com\x07",
        active(&tracker),
        "An SGR reset does not close it."
    );
    assert_eq!("\x1b]8;;\x07", line_end_reset(&tracker));
    assert!(tracker.has_active_codes());

    tracker.process(b"\x1b]8;;\x1b\\");
    assert_eq!("", active(&tracker), "Closed, with ST too.");
    assert_eq!("", line_end_reset(&tracker));
}

#[rstest]
#[case::rgb_fg_with_an_empty_color_space("\x1b[38:2::255:0:0m", "\x1b[38:2::255:0:0m")]
#[case::rgb_fg_without_a_color_space("\x1b[38:2:255:0:0m", "\x1b[38:2:255:0:0m")]
#[case::rgb_bg("\x1b[48:2::0:0:0m", "\x1b[48:2::0:0:0m")]
#[case::_256_color_fg("\x1b[38:5:82m", "\x1b[38:5:82m")]
#[case::_256_color_bg("\x1b[48:5:0m", "\x1b[48:5:0m")]
#[case::underline_color_with_a_curly_underline(
    "\x1b[4:3;58:2::255:0:0m",
    "\x1b[4:3;58:2::255:0:0m"
)]
#[case::fg_and_bg_between_attributes(
    "\x1b[1;38:5:1;48:2::0:255:0;3m",
    "\x1b[1;3;38:5:1;48:2::0:255:0m"
)]
#[case::mixed_with_semicolons("\x1b[38;5;1;48:5:2;4m", "\x1b[4;38;5;1;48:5:2m")]
#[case::replaces_a_color_with_semicolons("\x1b[38;2;1;2;3;38:5:4m", "\x1b[38:5:4m")]
#[case::replaced_by_a_basic_color("\x1b[38:5:4;31m", "\x1b[31m")]
#[case::turned_off("\x1b[38:5:1;48:5:2;58:5:3;39;49;59m", "")]
#[case::missing_rgb_component("\x1b[38:2:255:0;1m", "\x1b[1m")]
#[case::missing_color_number("\x1b[48:5;1m", "\x1b[1m")]
#[case::other_parameter_with_colons("\x1b[31:5:1;1m", "\x1b[1m")]
fn testColorsWrittenWithColonsAreTracked(
    mut tracker: AnsiCodeTracker,
    #[case] sequence: &str,
    #[case] expected: &str,
) {
    tracker.process(sequence.as_bytes());
    assert_eq!(expected, active(&tracker));

    let mut tracker = AnsiCodeTracker::new();
    tracker.process_text(format!("a{sequence}b").as_bytes());
    assert_eq!(expected, active(&tracker), "Also when scanning text.");
}
