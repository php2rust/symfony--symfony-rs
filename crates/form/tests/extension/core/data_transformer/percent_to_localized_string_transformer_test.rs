//! Port of PercentToLocalizedStringTransformerTest.php.
//!
//! `IntlTestHelper::requireFullIntl()` passes: the formatter has the full
//! locale data. The `intl.use_exceptions` and `intl.error_level` settings
//! have no Rust counterpart: a parse error is always an error code, which
//! the transformer turns into a `TransformationFailedException`.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/PercentToLocalizedStringTransformerTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::{Number, NumberFormatter};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::PercentToLocalizedStringTransformer;
use rstest::rstest;

use crate::common::{assert_equals, assert_exception};

/// `setUp()`.
fn set_up() {
    Locale::set_default("en");
}

/// `new PercentToLocalizedStringTransformer($scale, $type, ROUND_HALFUP,
/// $html5Format)`.
fn half_up(
    scale: Option<i64>,
    ty: Option<&str>,
    html5_format: Option<bool>,
) -> Result<PercentToLocalizedStringTransformer, Error> {
    PercentToLocalizedStringTransformer::new(
        scale,
        ty,
        Some(NumberFormatter::ROUND_HALFUP),
        html5_format,
    )
}

/// `$this->expectExceptionMessage($message)` with
/// `TransformationFailedException`.
#[track_caller]
fn assert_failed_with<T: std::fmt::Debug>(message: &str, result: Result<T, Error>) {
    match result {
        Err(error) => {
            assert!(
                error.is_a("Symfony\\Component\\Form\\Exception\\TransformationFailedException")
            );
            assert!(error.message.contains(message), "{}", error.message);
        }
        Ok(value) => panic!("expected an exception, got {value:?}"),
    }
}

/// `assertEquals($expected, $transformer->transform($value))` for each
/// pair.
#[track_caller]
fn assert_transforms(
    transformer: &PercentToLocalizedStringTransformer,
    pairs: &[(&str, Value)],
) -> Result<(), Error> {
    for (expected, value) in pairs {
        assert_equals(&Value::from(*expected), &transformer.transform(value)?);
    }
    Ok(())
}

/// `assertEquals($expected, $transformer->reverseTransform($text))` for
/// each pair.
#[track_caller]
fn assert_reverses(
    transformer: &PercentToLocalizedStringTransformer,
    pairs: &[(Value, &str)],
) -> Result<(), Error> {
    for (expected, text) in pairs {
        assert_equals(
            expected,
            &transformer.reverse_transform(&Value::from(*text))?,
        );
    }
    Ok(())
}

#[test]
fn testTransform() -> Result<(), Error> {
    set_up();
    let transformer = half_up(None, None, None)?;
    assert_transforms(
        &transformer,
        &[
            ("10", Value::Float(0.1)),
            ("15", Value::Float(0.15)),
            ("12", Value::Float(0.1234)),
            ("200", Value::Int(2)),
        ],
    )
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    set_up();
    assert_transforms(&half_up(None, None, None)?, &[("", Value::Null)])
}

#[test]
fn testTransformWithInteger() -> Result<(), Error> {
    set_up();
    assert_transforms(
        &half_up(None, Some("integer"), None)?,
        &[
            ("0", Value::Float(0.1)),
            ("1", Value::Int(1)),
            ("15", Value::Int(15)),
            ("16", Value::Float(15.9)),
        ],
    )
}

#[test]
fn testTransformWithScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    assert_transforms(
        &half_up(Some(2), None, None)?,
        &[("12,34", Value::Float(0.1234))],
    )
}

#[test]
fn testReverseTransformWithScaleAndImplicitRounding() -> Result<(), Error> {
    set_up();
    let transformer = PercentToLocalizedStringTransformer::new(
        Some(2),
        Some(PercentToLocalizedStringTransformer::FRACTIONAL),
        None,
        None,
    )?;
    assert_reverses(&transformer, &[(Value::Float(0.0123), "1.23456")])
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    set_up();
    assert_reverses(
        &half_up(None, None, None)?,
        &[
            (Value::Float(0.1), "10"),
            (Value::Float(0.15), "15"),
            (Value::Float(0.12), "12"),
            (Value::Int(2), "200"),
        ],
    )
}

