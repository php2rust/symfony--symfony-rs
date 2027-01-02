//! Port of the Helper tests.
//!
//! Upstream: symfony/console Tests/Helper/HelperTest.php

use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::helper::Helper;
use rstest::rstest;

#[rstest]
#[case::zero(0.0, "< 1 ms", 1)]
#[case::below_one_ms(0.0004, "< 1 ms", 1)]
#[case::ms(0.95, "950 ms", 1)]
#[case::one_s(1.0, "1 s", 1)]
#[case::two_s(2.0, "2 s", 2)]
#[case::s59(59.0, "59 s", 1)]
#[case::s59_fraction(59.21, "59 s", 1)]
#[case::s59_fraction_precise(59.21, "59 s, 210 ms", 5)]
#[case::min(60.0, "1 min", 2)]
#[case::min_s(61.0, "1 min, 1 s", 2)]
#[case::min_59s(119.0, "1 min, 59 s", 2)]
#[case::two_min(120.0, "2 min", 2)]
#[case::two_min_s(121.0, "2 min, 1 s", 2)]
#[case::min59_s59(3599.0, "59 min, 59 s", 2)]
#[case::hour(3600.0, "1 h", 2)]
#[case::hour_59min(7199.0, "1 h, 59 min", 2)]
#[case::two_h(7200.0, "2 h", 2)]
#[case::two_h_s(7201.0, "2 h", 2)]
#[case::h23(86399.0, "23 h, 59 min", 2)]
#[case::h23_precise(86399.0, "23 h, 59 min, 59 s", 3)]
#[case::day(86400.0, "1 d", 2)]
#[case::day_s(86401.0, "1 d", 2)]
#[case::day_23h(172_799.0, "1 d, 23 h", 2)]
#[case::day_23h_precise(172_799.0, "1 d, 23 h, 59 min, 59 s", 4)]
#[case::day_23h_ms(172_799.123, "1 d, 23 h, 59 min, 59 s, 123 ms", 5)]
#[case::two_d(172_800.0, "2 d", 2)]
#[case::two_d_s(172_801.0, "2 d", 2)]
#[case::two_d_s_precise(172_801.0, "2 d, 1 s", 4)]
fn testFormatTime(#[case] secs: f64, #[case] expected_format: &str, #[case] precision: usize) {
    assert_eq!(expected_format, Helper::format_time(secs, precision));
}

#[rstest]
#[case::plain("abc", "abc")]
#[case::tag("abc<fg=default;bg=default>", "abc")]
#[case::ansi("a\x1b[1;36mbc", "abc")]
#[case::hyperlink("a\x1b]8;;http://url\x1b\\b\x1b]8;;\x1b\\c", "abc")]
fn testRemoveDecoration(#[case] decorated_text: &str, #[case] undecorated_text: &str) {
    assert_eq!(
        undecorated_text,
        Helper::remove_decoration(&mut OutputFormatter::new(false, vec![]), decorated_text)
            .expect("remove_decoration")
    );
}

#[test]
fn testRemoveDecorationRestoresStateOnException() {
    let mut formatter = OutputFormatter::new(true, vec![]);

    let error = Helper::remove_decoration(&mut formatter, "<info>text</error>")
        .expect_err("Expected an exception for incorrectly nested style tags.");
    assert!(error.is_invalid_argument());
    assert!(formatter.is_decorated());
}

/// The rows with malformed UTF-8 and the test of a legacy encoding have no
/// counterpart: the text here is UTF-8.
#[rstest]
#[case::empty(0, "")]
#[case::ascii(3, "abc")]
#[case::controls(5, "a\0\t\x1b\x7F")]
#[case::crlf(3, "a\r\nb")]
#[case::lfcr(4, "a\n\rb")]
#[case::two_cr(2, "\r\r")]
#[case::accents(4, "déjà")]
#[case::combining(1, "e\u{301}")]
fn testLength(#[case] expected: usize, #[case] string: &str) {
    assert_eq!(expected, Helper::length(string));
}

#[rstest]
#[case::empty("", "", 0, None)]
#[case::from("bc", "abc", 1, None)]
#[case::from_with_length("b", "abc", 1, Some(1))]
#[case::negative("c", "abc", -1, None)]
#[case::beyond("", "abc", 5, None)]
#[case::crlf("\r\n", "a\r\nb", 1, Some(1))]
#[case::after_crlf("b", "a\r\nb", 2, None)]
#[case::lfcr("\n", "a\n\rb", 1, Some(1))]
#[case::accents("é", "déjà", 1, Some(1))]
fn testSubstr(
    #[case] expected: &str,
    #[case] string: &str,
    #[case] from: i64,
    #[case] length: Option<i64>,
) {
    assert_eq!(expected, Helper::substr(string, from, length));
}

#[rstest]
#[case::bytes(-500, "-500 B")]
#[case::kibibytes(-1536, "-1 KiB")]
#[case::mebibytes(-5 * 1024 * 1024, "-5.0 MiB")]
#[case::smallest(i64::MIN, "-9223372036854775808 B")]
fn testFormatNegativeMemory(#[case] memory: i64, #[case] expected: &str) {
    assert_eq!(expected, Helper::format_memory(memory));
}
