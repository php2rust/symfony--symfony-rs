//! Port of NumberToLocalizedStringTransformerTest.php.
//!
//! `IntlTestHelper::requireFullIntl()` passes: the formatter has the full
//! locale data. The `intl.use_exceptions` and `intl.error_level` settings
//! have no Rust counterpart: a parse error is always an error code, which
//! the transformer turns into a `TransformationFailedException`.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/NumberToLocalizedStringTransformerTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::NumberToLocalizedStringTransformer;

use crate::common::{assert_equals, assert_exception};

/// `setUp()`.
fn set_up() {
    Locale::set_default("en");
}

/// A scale of a data provider: an int.
fn scale(value: &Value) -> Option<i64> {
    match value {
        Value::Int(scale) => Some(*scale),
        _ => None,
    }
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

/// `provideTransformations()`.
fn transformations() -> Vec<(Value, Value, &'static str)> {
    vec![
        (Value::Null, Value::from(""), "de_AT"),
        (Value::from(""), Value::from(""), "de_AT"),
        (Value::Int(1), Value::from("1"), "de_AT"),
        (Value::Float(1.5), Value::from("1,5"), "de_AT"),
        (Value::Float(1234.5), Value::from("1234,5"), "de_AT"),
        (Value::Float(12345.912), Value::from("12345,912"), "de_AT"),
        (Value::Float(1234.5), Value::from("1234,5"), "ru"),
        (Value::Float(1234.5), Value::from("1234,5"), "fi"),
    ]
}

#[test]
fn testTransform() -> Result<(), Error> {
    set_up();
    for (from, to, locale) in transformations() {
        Locale::set_default(locale);
        let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
        assert!(
            to.identical(&transformer.transform(&from)?),
            "{from:?} {locale}"
        );
    }
    Ok(())
}

/// `provideTransformationsWithGrouping()`.
fn transformations_with_grouping() -> Vec<(Value, Value, &'static str)> {
    vec![
        (Value::Float(1234.5), Value::from("1.234,5"), "de_DE"),
        (Value::Float(12345.912), Value::from("12.345,912"), "de_DE"),
        (Value::Float(1234.5), Value::from("1 234,5"), "fr"),
        (Value::Float(1234.5), Value::from("1 234,5"), "ru"),
        (Value::Float(1234.5), Value::from("1 234,5"), "fi"),
    ]
}

#[test]
fn testTransformWithGrouping() -> Result<(), Error> {
    set_up();
    for (from, to, locale) in transformations_with_grouping() {
        Locale::set_default(locale);
        let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
        assert!(
            to.identical(&transformer.transform(&from)?),
            "{from:?} {locale}"
        );
    }
    Ok(())
}

#[test]
fn testTransformFollowsTheDefaultLocale() -> Result<(), Error> {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(Some(2), None, None, None);

    for (locale, expected) in [("en", "1234.50"), ("de_AT", "1234,50")] {
        Locale::set_default(locale);
        assert_eq!(
            Value::from(expected),
            transformer.transform(&Value::Float(1234.5))?
        );
    }
    Ok(())
}

#[test]
fn testTransformWithScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    let transformer = NumberToLocalizedStringTransformer::new(Some(2), None, None, None);
    assert_equals(
        &Value::from("1234,50"),
        &transformer.transform(&Value::Float(1234.5))?,
    );
    assert_equals(
        &Value::from("678,92"),
        &transformer.transform(&Value::Float(678.916))?,
    );
    Ok(())
}