/// `assertSame($expected, $transformer->reverseTransform($text))`.
#[track_caller]
fn assert_reverses_to(
    expected: &Value,
    transformer: &PercentToLocalizedStringTransformer,
    text: &str,
) -> Result<(), Error> {
    let actual = transformer.reverse_transform(&Value::from(text))?;
    assert!(expected.identical(&actual), "{text}: {actual:?}");
    Ok(())
}

/// `new PercentToLocalizedStringTransformer($scale, $type)`.
fn transformer(
    scale: Option<i64>,
    ty: Option<&str>,
) -> Result<PercentToLocalizedStringTransformer, Error> {
    PercentToLocalizedStringTransformer::new(scale, ty, None, None)
}

#[test]
fn testReverseTransformWithNegativeExponent() -> Result<(), Error> {
    set_up();
    assert_reverses_to(
        &Value::Float(0.0001),
        &transformer(Some(4), Some("fractional"))?,
        "1e-2",
    )?;
    assert_reverses_to(
        &Value::Float(0.01),
        &transformer(Some(2), Some("integer"))?,
        "1E-2",
    )
}

/// `reverseTransformWithRoundingProvider()`.
#[expect(clippy::too_many_lines, reason = "the data provider\'s rows")]
fn reverse_transform_with_rounding() -> Vec<(Option<&'static str>, i64, &'static str, Value, i32)> {
    vec![
        // towards positive infinity (1.6 -> 2, -1.6 -> -1)
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(35),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(35),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.5),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.5),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.35),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.35),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.035),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.035),
            NumberFormatter::ROUND_CEILING,
        ),
        // towards negative infinity (1.6 -> 1, -1.6 -> -2)
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(34),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(34),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.4),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.4),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.34),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.34),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.034),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.034),
            NumberFormatter::ROUND_FLOOR,
        ),
        // away from zero (1.6 -> 2, -1.6 -> 2)
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(35),
            NumberFormatter::ROUND_UP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(35),
            NumberFormatter::ROUND_UP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.5),
            NumberFormatter::ROUND_UP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.5),
            NumberFormatter::ROUND_UP,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.35),
            NumberFormatter::ROUND_UP,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.35),
            NumberFormatter::ROUND_UP,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.035),
            NumberFormatter::ROUND_UP,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.035),
            NumberFormatter::ROUND_UP,
        ),
        // towards zero (1.6 -> 1, -1.6 -> -1)
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(34),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(34),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.4),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.4),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            2,
            "37.37",
            Value::Float(37.37),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            2,
            "2.01",
            Value::Float(2.01),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.34),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.34),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.034),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.034),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            2,
            "37.37",
            Value::Float(0.3737),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            2,
            "2.01",
            Value::Float(0.0201),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            2,
            "1234567890123.45",
            Value::Float(1_234_567_890_123.45),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            None,
            2,
            "1234567890123.45",
            Value::Float(12_345_678_901.234_5),
            NumberFormatter::ROUND_DOWN,
        ),
        // round halves (.5) to the next even number
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.6",
            Value::Int(35),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(34),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(34),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "33.5",
            Value::Int(34),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "32.5",
            Value::Int(32),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.46",
            Value::Float(3.5),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.35",
            Value::Float(3.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.25",
            Value::Float(3.2),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            0,
            "34.6",
            Value::Float(0.35),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.34),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.34),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            0,
            "33.5",
            Value::Float(0.34),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            0,
            "32.5",
            Value::Float(0.32),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            1,
            "3.46",
            Value::Float(0.035),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.034),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.034),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            1,
            "3.35",
            Value::Float(0.034),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            None,
            1,
            "3.25",
            Value::Float(0.032),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        // round halves (.5) away from zero
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.6",
            Value::Int(35),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(35),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(34),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.46",
            Value::Float(3.5),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.5),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.4),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            0,
            "34.6",
            Value::Float(0.35),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.35),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.34),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            1,
            "3.46",
            Value::Float(0.035),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.035),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.034),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            2,
            "1234567890123.45",
            Value::Float(1_234_567_890_123.45),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            2,
            "60000000000000.00",
            Value::Float(60_000_000_000_000.0),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            None,
            2,
            "1234567890123.45",
            Value::Float(12_345_678_901.234_5),
            NumberFormatter::ROUND_HALFUP,
        ),
        // round halves (.5) towards zero
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.6",
            Value::Int(35),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.5",
            Value::Int(34),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            0,
            "34.4",
            Value::Int(34),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.46",
            Value::Float(3.5),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.45",
            Value::Float(3.4),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Some(PercentToLocalizedStringTransformer::INTEGER),
            1,
            "3.44",
            Value::Float(3.4),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            None,
            0,
            "34.6",
            Value::Float(0.35),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            None,
            0,
            "34.5",
            Value::Float(0.34),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            None,
            0,
            "34.4",
            Value::Float(0.34),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            None,
            1,
            "3.46",
            Value::Float(0.035),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            None,
            1,
            "3.45",
            Value::Float(0.034),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            None,
            1,
            "3.44",
            Value::Float(0.034),
            NumberFormatter::ROUND_HALFDOWN,
        ),
    ]
}

