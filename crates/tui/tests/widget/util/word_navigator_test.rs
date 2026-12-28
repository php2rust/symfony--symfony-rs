//! Upstream: symfony/tui Tests/Widget/Util/WordNavigatorTest.php

use php2rs_rustfony_tui::widget::util::word_navigator;
use rstest::rstest;

#[rstest]
#[case::at_start_of_string("hello world", 0, 0)]
#[case::skips_word("hello world", 11, 6)]
#[case::skips_whitespace_then_word_from_end("hello  world", 12, 7)]
#[case::skips_whitespace_then_word_from_mid("hello  world", 7, 0)]
#[case::skips_punctuation_from_end("hello...world", 13, 8)]
#[case::skips_punctuation_from_mid("hello...world", 8, 5)]
#[case::skips_word_after_punctuation("hello...world", 5, 0)]
#[case::trailing_whitespace_skips_to_start("hello   ", 8, 0)]
#[case::mixed_punctuation_bar("foo->bar", 8, 5)]
#[case::mixed_punctuation_arrow("foo->bar", 5, 3)]
#[case::mixed_punctuation_foo("foo->bar", 3, 0)]
#[case::underscore_inside_a_word("foo_bar", 7, 0)]
#[case::multibyte_skips_world("café world", 11, 6)]
#[case::multibyte_skips_cafe("café world", 6, 0)]
#[case::empty_string("", 0, 0)]
#[case::whitespace_only("   ", 3, 0)]
#[case::cjk_skips_word_after_cjk_punctuation("你好，世界", 15, 9)]
#[case::cjk_skips_cjk_punctuation("你好，世界", 9, 6)]
#[case::cjk_stops_where_the_script_changes("hello你好，world世界", 25, 19)]
#[case::cjk_skips_latin_word_before_cjk("hello你好，world世界", 19, 14)]
#[case::cjk_keeps_kanji_and_kana_together("食べる", 9, 0)]
#[case::ideographic_space("a\u{3000}b", 5, 4)]
#[case::ideographic_space_then_word("a\u{3000}b", 4, 0)]
fn testSkipWordBackward(#[case] text: &str, #[case] cursor: usize, #[case] expected: usize) {
    assert_eq!(
        word_navigator::skip_word_backward(text.as_bytes(), cursor),
        expected
    );
}

#[rstest]
#[case::at_end_of_string("hello", 5, 5)]
#[case::skips_word("hello world", 0, 5)]
#[case::skips_whitespace_then_word("hello  world", 5, 12)]
#[case::skips_punctuation_from_start("hello...world", 0, 5)]
#[case::skips_punctuation_dots("hello...world", 5, 8)]
#[case::skips_word_after_punctuation("hello...world", 8, 13)]
#[case::leading_whitespace("   hello", 0, 8)]
#[case::mixed_punctuation_foo("foo->bar", 0, 3)]
#[case::mixed_punctuation_arrow("foo->bar", 3, 5)]
#[case::mixed_punctuation_bar("foo->bar", 5, 8)]
#[case::underscore_inside_a_word("foo_bar", 0, 7)]
#[case::multibyte_skips_cafe("café world", 0, 5)]
#[case::multibyte_skips_world("café world", 5, 11)]
#[case::empty_string("", 0, 0)]
#[case::whitespace_only("   ", 0, 3)]
#[case::cjk_skips_word_before_cjk_punctuation("你好，世界", 0, 6)]
#[case::cjk_stops_where_the_script_changes("hello你好，world世界", 0, 5)]
#[case::cjk_skips_cjk_word_before_punctuation("hello你好，world世界", 5, 11)]
#[case::ideographic_space("a\u{3000}b", 0, 1)]
fn testSkipWordForward(#[case] text: &str, #[case] cursor: usize, #[case] expected: usize) {
    assert_eq!(
        word_navigator::skip_word_forward(text.as_bytes(), cursor),
        expected
    );
}

#[test]
fn testRoundTripWordNavigation() {
    let text = b"hello  world...foo";
    // Forward: 0 → 5 → 12 → 15 → 18
    let mut pos = 0;
    pos = word_navigator::skip_word_forward(text, pos);
    assert_eq!(pos, 5);
    pos = word_navigator::skip_word_forward(text, pos);
    assert_eq!(pos, 12);
    pos = word_navigator::skip_word_forward(text, pos);
    assert_eq!(pos, 15);
    pos = word_navigator::skip_word_forward(text, pos);
    assert_eq!(pos, 18);

    // Backward: 18 → 15 → 12 → 7 → 0
    pos = word_navigator::skip_word_backward(text, pos);
    assert_eq!(pos, 15);
    pos = word_navigator::skip_word_backward(text, pos);
    assert_eq!(pos, 12);
    pos = word_navigator::skip_word_backward(text, pos);
    assert_eq!(pos, 7);
    pos = word_navigator::skip_word_backward(text, pos);
    assert_eq!(pos, 0);
}
