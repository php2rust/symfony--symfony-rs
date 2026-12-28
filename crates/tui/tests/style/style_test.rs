//! Upstream: symfony/tui Tests/Style/StyleTest.php

use php2rs_rustfony_tui::style::border_pattern::{self, BorderPattern};
use php2rs_rustfony_tui::style::{
    Align, Border, Color, CursorShape, Direction, Padding, Style, TextAlign, VerticalAlign,
};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, count, position};

#[test]
fn testBorderWithSingleElementArray() {
    let style = Style::border(
        &[2],
        Some(border_pattern::DOUBLE.into()),
        Some("red".into()),
    )
    .unwrap();
    let border = style.get_border().unwrap();

    assert_eq!(2, border.top);
    assert_eq!(2, border.right);
    assert_eq!(2, border.bottom);
    assert_eq!(2, border.left);
    assert_eq!(
        BorderPattern::double().get_chars(),
        border.pattern.get_chars()
    );
    assert_eq!(
        BorderPattern::double().get_strategies(),
        border.pattern.get_strategies()
    );
    assert_eq!(
        Some(Color::from_value("red").unwrap().to_foreground_code()),
        border.color.as_ref().map(Color::to_foreground_code),
    );
}

#[test]
fn testWithBorderPatternAndColor() {
    let style = Style::border(&[1], None, None)
        .unwrap()
        .with_border_pattern(Some(border_pattern::WIDE.into()))
        .unwrap()
        .with_border_color(Some("yellow".into()))
        .unwrap();

    assert_eq!(
        BorderPattern::wide().get_chars(),
        style.get_border().unwrap().pattern.get_chars()
    );
    assert_eq!(
        Some(Color::from_value("yellow").unwrap().to_foreground_code()),
        style
            .get_border()
            .unwrap()
            .color
            .as_ref()
            .map(Color::to_foreground_code),
    );
}

#[test]
fn testApplyWithNoStyles() {
    let style = Style::new();
    assert_eq!(b"hello".to_vec(), style.apply(b"hello"));
}

#[rstest]
#[case::bold(Style::new().with_bold(true), "\x1b[1m")]
#[case::color_red(Style::new().with_color("red").unwrap(), "\x1b[31m")]
#[case::background_blue(Style::new().with_background("blue").unwrap(), "\x1b[44m")]
fn testApplyEmitsExpectedAnsiCode(#[case] style: Style, #[case] expected_code: &str) {
    let result = style.apply(b"hello");
    assert_contains(expected_code, &result);
    assert_contains("hello", &result);
}

#[rstest]
#[case::bold_false_sgr_22(Style::new().with_bold(false), "\x1b[22m")]
#[case::italic_false_sgr_23(Style::new().with_italic(false), "\x1b[23m")]
#[case::underline_false_sgr_24(Style::new().with_underline(false), "\x1b[24m")]
#[case::strikethrough_false_sgr_29(Style::new().with_strikethrough(false), "\x1b[29m")]
fn testApplyWithExplicitFalseEmitsResetCode(#[case] style: Style, #[case] expected_code: &str) {
    let result = style.apply(b"hello");

    assert_contains(expected_code, &result);
    assert_contains("hello", &result);
}

#[test]
fn testApplyWithBoldNullDoesNotEmitBoldCodes() {
    // When bold is null (not set), apply() should not emit any bold codes
    let style = Style::new();
    let result = style.apply(b"hello");

    // Should not contain bold-on or bold-off codes
    assert_not_contains("\x1b[1m", &result);
    assert_not_contains("\x1b[22m", &result);
    assert_eq!(b"hello".to_vec(), result);
}

#[test]
fn testApplyWithDim() {
    let style = Style::new().with_dim(true);
    let result = style.apply(b"hello");

    // Should contain the dim-on code (SGR 2)
    assert_contains("\x1b[2m", &result);
    assert_contains("hello", &result);
}

#[test]
fn testApplyWithDimNullDoesNotEmitDimCodes() {
    let style = Style::new();
    let result = style.apply(b"hello");

    // Should not contain dim-on code
    assert_not_contains("\x1b[2m", &result);
    assert_eq!(b"hello".to_vec(), result);
}

#[test]
fn testApplyWithDimFalseEmitsResetCode() {
    // When dim is explicitly false, apply() should emit the
    // bold/dim-off code (SGR 22) to cancel any inherited dim
    let style = Style::new().with_dim(false);
    let result = style.apply(b"hello");

    assert_contains("\x1b[22m", &result);
    assert_contains("hello", &result);
}