#[test]
fn testReverseTransformWithRounding() -> Result<(), Error> {
    set_up();
    for (ty, scale, input, output, rounding_mode) in reverse_transform_with_rounding() {
        let transformer =
            PercentToLocalizedStringTransformer::new(Some(scale), ty, Some(rounding_mode), None)?;
        let actual = transformer.reverse_transform(&Value::from(input))?;
        assert!(
            output.identical(&actual),
            "{ty:?} {scale} {input} {rounding_mode}: {actual:?}"
        );
    }
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    set_up();
    let transformer = half_up(None, None, None)?;
    assert!(matches!(
        transformer.reverse_transform(&Value::from(""))?,
        Value::Null
    ));
    Ok(())
}

#[test]
fn testReverseTransformWithInteger() -> Result<(), Error> {
    set_up();
    assert_reverses(
        &half_up(None, Some("integer"), None)?,
        &[
            (Value::Int(10), "10"),
            (Value::Int(15), "15"),
            (Value::Int(12), "12"),
            (Value::Int(200), "200"),
        ],
    )
}

#[test]
fn testReverseTransformBigInt() -> Result<(), Error> {
    set_up();
    let integer = transformer(Some(0), Some("integer"))?;
    for (expected, text) in [
        (i64::MAX, "9223372036854775807"),
        (i64::MIN, "-9223372036854775808"),
        (9_223_372_036_854_774_785, "9223372036854774785"),
        (9_223_372_036_854_774_784, "9223372036854774784.0"),
        (-9_223_372_036_854_774_784, "-9223372036854774784.0"),
    ] {
        assert_reverses_to(&Value::Int(expected), &integer, text)?;
    }
    assert_reverses_to(
        &Value::Float(12_345_678_901_234.56),
        &transformer(None, None)?,
        "1234567890123456",
    )?;
    assert_reverses_to(
        &Value::Float(9_223_372_036_854_775_808.0),
        &transformer(Some(2), Some("integer"))?,
        "9223372036854775808.0",
    )
}

#[rstest]
#[case("9223372036854775807.0")]
#[case("9223372036854775808.0")]
#[case("-9223372036854775809.0")]
fn testReverseTransformDisallowsIntegerOverflow(#[case] value: &str) -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        transformer(Some(0), Some("integer"))?.reverse_transform(&Value::from(value)),
    );
    Ok(())
}

#[rstest]
fn testReverseTransformDisallowsNaN(
    #[values("NaN", "nan", "NAN", "-NaN")] value: &str,
) -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        transformer(None, None)?.reverse_transform(&Value::from(value)),
    );
    Ok(())
}

#[rstest]
#[case(None, None, "1.0e400")]
#[case(Some(2), Some("integer"), "-1.0e400")]
fn testReverseTransformDisallowsInfinity(
    #[case] scale: Option<i64>,
    #[case] ty: Option<&str>,
    #[case] value: &str,
) -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        transformer(scale, ty)?.reverse_transform(&Value::from(value)),
    );
    Ok(())
}

