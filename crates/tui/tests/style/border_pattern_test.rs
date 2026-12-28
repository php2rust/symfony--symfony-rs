//! Upstream: symfony/tui Tests/Style/BorderPatternTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::style::border_pattern::{self, BorderPattern};
use php2rs_rustfony_tui::style::{Color, Style};
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains};

#[rstest]
#[case::none(border_pattern::NONE, None, true)]
#[case::normal(border_pattern::NORMAL, Some(BorderPattern::normal()), false)]
#[case::rounded(border_pattern::ROUNDED, Some(BorderPattern::rounded()), false)]
#[case::double(border_pattern::DOUBLE, Some(BorderPattern::double()), false)]
#[case::tall(border_pattern::TALL, Some(BorderPattern::tall()), false)]
#[case::wide(border_pattern::WIDE, Some(BorderPattern::wide()), false)]
#[case::tall_medium(border_pattern::TALL_MEDIUM, Some(BorderPattern::tall_medium()), false)]
#[case::wide_medium(border_pattern::WIDE_MEDIUM, Some(BorderPattern::wide_medium()), false)]
#[case::tall_large(border_pattern::TALL_LARGE, Some(BorderPattern::tall_large()), false)]
#[case::wide_large(border_pattern::WIDE_LARGE, Some(BorderPattern::wide_large()), false)]
fn testFromNameReturnsExpectedCharsAndIsNone(
    #[case] name: &str,
    #[case] from_method: Option<BorderPattern>,
    #[case] is_none: bool,
) {
    let from_name = BorderPattern::from_name(name).unwrap();

    if let Some(from_method) = from_method {
        assert_eq!(from_method.get_chars(), from_name.get_chars());
        assert_eq!(from_method.get_strategies(), from_name.get_strategies());
    }

    assert_eq!(is_none, from_name.is_none());
}

#[test]
fn testFromNameThrowsOnUnknown() {
    assert!(matches!(
        BorderPattern::from_name("unknown"),
        Err(Exception::InvalidArgument(_))
    ));
}

#[rstest]
#[case::strategy_2(2)]
#[case::strategy_3(3)]
fn testReverseVideoStrategiesEmitReverseVideoAnsi(#[case] strategy: i64) {
    let pattern = BorderPattern::default();
    let outer_style = Style::new();
    let inner_style = Style::new().with_background("blue").unwrap();

    let result = pattern.apply_border_segment(
        "▊",
        strategy,
        &outer_style,
        &inner_style,
        Some(&Color::from_value("white").unwrap()),
    );

    assert_contains("\x1b[7m", &result);
    assert_contains("\x1b[27m", &result);
}

#[rstest]
#[case::strategy_0_default(0)]
#[case::strategy_1(1)]
fn testNonReverseVideoStrategiesDoNotEmitReverseVideoAnsi(#[case] strategy: i64) {
    let pattern = BorderPattern::default();
    let outer_style = Style::new();
    let inner_style = Style::new().with_background("blue").unwrap();

    let result = pattern.apply_border_segment(
        "│",
        strategy,
        &outer_style,
        &inner_style,
        Some(&Color::from_value("white").unwrap()),
    );

    assert_not_contains("\x1b[7m", &result);
}

#[rstest]
#[case::strategy_2(2)]
#[case::strategy_3(3)]
fn testNullBorderColorInStrategy2And3GoesToForegroundSlot(#[case] strategy: i64) {
    let pattern = BorderPattern::default();
    let outer_style = Style::new();
    let inner_style = Style::new().with_background("blue").unwrap();

    let result = pattern.apply_border_segment("▊", strategy, &outer_style, &inner_style, None);

    assert_contains(Color::reset_foreground(), &result);
}

#[test]
fn testNullOuterBackgroundInStrategy2GoesToBackgroundSlot() {
    let pattern = BorderPattern::default();
    let outer_style = Style::new();
    let inner_style = Style::new();

    let result = pattern.apply_border_segment(
        "▊",
        2,
        &outer_style,
        &inner_style,
        Some(&Color::from_value("white").unwrap()),
    );

    assert_contains(Color::reset_background(), &result);
}

#[test]
fn testStrategy2WithExplicitColorsProducesCorrectAnsiCodes() {
    let pattern = BorderPattern::default();
    let outer_style = Style::new().with_background("black").unwrap();
    let inner_style = Style::new();
    let border_color = Color::from_value("white").unwrap();

    let result =
        pattern.apply_border_segment("▊", 2, &outer_style, &inner_style, Some(&border_color));

    assert_contains(border_color.to_foreground_code(), &result);
    assert_contains(
        Color::from_value("black").unwrap().to_background_code(),
        &result,
    );
    assert_contains("\x1b[7m", &result);
    assert_contains("\x1b[27m", &result);
}

#[test]
fn testStrategy3WithExplicitColorsProducesCorrectAnsiCodes() {
    let pattern = BorderPattern::default();
    let outer_style = Style::new();
    let inner_style = Style::new().with_background("blue").unwrap();
    let border_color = Color::from_value("white").unwrap();

    let result =
        pattern.apply_border_segment("▊", 3, &outer_style, &inner_style, Some(&border_color));

    assert_contains(border_color.to_foreground_code(), &result);
    assert_contains(
        Color::from_value("blue").unwrap().to_background_code(),
        &result,
    );
    assert_contains("\x1b[7m", &result);
    assert_contains("\x1b[27m", &result);
}