#[test]
fn testBoldAndDimCanCoexist() {
    // Bold and dim are independent attributes; both can be enabled
    let style = Style::new().with_bold(true).with_dim(true);
    let result = style.apply(b"hello");

    // Should contain both SGR 1 (bold) and SGR 2 (dim)
    assert_contains("\x1b[1m", &result);
    assert_contains("\x1b[2m", &result);
    assert_eq!(Some(true), style.get_bold());
    assert_eq!(Some(true), style.get_dim());
}

#[rstest]
#[case::dim_true_bold_false_prefix_reset_then_dim(
    Style::new().with_bold(false).with_dim(true),
    "\x1b[22m\x1b[2m"
)]
#[case::bold_true_dim_false_prefix_reset_then_bold(
    Style::new().with_bold(true).with_dim(false),
    "\x1b[22m\x1b[1m"
)]
fn testBoldDimResetOrderInPrefix(#[case] style: Style, #[case] expected_prefix: &str) {
    let result = style.apply(b"hello");

    assert!(result.starts_with(expected_prefix.as_bytes()));
    assert!(result.ends_with(b"\x1b[22m"));
}

#[test]
fn testBoldFalseAndDimFalseEmitsSingleReset() {
    // When both bold and dim are explicitly false, only one SGR 22 is needed
    let style = Style::new().with_bold(false).with_dim(false);
    let result = style.apply(b"hello");

    // Should contain exactly one SGR 22 reset
    assert_eq!(1, count(&result, "\x1b[22m"));
}

#[test]
fn testBoldAndDimBothTrueNoReset() {
    // When both are true, no SGR 22 reset should appear in the prefix
    let style = Style::new().with_bold(true).with_dim(true);
    let result = style.apply(b"hello");

    // Prefix should have SGR 1 and SGR 2, suffix should have SGR 22
    assert!(result.starts_with(b"\x1b[1m\x1b[2m"));
    assert!(result.ends_with(b"\x1b[22m"));

    // Only one SGR 22 (in the suffix), not in the prefix
    assert_eq!(1, count(&result, "\x1b[22m"));
}

#[test]
fn testRestoreWithBoldTrueAndDimFalse() {
    // getAnsiRestore() should re-enable bold after a child's reset
    let style = Style::new().with_bold(true).with_dim(false);
    let restore = style.get_ansi_restore();

    // Restore should contain reset then bold-on
    assert_contains("\x1b[22m", restore);
    assert_contains("\x1b[1m", restore);

    // Reset must come before bold enable
    let pos22 = position(restore, "\x1b[22m").unwrap();
    let pos1 = position(restore, "\x1b[1m").unwrap();
    assert!(pos22 < pos1);
}

#[test]
fn testDimAndColorCombination() {
    let style = Style::new().with_dim(true).with_color("cyan").unwrap();
    let result = style.apply(b"hello");

    // Should contain both dim (SGR 2) and cyan foreground (SGR 36)
    assert_contains("\x1b[2m", &result);
    assert_contains("\x1b[36m", &result);
}