#[test]
fn testReverseTransformWithScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    assert_reverses(
        &half_up(Some(2), None, None)?,
        &[(Value::Float(0.1234), "12,34")],
    )
}

#[test]
fn testTransformExpectsNumeric() -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        half_up(None, None, None)?.transform(&Value::from("foo")),
    );
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        half_up(None, None, None)?.reverse_transform(&Value::Int(1)),
    );
    Ok(())
}

/// `1234.5` for each text.
fn all_1234_5(texts: &[&'static str]) -> Vec<(Value, &'static str)> {
    texts
        .iter()
        .map(|text| (Value::Float(1234.5), *text))
        .collect()
}

/// `reverseTransform($text)` of `new PercentToLocalizedStringTransformer(1,
/// 'integer', ROUND_HALFUP)` in `locale` fails.
#[track_caller]
fn assert_integer_fails(locale: &str, text: &str) -> Result<(), Error> {
    set_up();
    Locale::set_default(locale);
    assert_exception(
        "TransformationFailedException",
        half_up(Some(1), Some("integer"), None)?.reverse_transform(&Value::from(text)),
    );
    Ok(())
}

#[test]
fn testDecimalSeparatorMayBeDotIfGroupingSeparatorIsNotDot() -> Result<(), Error> {
    set_up();
    Locale::set_default("fr");
    let transformer = half_up(Some(1), Some("integer"), None)?;
    // completely valid format, accept dots, omit group separator
    assert_reverses(
        &transformer,
        &all_1234_5(&["1 234,5", "1 234.5", "1234,5", "1234.5"]),
    )
}

#[test]
fn testDecimalSeparatorMayNotBeDotIfGroupingSeparatorIsDot() -> Result<(), Error> {
    assert_integer_fails("de_DE", "1.234.5")
}

#[test]
fn testDecimalSeparatorMayNotBeDotIfGroupingSeparatorIsDotWithNoGroupSep() -> Result<(), Error> {
    assert_integer_fails("de_DE", "1234.5")
}

#[test]
fn testDecimalSeparatorMayBeDotIfGroupingSeparatorIsDotButNoGroupingUsed() -> Result<(), Error> {
    set_up();
    Locale::set_default("fr");
    let transformer = half_up(Some(1), Some("integer"), None)?;
    assert_reverses(&transformer, &all_1234_5(&["1234,5", "1234.5"]))
}

#[test]
fn testDecimalSeparatorMayBeCommaIfGroupingSeparatorIsNotComma() -> Result<(), Error> {
    set_up();
    Locale::set_default("bg");
    let transformer = half_up(Some(1), Some("integer"), None)?;
    // completely valid format, accept commas, omit group separator
    assert_reverses(
        &transformer,
        &all_1234_5(&["1 234.5", "1 234,5", "1234.5", "1234,5"]),
    )
}

#[test]
fn testDecimalSeparatorMayNotBeCommaIfGroupingSeparatorIsComma() -> Result<(), Error> {
    assert_integer_fails("en", "1,234,5")
}

#[test]
fn testDecimalSeparatorMayNotBeCommaIfGroupingSeparatorIsCommaWithNoGroupSep() -> Result<(), Error>
{
    assert_integer_fails("en", "1234,5")
}

/// `PercentToLocalizedStringTransformerWithoutGrouping::getNumberFormatter()`.
fn without_grouping() -> Result<NumberFormatter, php2rs_compatibility_tools::intl_format::Error> {
    let mut formatter =
        NumberFormatter::new(Some(&Locale::get_default()), NumberFormatter::DECIMAL)?;
    formatter.set_attribute(NumberFormatter::GROUPING_USED, Number::Int(0))?;
    Ok(formatter)
}

#[test]
fn testDecimalSeparatorMayBeCommaIfGroupingSeparatorIsCommaButNoGroupingUsed() -> Result<(), Error>
{
    set_up();
    let transformer =
        half_up(Some(1), Some("integer"), None)?.with_number_formatter(without_grouping);
    assert_reverses(&transformer, &all_1234_5(&["1234,5", "1234.5"]))
}

#[test]
fn testReverseTransformDisallowsLeadingExtraCharacters() -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        half_up(None, None, None)?.reverse_transform(&Value::from("foo123")),
    );
    Ok(())
}