/// `transformWithRoundingProvider()`.
#[expect(clippy::too_many_lines, reason = "the data provider\'s rows")]
fn transform_with_rounding() -> Vec<(Value, Value, Value, i32)> {
    vec![
        // towards positive infinity (1.6 -> 2, -1.6 -> -1)
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1235"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1235"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,5"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,5"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,4"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,4"),
            NumberFormatter::ROUND_CEILING,
        ),
        // towards negative infinity (1.6 -> 1, -1.6 -> -2)
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1235"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1235"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,4"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,4"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,5"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,5"),
            NumberFormatter::ROUND_FLOOR,
        ),
        // away from zero (1.6 -> 2, -1.6 -> 2)
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,5"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,5"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,5"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,5"),
            NumberFormatter::ROUND_UP,
        ),
        // towards zero (1.6 -> 1, -1.6 -> -1)
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,4"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,4"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,4"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,4"),
            NumberFormatter::ROUND_DOWN,
        ),
        // round halves (.5) to the next even number
        (
            Value::Int(0),
            Value::Float(1234.6),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(1233.5),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(1232.5),
            Value::from("1232"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.6),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(-1233.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::Float(-1232.5),
            Value::from("-1232"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(123.46),
            Value::from("123,5"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,4"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,4"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(123.35),
            Value::from("123,4"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(123.25),
            Value::from("123,2"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.46),
            Value::from("-123,5"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,4"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,4"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.35),
            Value::from("-123,4"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.25),
            Value::from("-123,2"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        // round halves (.5) away from zero
        (
            Value::Int(0),
            Value::Float(1234.6),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.6),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::Float(123.46),
            Value::from("123,5"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,5"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,4"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::Float(-123.46),
            Value::from("-123,5"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,5"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,4"),
            NumberFormatter::ROUND_HALFUP,
        ),
        // round halves (.5) towards zero
        (
            Value::Int(0),
            Value::Float(1234.6),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.6),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::Float(123.46),
            Value::from("123,5"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::Float(123.45),
            Value::from("123,4"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::Float(123.44),
            Value::from("123,4"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.46),
            Value::from("-123,5"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.45),
            Value::from("-123,4"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::Float(-123.44),
            Value::from("-123,4"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
    ]
}

#[test]
fn testTransformWithRounding() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    for (scale_value, input, output, rounding_mode) in transform_with_rounding() {
        let transformer = NumberToLocalizedStringTransformer::new(
            scale(&scale_value),
            None,
            Some(rounding_mode),
            None,
        );
        assert_equals(&output, &transformer.transform(&input)?);
    }
    Ok(())
}

#[test]
fn testTransformDoesNotRoundIfNoScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    let transformer = NumberToLocalizedStringTransformer::new(
        None,
        None,
        Some(NumberFormatter::ROUND_DOWN),
        None,
    );
    assert_equals(
        &Value::from("1234,547"),
        &transformer.transform(&Value::Float(1234.547))?,
    );
    Ok(())
}

#[test]
fn testTransformAppliesRoundingModeIfNoScale() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    let transform = |mode: Option<i32>| {
        NumberToLocalizedStringTransformer::new(None, None, mode, None)
            .transform(&Value::Float(1.0625))
    };
    assert!(Value::from("1,063").identical(&transform(None)?));
    assert!(Value::from("1,062").identical(&transform(Some(NumberFormatter::ROUND_HALFEVEN))?));
    assert!(Value::from("1,062").identical(&transform(Some(NumberFormatter::ROUND_DOWN))?));
    assert!(Value::from("1,063").identical(&transform(Some(NumberFormatter::ROUND_UP))?));
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    set_up();
    for (to, from, locale) in transformations() {
        Locale::set_default(locale);
        let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
        assert_equals(&to, &transformer.reverse_transform(&from)?);
    }
    Ok(())
}

#[test]
fn testReverseTransformWithGrouping() -> Result<(), Error> {
    set_up();
    for (to, from, locale) in transformations_with_grouping() {
        Locale::set_default(locale);
        let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
        assert_equals(&to, &transformer.reverse_transform(&from)?);
    }
    Ok(())
}

#[test]
fn testReverseTransformWithGroupingAndFixedSpaces() -> Result<(), Error> {
    set_up();
    Locale::set_default("ru");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert_equals(
        &Value::Float(1234.5),
        &transformer.reverse_transform(&Value::from("1\u{a0}234,5"))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformWithGroupingButWithoutGroupSeparator() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    // omit group separator
    assert_equals(
        &Value::Float(1234.5),
        &transformer.reverse_transform(&Value::from("1234,5"))?,
    );
    assert_equals(
        &Value::Float(12345.912),
        &transformer.reverse_transform(&Value::from("12345,912"))?,
    );
    Ok(())
}

/// `reverseTransformWithRoundingProvider()`.
#[expect(clippy::too_many_lines, reason = "the data provider\'s rows")]
fn reverse_transform_with_rounding() -> Vec<(Value, Value, Value, i32)> {
    vec![
        // towards positive infinity (1.6 -> 2, -1.6 -> -1)
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1235),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1235),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.5),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.5),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_CEILING,
        ),
        // towards negative infinity (1.6 -> 1, -1.6 -> -2)
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1235),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1235),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.4),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.4),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_FLOOR,
        ),
        // away from zero (1.6 -> 2, -1.6 -> 2)
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.5),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.5),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_UP,
        ),
        // towards zero (1.6 -> 1, -1.6 -> -1)
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.4),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.4),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(2),
            Value::from("37.37"),
            Value::Float(37.37),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Int(2),
            Value::from("2.01"),
            Value::Float(2.01),
            NumberFormatter::ROUND_DOWN,
        ),
        // round halves (.5) to the next even number
        (
            Value::Int(0),
            Value::from("1234,6"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("1233,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("1232,5"),
            Value::Int(1232),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,6"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("-1233,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(0),
            Value::from("-1232,5"),
            Value::Int(-1232),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("123,46"),
            Value::Float(123.5),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("123,35"),
            Value::Float(123.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("123,25"),
            Value::Float(123.2),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("-123,46"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("-123,35"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Int(1),
            Value::from("-123,25"),
            Value::Float(-123.2),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        // round halves (.5) away from zero
        (
            Value::Int(0),
            Value::from("1234,6"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::from("-1234,6"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::from("123,46"),
            Value::Float(123.5),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.5),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.4),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::from("-123,46"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_HALFUP,
        ),
        // round halves (.5) towards zero
        (
            Value::Int(0),
            Value::from("1234,6"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,6"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(0),
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::from("123,46"),
            Value::Float(123.5),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::from("123,45"),
            Value::Float(123.4),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::from("123,44"),
            Value::Float(123.4),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::from("-123,46"),
            Value::Float(-123.5),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::from("-123,45"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Int(1),
            Value::from("-123,44"),
            Value::Float(-123.4),
            NumberFormatter::ROUND_HALFDOWN,
        ),
    ]
}

#[test]
fn testReverseTransformWithRounding() -> Result<(), Error> {
    set_up();
    for (scale_value, input, output, rounding_mode) in reverse_transform_with_rounding() {
        let transformer = NumberToLocalizedStringTransformer::new(
            scale(&scale_value),
            None,
            Some(rounding_mode),
            None,
        );
        let actual = transformer.reverse_transform(&input)?;
        assert!(
            output.identical(&actual),
            "{input:?} {rounding_mode}: {actual:?}"
        );
    }
    Ok(())
}

#[test]
fn testReverseTransformDoesNotRoundIfNoScale() -> Result<(), Error> {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(
        None,
        None,
        Some(NumberFormatter::ROUND_DOWN),
        None,
    );
    assert_equals(
        &Value::Float(1234.547),
        &transformer.reverse_transform(&Value::from("1234,547"))?,
    );
    Ok(())
}

/// `assertEquals(1234.5, $transformer->reverseTransform($text))` for each
/// text.
#[track_caller]
fn assert_all_1234_5(
    transformer: &NumberToLocalizedStringTransformer,
    texts: &[&str],
) -> Result<(), Error> {
    for text in texts {
        assert_equals(
            &Value::Float(1234.5),
            &transformer.reverse_transform(&Value::from(*text))?,
        );
    }
    Ok(())
}

#[test]
fn testDecimalSeparatorMayBeDotIfGroupingSeparatorIsNotDot() -> Result<(), Error> {
    set_up();
    Locale::set_default("fr");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    // completely valid format, accept dots, omit group separator
    assert_all_1234_5(&transformer, &["1 234,5", "1 234.5", "1234,5", "1234.5"])
}

#[test]
fn testDecimalSeparatorMayNotBeDotIfGroupingSeparatorIsDot() {
    set_up();
    Locale::set_default("de_DE");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from("1.234.5")),
    );
}

#[test]
fn testDecimalSeparatorMayNotBeDotIfGroupingSeparatorIsDotWithNoGroupSep() {
    set_up();
    Locale::set_default("de_DE");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from("1234.5")),
    );
}

#[test]
fn testDecimalSeparatorMayBeDotIfGroupingSeparatorIsDotButNoGroupingUsed() -> Result<(), Error> {
    set_up();
    Locale::set_default("fr");
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_all_1234_5(&transformer, &["1234,5", "1234.5"])
}

#[test]
fn testDecimalSeparatorMayBeCommaIfGroupingSeparatorIsNotComma() -> Result<(), Error> {
    set_up();
    Locale::set_default("bg");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    // completely valid format, accept commas, omit group separator
    assert_all_1234_5(&transformer, &["1 234.5", "1 234,5", "1234.5", "1234,5"])
}

#[test]
fn testDecimalSeparatorMayNotBeCommaIfGroupingSeparatorIsComma() {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from("1,234,5")),
    );
}

#[test]
fn testDecimalSeparatorMayNotBeCommaIfGroupingSeparatorIsCommaWithNoGroupSep() {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from("1234,5")),
    );
}