#[rstest]
#[case::color_after_a_colored_span(Style::new().with_color("red").unwrap(), "a\x1b[34mb\x1b[39mc", "\x1b[31ma\x1b[34mb\x1b[39m\x1b[31mc\x1b[39m")]
#[case::dim_after_a_bold_span(Style::new().with_dim(true), "a\x1b[1mb\x1b[22mc", "\x1b[2ma\x1b[1mb\x1b[22m\x1b[2mc\x1b[22m")]
#[case::italic_after_an_italic_span(Style::new().with_italic(true), "a\x1b[3mb\x1b[23mc", "\x1b[3ma\x1b[3mb\x1b[23m\x1b[3mc\x1b[23m")]
#[case::background_after_a_background_span(Style::new().with_background("blue").unwrap(), "a\x1b[42mb\x1b[49mc", "\x1b[44ma\x1b[42mb\x1b[49m\x1b[44mc\x1b[49m")]
#[case::only_the_attributes_reset_by_the_text(Style::new().with_color("red").unwrap().with_bold(true), "a\x1b[1;34mb\x1b[22mc\x1b[39md", "\x1b[31m\x1b[1ma\x1b[1;34mb\x1b[22m\x1b[1mc\x1b[39m\x1b[31md\x1b[22m\x1b[39m")]
#[case::everything_after_a_full_reset(Style::new().with_color("red").unwrap().with_bold(true), "\x1b[32mOK\x1b[0m rest", "\x1b[31m\x1b[1m\x1b[32mOK\x1b[0m\x1b[31m\x1b[1m rest\x1b[22m\x1b[39m")]
#[case::not_after_a_code_set_after_the_reset(Style::new().with_background("blue").unwrap(), "a\x1b[0;42mb", "\x1b[44ma\x1b[0;42mb\x1b[49m")]
#[case::an_explicit_false_after_a_span(Style::new().with_bold(false), "a\x1b[1mb\x1b[22mc", "\x1b[22ma\x1b[1mb\x1b[22m\x1b[22mc")]
#[case::not_after_a_reset_that_cancels_the_attribute(Style::new().with_bold(true), "\x1b[22ma", "\x1b[1m\x1b[22ma\x1b[22m")]
#[case::not_after_a_reset_that_cancels_the_color(Style::new().with_color("red").unwrap(), "\x1b[39ma", "\x1b[31m\x1b[39ma\x1b[39m")]
#[case::after_a_basic_color_followed_by_an_attribute(Style::new().with_bold(true), "a\x1b[34;2mb\x1b[22mc", "\x1b[1ma\x1b[34;2mb\x1b[22m\x1b[1mc\x1b[22m")]
#[case::not_after_a_true_color_with_a_zero_component(Style::new().with_background("blue").unwrap(), "\x1b[48;2;255;0;0ma", "\x1b[44m\x1b[48;2;255;0;0ma\x1b[49m")]
fn testApplyRestoresItsAttributesAfterTheTextResetsThem(
    #[case] style: Style,
    #[case] text: &str,
    #[case] expected: &str,
) {
    assert_eq!(
        expected,
        String::from_utf8(style.apply(text.as_bytes())).unwrap()
    );
}

#[test]
fn testWithoutLayoutPropertiesStripsAllLayoutProperties() {
    let style = Style::new()
        .with_padding_array(&[2, 4])
        .unwrap()
        .with_border_array(&[1], None, None)
        .unwrap()
        .with_gap(2)
        .with_direction(Direction::Horizontal)
        .with_hidden(true)
        .with_cursor_shape(CursorShape::Block)
        .with_text_align(TextAlign::Center)
        .with_align(Align::Center)
        .with_vertical_align(VerticalAlign::Center)
        .with_flex(Some(1))
        .with_font(Some("big"))
        .with_color("red")
        .unwrap()
        .with_bold(true);
    let stripped = style.without_layout_properties();

    // Layout properties stripped
    assert!(stripped.get_padding().is_none());
    assert!(stripped.get_border().is_none());
    assert!(stripped.get_gap().is_none());
    assert!(stripped.get_direction().is_none());
    assert!(stripped.get_hidden().is_none());
    assert!(stripped.get_cursor_shape().is_none());
    assert!(stripped.get_text_align().is_none());
    assert!(stripped.get_align().is_none());
    assert!(stripped.get_vertical_align().is_none());
    assert!(stripped.get_flex().is_none());

    // Content and visual properties preserved
    assert_eq!(
        Color::named("red").unwrap().to_foreground_code(),
        stripped.get_color().unwrap().to_foreground_code()
    );
    assert_eq!(Some(true), stripped.get_bold());
    assert_eq!(Some("big"), stripped.get_font());
}

#[test]
fn testWithoutLayoutPropertiesPreservesApplyBehavior() {
    let style = Style::new()
        .with_padding_array(&[2])
        .unwrap()
        .with_gap(1)
        .with_color("red")
        .unwrap();
    let stripped = style.without_layout_properties();

    let original = style.apply(b"hello");
    let stripped_result = stripped.apply(b"hello");

    // Both should produce the same ANSI formatting (color codes)
    assert_eq!(original, stripped_result);
}

#[test]
fn testMergeAllEmpty() {
    let result = Style::merge_all([]);

    assert!(result.get_padding().is_none());
    assert!(result.get_bold().is_none());
    assert!(result.get_color().is_none());
}

#[test]
fn testMergeAllSingleStyle() {
    let style = Style::new().with_bold(true).with_color("red").unwrap();
    let result = Style::merge_all([&style]);

    assert_eq!(Some(true), result.get_bold());
    assert!(result.get_color().is_some());
}