/// `reverseTransform($text)` in `locale` fails with `message`.
#[track_caller]
fn assert_fails_with(locale: &str, text: &str, message: &str) -> Result<(), Error> {
    set_up();
    Locale::set_default(locale);
    assert_failed_with(
        message,
        half_up(None, None, None)?.reverse_transform(&Value::from(text)),
    );
    Ok(())
}

#[test]
fn testReverseTransformDisallowsCenteredExtraCharacters() -> Result<(), Error> {
    assert_fails_with(
        "en",
        "12foo3",
        "The number contains unrecognized characters: \"foo3\"",
    )
}

#[test]
fn testReverseTransformDisallowsCenteredExtraCharactersMultibyte() -> Result<(), Error> {
    assert_fails_with(
        "ru",
        "12\u{a0}345,67foo8",
        "The number contains unrecognized characters: \"foo8\"",
    )
}

#[test]
fn testReverseTransformDisallowsTrailingExtraCharacters() -> Result<(), Error> {
    assert_fails_with(
        "en",
        "123foo",
        "The number contains unrecognized characters: \"foo\"",
    )
}

#[test]
fn testReverseTransformDisallowsTrailingExtraCharactersMultibyte() -> Result<(), Error> {
    assert_fails_with(
        "ru",
        "12\u{a0}345,678foo",
        "The number contains unrecognized characters: \"foo\"",
    )
}

#[test]
fn testReverseTransformDisallowsOneTrailingExtraCharacterAfterSpaces() -> Result<(), Error> {
    assert_fails_with(
        "ru",
        "12 345,678f",
        "The number contains unrecognized characters: \"f\"",
    )
}

#[test]
fn testTransformForHtml5Format() -> Result<(), Error> {
    set_up();
    let transformer = half_up(None, None, Some(true))?;
    Locale::set_default("de_CH");
    assert_transforms(
        &transformer,
        &[
            ("10", Value::Float(0.104)),
            ("11", Value::Float(0.105)),
            ("200000", Value::Int(2000)),
        ],
    )
}

#[test]
fn testTransformForHtml5FormatWithInteger() -> Result<(), Error> {
    set_up();
    let transformer = half_up(None, Some("integer"), Some(true))?;
    Locale::set_default("de_CH");
    assert_transforms(
        &transformer,
        &[("0", Value::Float(0.1)), ("1234", Value::Int(1234))],
    )
}

#[test]
fn testTransformForHtml5FormatWithScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_CH");
    let transformer = half_up(Some(2), None, Some(true))?;
    assert_transforms(&transformer, &[("12.34", Value::Float(0.1234))])
}

#[test]
fn testReverseTransformForHtml5Format() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_CH");
    let transformer = half_up(None, None, Some(true))?;
    assert_reverses(
        &transformer,
        &[
            // rounded up, for 2 decimals
            (Value::Float(0.02), "1.5"),
            (Value::Float(0.15), "15"),
            (Value::Int(2000), "200000"),
        ],
    )
}

#[test]
fn testReverseTransformForHtml5FormatWithInteger() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_CH");
    let transformer = half_up(None, Some("integer"), Some(true))?;
    assert_reverses(
        &transformer,
        &[
            (Value::Int(10), "10"),
            (Value::Int(15), "15"),
            (Value::Int(12), "12"),
            (Value::Int(200), "200"),
        ],
    )
}

#[test]
fn testReverseTransformForHtml5FormatWithScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_CH");
    let transformer = half_up(Some(2), None, Some(true))?;
    assert_reverses(&transformer, &[(Value::Float(0.1234), "12.34")])
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithErrorLevel() -> Result<(), Error> {
    set_up();
    assert_exception(
        "TransformationFailedException",
        half_up(None, None, None)?.reverse_transform(&Value::from("invalid_number")),
    );
    Ok(())
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithExceptions() -> Result<(), Error> {
    testReverseTransformWrapsIntlErrorsWithErrorLevel()
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithExceptionsAndErrorLevel() -> Result<(), Error> {
    testReverseTransformWrapsIntlErrorsWithErrorLevel()
}