#[test]
fn testDecimalSeparatorMayBeCommaIfGroupingSeparatorIsCommaButNoGroupingUsed() -> Result<(), Error>
{
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_all_1234_5(&transformer, &["1234,5", "1234.5"])
}

#[test]
fn testTransformExpectsNumeric() {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.transform(&Value::from("foo")),
    );
}

#[test]
fn testReverseTransformExpectsString() {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::Int(1)),
    );
}

/// `$transformer->reverseTransform($text)` of a new transformer fails.
#[track_caller]
fn assert_reverse_fails(text: &str) {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from(text)),
    );
}

#[test]
fn testReverseTransformExpectsValidNumber() {
    assert_reverse_fails("foo");
}

#[test]
fn testReverseTransformDisallowsNaN() {
    // nanRepresentationProvider()
    for nan in ["nan", "NaN", "NAN", "nAn", "-NaN", "-nan", "NaN "] {
        assert_reverse_fails(nan);
    }
}

#[test]
fn testReverseTransformDisallowsLocalizedNaN() {
    Locale::set_default("fi");
    assert_exception(
        "TransformationFailedException",
        NumberToLocalizedStringTransformer::new(None, None, None, None)
            .reverse_transform(&Value::from("ep\u{e4}luku")),
    );
}

#[test]
fn testReverseTransformDisallowsInfinity() {
    assert_reverse_fails("∞");
}