#[test]
fn testMergeAllLaterOverridesEarlier() {
    let base = Style::new()
        .with_bold(true)
        .with_italic(true)
        .with_color("red")
        .unwrap();
    let r#override = Style::new().with_bold(false).with_color("blue").unwrap();

    let result = Style::merge_all([&base, &r#override]);

    assert_eq!(Some(false), result.get_bold());
    assert_eq!(Some(true), result.get_italic());
    // Color overridden from red to blue
    assert!(result.get_color().is_some());
}

#[test]
fn testMergeAllMergesDisjointProperties() {
    let a = Style::new()
        .with_padding(Padding::from_array(&[1, 2]).unwrap())
        .with_bold(true)
        .with_color("red")
        .unwrap()
        .with_direction(Direction::Horizontal)
        .with_gap(2)
        .with_align(Align::Center);
    let b = Style::new()
        .with_border(Border::from_array(&[1], None, None).unwrap())
        .with_italic(true)
        .with_background("blue")
        .unwrap()
        .with_max_columns(Some(80))
        .with_vertical_align(VerticalAlign::Bottom);

    let result = Style::merge_all([&a, &b]);

    // Properties from $a
    assert!(result.get_padding().is_some());
    assert_eq!(Some(true), result.get_bold());
    assert!(result.get_color().is_some());
    assert_eq!(Some(Direction::Horizontal), result.get_direction());
    assert_eq!(Some(2), result.get_gap());
    assert_eq!(Some(Align::Center), result.get_align());

    // Properties from $b
    assert!(result.get_border().is_some());
    assert_eq!(Some(true), result.get_italic());
    assert!(result.get_background().is_some());
    assert_eq!(Some(80), result.get_max_columns());
    assert_eq!(Some(VerticalAlign::Bottom), result.get_vertical_align());
}

#[test]
fn testMergeAllThreeStylesCascade() {
    let a = Style::new().with_bold(true).with_color("red").unwrap();
    let b = Style::new()
        .with_italic(true)
        .with_background("blue")
        .unwrap();
    let c = Style::new()
        .with_bold(false)
        .with_underline(true)
        .with_color("green")
        .unwrap();

    let result = Style::merge_all([&a, &b, &c]);

    // bold: true (a) → overridden to false (c)
    assert_eq!(Some(false), result.get_bold());
    // italic: from b, untouched
    assert_eq!(Some(true), result.get_italic());
    // underline: from c
    assert_eq!(Some(true), result.get_underline());
    // color: red (a) → overridden to green (c)
    assert!(result.get_color().is_some());
    // background: from b
    assert!(result.get_background().is_some());
}

#[test]
fn testMergeAllPreservesAllProperties() {
    let style = Style::new()
        .with_padding(Padding::from_array(&[1]).unwrap())
        .with_border(Border::from_array(&[1], None, None).unwrap())
        .with_background("#ff0000")
        .unwrap()
        .with_color("#00ff00")
        .unwrap()
        .with_bold(true)
        .with_dim(true)
        .with_italic(true)
        .with_strikethrough(true)
        .with_underline(true)
        .with_reverse(true)
        .with_direction(Direction::Horizontal)
        .with_gap(3)
        .with_hidden(true)
        .with_cursor_shape(CursorShape::Block)
        .with_text_align(TextAlign::Center)
        .with_font(Some("big"))
        .with_max_columns(Some(80))
        .with_align(Align::Right)
        .with_vertical_align(VerticalAlign::Center)
        .with_flex(Some(2));

    // Merge with an empty style; all properties should survive
    let empty = Style::new();
    let result = Style::merge_all([&empty, &style]);

    assert!(result.get_padding().is_some());
    assert!(result.get_border().is_some());
    assert!(result.get_background().is_some());
    assert!(result.get_color().is_some());
    assert_eq!(Some(true), result.get_bold());
    assert_eq!(Some(true), result.get_dim());
    assert_eq!(Some(true), result.get_italic());
    assert_eq!(Some(true), result.get_strikethrough());
    assert_eq!(Some(true), result.get_underline());
    assert_eq!(Some(true), result.get_reverse());
    assert_eq!(Some(Direction::Horizontal), result.get_direction());
    assert_eq!(Some(3), result.get_gap());
    assert_eq!(Some(true), result.get_hidden());
    assert!(result.get_cursor_shape().is_some());
    assert_eq!(Some(TextAlign::Center), result.get_text_align());
    assert_eq!(Some("big"), result.get_font());
    assert_eq!(Some(80), result.get_max_columns());
    assert_eq!(Some(Align::Right), result.get_align());
    assert_eq!(Some(VerticalAlign::Center), result.get_vertical_align());
    assert_eq!(Some(2), result.get_flex());
}
