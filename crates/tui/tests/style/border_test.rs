//! Upstream: symfony/tui Tests/Style/BorderTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::style::border_pattern::{self, BorderPattern};
use php2rs_rustfony_tui::style::{Border, Color, ColorValue, PatternValue, Style};
use rstest::rstest;

use crate::support::assert_contains;

#[expect(
    clippy::unnecessary_wraps,
    reason = "fills the nullable arguments of the PHP signatures"
)]
fn pattern(name: &str) -> Option<PatternValue> {
    Some(name.into())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "fills the nullable arguments of the PHP signatures"
)]
fn color(color: &str) -> Option<ColorValue> {
    Some(color.into())
}

fn lines(lines: &[&str]) -> Vec<Vec<u8>> {
    lines.iter().map(|l| l.as_bytes().to_vec()).collect()
}

#[test]
fn testNegativeValuesClampedToZero() {
    let border = Border::new(-5, -3, -1, -2, None, None).unwrap();

    assert_eq!(0, border.top);
    assert_eq!(0, border.right);
    assert_eq!(0, border.bottom);
    assert_eq!(0, border.left);
}

#[rstest]
#[case::_1_element_all_sides(&[3], 3, 3, 3, 3)]
#[case::_2_elements_y_x(&[1, 2], 1, 2, 1, 2)]
#[case::_3_elements_top_x_bottom(&[1, 2, 3], 1, 2, 3, 2)]
#[case::_4_elements_top_right_bottom_left(&[1, 2, 3, 4], 1, 2, 3, 4)]
fn testFromArray(
    #[case] input: &[i64],
    #[case] top: i64,
    #[case] right: i64,
    #[case] bottom: i64,
    #[case] left: i64,
) {
    let border = Border::from_array(input, None, None).unwrap();

    assert_eq!(top, border.top);
    assert_eq!(right, border.right);
    assert_eq!(bottom, border.bottom);
    assert_eq!(left, border.left);
}

#[test]
fn testFromBorderInstance() {
    let original = Border::new(1, 2, 3, 4, None, None).unwrap();
    let result = Border::from_border(&original, None, None).unwrap();

    assert_eq!(original, result);
}

#[test]
fn testFromBorderInstanceWithPattern() {
    let original = Border::new(1, 2, 3, 4, None, None).unwrap();
    let result = Border::from_border(&original, pattern(border_pattern::ROUNDED), None).unwrap();

    assert_ne!(original, result);
    assert_eq!(1, result.top);
    assert_eq!(2, result.right);
    assert_eq!(3, result.bottom);
    assert_eq!(4, result.left);
    assert_eq!(
        BorderPattern::rounded().get_chars(),
        result.pattern.get_chars()
    );
}

#[test]
fn testFromBorderInstanceWithColor() {
    let original = Border::new(1, 2, 3, 4, None, None).unwrap();
    let result = Border::from_border(&original, None, color("#ff0000")).unwrap();

    assert_ne!(original, result);
    assert_eq!(1, result.top);
    assert_eq!(2, result.right);
    assert_eq!(3, result.bottom);
    assert_eq!(4, result.left);
    assert_eq!(
        Color::from_value("#ff0000").unwrap().to_rgb(),
        result.color.unwrap().to_rgb()
    );
}

#[rstest]
#[case::empty_array(&[])]
#[case::_5_elements(&[1, 2, 3, 4, 5])]
fn testFromInvalidArray(#[case] input: &[i64]) {
    assert!(matches!(
        Border::from_array(input, None, None),
        Err(Exception::InvalidArgument(_))
    ));
}

#[rstest]
#[case::all_5(Border::all(5, None, None).unwrap(), 5, 5, 5, 5)]
#[case::xy_3_1(Border::xy(3, 1, None, None).unwrap(), 1, 3, 1, 3)]
#[case::xy_5_default_y(Border::xy(5, 0, None, None).unwrap(), 0, 5, 0, 5)]
fn testFactoryMethods(
    #[case] border: Border,
    #[case] top: i64,
    #[case] right: i64,
    #[case] bottom: i64,
    #[case] left: i64,
) {
    assert_eq!(top, border.top);
    assert_eq!(right, border.right);
    assert_eq!(bottom, border.bottom);
    assert_eq!(left, border.left);
}

#[rstest]
#[case::from_with_pattern_and_color(
    Border::from_array(&[1], pattern(border_pattern::ROUNDED), color("#ff0000")).unwrap(),
    1, 1, 1, 1,
    BorderPattern::rounded(),
    "#ff0000",
)]
#[case::all_with_pattern_and_color(
    Border::all(2, pattern(border_pattern::DOUBLE), color("#00ff00")).unwrap(),
    2, 2, 2, 2,
    BorderPattern::double(),
    "#00ff00",
)]
#[case::xy_with_pattern_and_color(
    Border::xy(3, 1, pattern(border_pattern::TALL), color("red")).unwrap(),
    1, 3, 1, 3,
    BorderPattern::tall(),
    "red",
)]
fn testFactoryWithPatternAndColor(
    #[case] border: Border,
    #[case] top: i64,
    #[case] right: i64,
    #[case] bottom: i64,
    #[case] left: i64,
    #[case] expected_chars: BorderPattern,
    #[case] expected_color: &str,
) {
    assert_eq!(top, border.top);
    assert_eq!(right, border.right);
    assert_eq!(bottom, border.bottom);
    assert_eq!(left, border.left);
    assert_eq!(expected_chars.get_chars(), border.pattern.get_chars());
    assert_eq!(
        Color::from_value(expected_color).unwrap().to_rgb(),
        border.color.unwrap().to_rgb()
    );
}