#[test]
fn testReverseTransformDisallowsInfinity2() {
    assert_reverse_fails("∞,123");
}

#[test]
fn testReverseTransformDisallowsNegativeInfinity() {
    assert_reverse_fails("-∞");
}

#[test]
fn testReverseTransformDisallowsLeadingExtraCharacters() {
    assert_reverse_fails("foo123");
}

#[test]
fn testReverseTransformDisallowsCenteredExtraCharacters() {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_failed_with(
        "The number contains unrecognized characters: \"foo3\"",
        transformer.reverse_transform(&Value::from("12foo3")),
    );
}

/// `reverseTransform($text)` in `ru` with grouping fails with `message`.
#[track_caller]
fn assert_ru_fails(text: &str, message: &str) {
    set_up();
    Locale::set_default("ru");
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert_failed_with(message, transformer.reverse_transform(&Value::from(text)));
}

#[test]
fn testReverseTransformDisallowsCenteredExtraCharactersMultibyte() {
    assert_ru_fails(
        "12\u{a0}345,67foo8",
        "The number contains unrecognized characters: \"foo8\"",
    );
}

#[test]
fn testReverseTransformIgnoresTrailingSpacesInExceptionMessage() {
    assert_ru_fails(
        "12\u{a0}345,67foo8  \u{a0}\t",
        "The number contains unrecognized characters: \"foo8\"",
    );
}

#[test]
fn testReverseTransformDisallowsTrailingExtraCharacters() {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
    assert_failed_with(
        "The number contains unrecognized characters: \"foo\"",
        transformer.reverse_transform(&Value::from("123foo")),
    );
}

#[test]
fn testReverseTransformDisallowsTrailingExtraCharactersMultibyte() {
    assert_ru_fails(
        "12\u{a0}345,678foo",
        "The number contains unrecognized characters: \"foo\"",
    );
}

#[test]
fn testReverseTransformDisallowsOneTrailingExtraCharacterMultibyte() {
    assert_ru_fails(
        "12\u{a0}345,67f",
        "The number contains unrecognized characters: \"f\"",
    );
}

#[test]
fn testReverseTransformBigInt() -> Result<(), Error> {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    let result = transformer.reverse_transform(&Value::from((i64::MAX - 1).to_string()))?;
    let int = match result {
        Value::Int(int) => int,
        Value::Float(float) => php2rs_compatibility_tools::value::numeric::float_to_int(float),
        other => panic!("{other:?}"),
    };
    assert_equals(&Value::Int(i64::MAX - 1), &Value::Int(int));
    Ok(())
}

