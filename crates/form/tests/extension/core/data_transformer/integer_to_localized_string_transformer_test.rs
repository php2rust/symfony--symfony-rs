//! Port of IntegerToLocalizedStringTransformerTest.php.
//!
//! `IntlTestHelper::requireFullIntl()` passes: the formatter has the full
//! locale data.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/IntegerToLocalizedStringTransformerTest.php

use php_intl::Locale;
use php_intl_format::NumberFormatter;
use php_value::Value;
use symfony_form::DataTransformerInterface;
use symfony_form::exception::Error;
use symfony_form::extension::core::data_transformer::IntegerToLocalizedStringTransformer;

use crate::common::{assert_equals, assert_exception};

/// `setUp()`.
fn set_up() {
    Locale::set_default("en");
}

/// `new IntegerToLocalizedStringTransformer()`.
fn transformer() -> IntegerToLocalizedStringTransformer {
    IntegerToLocalizedStringTransformer::default()
}

/// `new IntegerToLocalizedStringTransformer(null, $roundingMode)`.
fn with_rounding(rounding_mode: i32) -> IntegerToLocalizedStringTransformer {
    IntegerToLocalizedStringTransformer::new(None, Some(rounding_mode), None)
}

/// `transformWithRoundingProvider()`.
#[expect(clippy::too_many_lines, reason = "the data provider\'s rows")]
fn transform_with_rounding() -> Vec<(Value, Value, i32)> {
    vec![
        // towards positive infinity (1.6 -> 2, -1.6 -> -1)
        (
            Value::Float(1234.5),
            Value::from("1235"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Float(1234.4),
            Value::from("1235"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_CEILING,
        ),
        // towards negative infinity (1.6 -> 1, -1.6 -> -2)
        (
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1235"),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1235"),
            NumberFormatter::ROUND_FLOOR,
        ),
        // away from zero (1.6 -> 2, -1.6 -> 2)
        (
            Value::Float(1234.5),
            Value::from("1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Float(1234.4),
            Value::from("1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1235"),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1235"),
            NumberFormatter::ROUND_UP,
        ),
        // towards zero (1.6 -> 1, -1.6 -> -1)
        (
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_DOWN,
        ),
        // round halves (.5) to the next even number
        (
            Value::Float(1234.6),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(1233.5),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(1232.5),
            Value::from("1232"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(-1234.6),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(-1233.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::Float(-1232.5),
            Value::from("-1232"),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        // round halves (.5) away from zero
        (
            Value::Float(1234.6),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Float(1234.5),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Float(-1234.6),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFUP,
        ),
        // round halves (.5) towards zero
        (
            Value::Float(1234.6),
            Value::from("1235"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Float(1234.5),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Float(1234.4),
            Value::from("1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Float(-1234.6),
            Value::from("-1235"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Float(-1234.5),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::Float(-1234.4),
            Value::from("-1234"),
            NumberFormatter::ROUND_HALFDOWN,
        ),
    ]
}

#[test]
fn testTransformWithRounding() -> Result<(), Error> {
    set_up();
    for (input, output, rounding_mode) in transform_with_rounding() {
        assert_equals(&output, &with_rounding(rounding_mode).transform(&input)?);
    }
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_AT");
    let transformer = transformer();
    assert_equals(
        &Value::Int(1),
        &transformer.reverse_transform(&Value::from("1"))?,
    );
    assert_equals(
        &Value::Int(12345),
        &transformer.reverse_transform(&Value::from("12345"))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    set_up();
    assert!(matches!(
        transformer().reverse_transform(&Value::from(""))?,
        Value::Null
    ));
    Ok(())
}

#[test]
fn testReverseTransformWithGrouping() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_DE");
    let transformer = IntegerToLocalizedStringTransformer::new(
        Some(true),
        Some(NumberFormatter::ROUND_DOWN),
        None,
    );
    for (int, text) in [
        (1234, "1.234"),
        (12345, "12.345"),
        (1234, "1234"),
        (12345, "12345"),
    ] {
        assert_equals(
            &Value::Int(int),
            &transformer.reverse_transform(&Value::from(text))?,
        );
    }
    Ok(())
}

/// `reverseTransformWithRoundingProvider()`.
#[expect(clippy::too_many_lines, reason = "the data provider\'s rows")]
fn reverse_transform_with_rounding() -> Vec<(Value, Value, i32)> {
    vec![
        // towards positive infinity (1.6 -> 2, -1.6 -> -1)
        (
            Value::from("1234,5"),
            Value::Int(1235),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1235),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_CEILING,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_CEILING,
        ),
        // towards negative infinity (1.6 -> 1, -1.6 -> -2)
        (
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1235),
            NumberFormatter::ROUND_FLOOR,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1235),
            NumberFormatter::ROUND_FLOOR,
        ),
        // away from zero (1.6 -> 2, -1.6 -> 2)
        (
            Value::from("1234,5"),
            Value::Int(1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1235),
            NumberFormatter::ROUND_UP,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1235),
            NumberFormatter::ROUND_UP,
        ),
        // towards zero (1.6 -> 1, -1.6 -> -1)
        (
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_DOWN,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_DOWN,
        ),
        // round halves (.5) to the next even number
        (
            Value::from("1234,6"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("1233,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("1232,5"),
            Value::Int(1232),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("-1234,6"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("-1233,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        (
            Value::from("-1232,5"),
            Value::Int(-1232),
            NumberFormatter::ROUND_HALFEVEN,
        ),
        // round halves (.5) away from zero
        (
            Value::from("1234,6"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::from("1234,5"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::from("-1234,6"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFUP,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFUP,
        ),
        // round halves (.5) towards zero
        (
            Value::from("1234,6"),
            Value::Int(1235),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::from("1234,5"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::from("1234,4"),
            Value::Int(1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::from("-1234,6"),
            Value::Int(-1235),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::from("-1234,5"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
        (
            Value::from("-1234,4"),
            Value::Int(-1234),
            NumberFormatter::ROUND_HALFDOWN,
        ),
    ]
}

#[test]
fn testReverseTransformWithRounding() -> Result<(), Error> {
    set_up();
    for (input, output, rounding_mode) in reverse_transform_with_rounding() {
        assert_equals(
            &output,
            &with_rounding(rounding_mode).reverse_transform(&input)?,
        );
    }
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() {
    set_up();
    assert_exception(
        "TransformationFailedException",
        transformer().reverse_transform(&Value::Int(1)),
    );
}

/// `reverseTransform($text)` of a new transformer fails.
#[track_caller]
fn assert_reverse_fails(text: &str) {
    assert_exception(
        "TransformationFailedException",
        transformer().reverse_transform(&Value::from(text)),
    );
}

#[test]
fn testReverseTransformExpectsValidNumber() {
    set_up();
    assert_reverse_fails("foo");
}

#[test]
fn testReverseTransformExpectsInteger() {
    // floatNumberProvider()
    for (number, locale) in [("12345.912", "en"), ("1.234,5", "de_DE")] {
        set_up();
        Locale::set_default(locale);
        assert_reverse_fails(number);
    }
}

#[test]
fn testReverseTransformDisallowsNaN() {
    set_up();
    assert_reverse_fails("NaN");
}

#[test]
fn testReverseTransformDisallowsNaN2() {
    set_up();
    assert_reverse_fails("nan");
}

#[test]
fn testReverseTransformDisallowsInfinity() {
    set_up();
    assert_reverse_fails("∞");
}

#[test]
fn testReverseTransformDisallowsNegativeInfinity() {
    set_up();
    assert_reverse_fails("-∞");
}
