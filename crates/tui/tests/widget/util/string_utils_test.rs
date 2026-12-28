//! Upstream: symfony/tui Tests/Widget/Util/StringUtilsTest.php

use php2rs_rustfony_tui::widget::util::string_utils;
use rstest::rstest;

// --- hasControlChars ---

#[rstest]
#[case::null_byte(b"\x00", true)]
#[case::escape(b"\x1b", true)]
#[case::del(b"\x7f", true)]
#[case::mixed_control_in_text(b"hello\x00world", true)]
#[case::printable_ascii(b"hello", false)]
#[case::latin_accents("café".as_bytes(), false)]
#[case::emoji("👋".as_bytes(), false)]
#[case::emoji_mixed_with_text("hello 🎉 world".as_bytes(), false)]
#[case::cjk("中文".as_bytes(), false)]
fn testHasControlChars(#[case] input: &[u8], #[case] expected: bool) {
    assert_eq!(string_utils::has_control_chars(input), expected);
}

// --- sanitizeUtf8 ---

#[rstest]
#[case::ascii("hello")]
#[case::multibyte("café")]
#[case::empty("")]
fn testSanitizeUtf8PassThrough(#[case] input: &str) {
    assert_eq!(
        string_utils::sanitize_utf8(input.as_bytes()),
        input.as_bytes()
    );
}

#[rstest]
#[case::invalid_bytes(b"hello\xFF\xFEworld", "helloworld")]
// "crème café" in ISO-8859-1
#[case::ending_with_an_invalid_byte(b"cr\xE8me caf\xE9", "crme caf")]
#[case::ending_with_a_truncated_sequence(b"caf\xC3", "caf")]
#[case::truncated_sequence_before_a_valid_one(b"\xF0\x9F\x98caf\xC3\xA9", "café")]
#[case::surrogate(b"a\xED\xA0\x80b", "ab")]
#[case::overlong_encoding(b"a\xC0\xAFb", "ab")]
#[case::beyond_u_10ffff(b"a\xF4\x90\x80\x80b", "ab")]
fn testSanitizeUtf8InvalidBytes(#[case] input: &[u8], #[case] expected: &str) {
    let result = string_utils::sanitize_utf8(input);
    assert_eq!(result, expected.as_bytes());
    assert!(std::str::from_utf8(&result).is_ok());
}

#[rstest]
#[case::no_escape_sequence(b"plain text", b"plain text")]
#[case::ctrl_j(b"a\x1b[106;5ub", b"a\nb")]
#[case::ctrl_upper_j(b"a\x1b[74;5ub", b"a\nb")]
#[case::ctrl_i(b"a\x1b[105;5ub", b"a\tb")]
#[case::ctrl_digit_is_kept(b"\x1b[49;5u", b"\x1b[49;5u")]
#[case::other_modifiers_are_kept(b"\x1b[106;3u", b"\x1b[106;3u")]
#[case::ctrl_j_in_the_xterm_format(b"a\x1b[27;5;106~b", b"a\nb")]
#[case::other_modifiers_in_the_xterm_format_are_kept(b"\x1b[27;6;106~", b"\x1b[27;6;106~")]
fn testDecodeCtrlLetterKeys(#[case] input: &[u8], #[case] expected: &[u8]) {
    assert_eq!(string_utils::decode_ctrl_letter_keys(input), expected);
}