#[test]
fn testReverseTransformIntegerLimits() -> Result<(), Error> {
    set_up();
    for scale in [None, Some(0), Some(2)] {
        let transformer = NumberToLocalizedStringTransformer::new(scale, None, None, None);
        for int in [i64::MAX, i64::MIN] {
            let result = transformer.reverse_transform(&Value::from(int.to_string()))?;
            assert!(Value::Int(int).identical(&result), "{scale:?}: {result:?}");
        }
    }
    Ok(())
}

#[test]
fn testReverseTransformDisallowsIntegerOverflow() {
    assert_reverse_fails("99999999999999999999");
}

#[test]
fn testReverseTransformSmallInt() -> Result<(), Error> {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(None, Some(true), None, None);
    assert!(Value::Float(1.0).identical(&transformer.reverse_transform(&Value::from("1"))?));
    Ok(())
}

/// `eNotationProvider()`.
fn e_notation() -> Vec<(Value, Value)> {
    vec![
        (Value::Float(0.001), Value::from("1E-3")),
        (Value::Float(0.001), Value::from("1.0E-3")),
        (Value::Float(0.001), Value::from("1e-3")),
        (Value::Float(0.001), Value::from("1.0e-03")),
        (Value::Float(1000.0), Value::from("1E3")),
        (Value::Float(1000.0), Value::from("1.0E3")),
        (Value::Float(1000.0), Value::from("1e3")),
        (Value::Float(1000.0), Value::from("1.0e3")),
        (Value::Float(1232.0), Value::from("1.232e3")),
    ]
}

#[test]
fn testReverseTransformENotation() -> Result<(), Error> {
    set_up();
    Locale::set_default("en");
    for (output, input) in e_notation() {
        let transformer = NumberToLocalizedStringTransformer::new(None, None, None, None);
        let actual = transformer.reverse_transform(&input)?;
        assert!(output.identical(&actual), "{input:?}: {actual:?}");
    }
    Ok(())
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithErrorLevel() {
    assert_reverse_fails("invalid_number");
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithExceptions() {
    assert_reverse_fails("invalid_number");
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithExceptionsAndErrorLevel() {
    assert_reverse_fails("invalid_number");
}

#[test]
fn testReverseTransformDoesNotCauseIntegerPrecisionLoss() -> Result<(), Error> {
    set_up();
    let transformer = NumberToLocalizedStringTransformer::new(Some(2), None, None, None);
    // Test a large integer that causes actual precision loss when cast to float
    let large_int = i64::MAX - 1;
    let result = transformer.reverse_transform(&Value::from(large_int.to_string()))?;
    assert!(Value::Int(large_int).identical(&result), "{result:?}");
    Ok(())
}

#[test]
fn testReverseTransformBigNumbersWithScale() -> Result<(), Error> {
    set_up();
    let half_up = NumberFormatter::ROUND_HALFUP;
    for (expected, scale, rounding_mode, text) in [
        (
            Value::Float(1_234_567_890_123.45),
            2,
            half_up,
            "1234567890123.45",
        ),
        (
            Value::Float(1_234_567_890_123.45),
            2,
            NumberFormatter::ROUND_DOWN,
            "1234567890123.45",
        ),
        (
            Value::Float(60_000_000_000_000.0),
            2,
            half_up,
            "60000000000000.00",
        ),
        (
            Value::Int(6_000_000_000_000_000),
            0,
            half_up,
            "6000000000000000",
        ),
        (
            Value::Int(123_456_789_012_345_680),
            0,
            half_up,
            "123456789012345680",
        ),
        (
            Value::Int(9_223_372_036_854_774_784),
            0,
            half_up,
            "9223372036854774784",
        ),
        (
            Value::Int(-9_223_372_036_854_774_784),
            0,
            half_up,
            "-9223372036854774784",
        ),
    ] {
        let transformer =
            NumberToLocalizedStringTransformer::new(Some(scale), None, Some(rounding_mode), None);
        let actual = transformer.reverse_transform(&Value::from(text))?;
        assert!(expected.identical(&actual), "{text}: {actual:?}");
    }
    Ok(())
}