// --- wrapLines ---

#[rstest]
#[case::all_sides_1(Border::all(1, pattern(border_pattern::NONE), None).unwrap(), &["content"], 7, 3)]
#[case::no_border(Border::new(0, 0, 0, 0, pattern(border_pattern::NONE), None).unwrap(), &["line1", "line2"], 5, 2)]
#[case::top_only(Border::new(1, 0, 0, 0, pattern(border_pattern::NONE), None).unwrap(), &["content"], 7, 2)]
#[case::bottom_only(Border::new(0, 0, 1, 0, pattern(border_pattern::NONE), None).unwrap(), &["content"], 7, 2)]
#[case::multiple_top_rows(Border::new(3, 0, 0, 0, pattern(border_pattern::NONE), None).unwrap(), &["content"], 7, 4)]
#[case::multiple_bottom_rows(Border::new(0, 0, 2, 0, pattern(border_pattern::NONE), None).unwrap(), &["content"], 7, 3)]
#[case::empty_inner_lines(Border::all(1, pattern(border_pattern::NONE), None).unwrap(), &[], 5, 2)]
#[case::asymmetric_1_2_3_4(Border::new(1, 2, 3, 4, None, None).unwrap(), &["text"], 4, 5)]
#[case::zero_width_border(Border::all(0, pattern(border_pattern::ROUNDED), color("#ff0000")).unwrap(), &["line1", "line2"], 5, 2)]
fn testWrapLinesLineCount(
    #[case] border: Border,
    #[case] inner_lines: &[&str],
    #[case] width: i64,
    #[case] expected_count: usize,
) {
    let result = border.wrap_lines(&lines(inner_lines), width, &Style::new(), None);
    assert_eq!(expected_count, result.len());
}

#[rstest]
#[case::normal(border_pattern::NORMAL, "│", &["─"], &["─"])]
#[case::double(border_pattern::DOUBLE, "║", &["═"], &["═"])]
#[case::rounded(border_pattern::ROUNDED, "│", &["╭", "╮"], &["╰", "╯"])]
fn testWrapLinesWithPattern(
    #[case] name: &str,
    #[case] expected_side_char: &str,
    #[case] expected_top_chars: &[&str],
    #[case] expected_bottom_chars: &[&str],
) {
    let border = Border::all(1, pattern(name), None).unwrap();
    let inner_style = Style::new();

    let result = border.wrap_lines(&lines(&["hello"]), 5, &inner_style, None);

    assert_eq!(3, result.len());
    for char in expected_top_chars {
        assert_contains(char, &result[0]);
    }
    assert_contains(expected_side_char, &result[1]);
    assert_contains("hello", &result[1]);
    for char in expected_bottom_chars {
        assert_contains(char, &result[2]);
    }
}

#[test]
fn testWrapLinesWithOuterStyle() {
    let border = Border::all(1, None, None).unwrap();
    let inner_style = Style::new();
    let outer_style = Style::new();

    let result = border.wrap_lines(&lines(&["text"]), 4, &inner_style, Some(&outer_style));

    assert_eq!(3, result.len());
}

#[test]
fn testWrapLinesWithNoLeftRightBorder() {
    let border = Border::new(1, 0, 1, 0, None, None).unwrap();
    let inner_style = Style::new();

    let result = border.wrap_lines(&lines(&["content"]), 7, &inner_style, None);

    // 1 top + 1 content + 1 bottom = 3
    assert_eq!(3, result.len());
    // Middle row should contain content without left/right border chars
    assert_contains("content", &result[1]);
}

#[test]
fn testWrapLinesWithBorderColor() {
    let border = Border::all(1, pattern(border_pattern::NORMAL), color("#ff0000")).unwrap();
    let inner_style = Style::new();

    let result = border.wrap_lines(&lines(&["text"]), 4, &inner_style, None);

    assert_eq!(3, result.len());
    // The border color should be applied
    assert_contains("\x1b[38;2;255;0;0m", &result[0]);
}

#[test]
fn testWrapLinesUsesInnerStyleColorWhenNoBorderColor() {
    let border = Border::all(1, None, None).unwrap();
    let inner_style = Style::new().with_color("#00ff00").unwrap();

    let result = border.wrap_lines(&lines(&["text"]), 4, &inner_style, None);

    assert_eq!(3, result.len());
}

#[test]
fn testWrapLinesWithMultipleInnerLines() {
    let border = Border::all(1, None, None).unwrap();
    let inner_style = Style::new();

    let result = border.wrap_lines(&lines(&["line1", "line2", "line3"]), 5, &inner_style, None);

    // 1 top + 3 content + 1 bottom = 5
    assert_eq!(5, result.len());
    assert_contains("line1", &result[1]);
    assert_contains("line2", &result[2]);
    assert_contains("line3", &result[3]);
}

#[test]
fn testZeroWidthsPreservePatternAndColor() {
    let border = Border::all(0, pattern(border_pattern::ROUNDED), color("#ff0000")).unwrap();

    assert_eq!(
        BorderPattern::rounded().get_chars(),
        border.pattern.get_chars()
    );
    assert_eq!(
        Color::from_value("#ff0000").unwrap().to_rgb(),
        border.color.unwrap().to_rgb()
    );
}
