//! Port of MoneyToLocalizedStringTransformerTest.php.
//!
//! `IntlTestHelper::requireFullIntl()` passes: the formatter has the full
//! locale data. `setlocale()` does not change how PHP 8 writes a float, so
//! `testValidNumericValuesWithNonDotDecimalPointCharacter` sets no C
//! locale.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/MoneyToLocalizedStringTransformerTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::MoneyToLocalizedStringTransformer;

use crate::common::{assert_equals, assert_exception};

/// `new MoneyToLocalizedStringTransformer($scale, null, $roundingMode,
/// 100)`.
fn divisor_100(
    scale: Option<i64>,
    rounding_mode: Option<i32>,
) -> MoneyToLocalizedStringTransformer {
    MoneyToLocalizedStringTransformer::new(scale, None, rounding_mode, Some(100), None, None)
}

/// `new MoneyToLocalizedStringTransformer()`.
fn transformer() -> MoneyToLocalizedStringTransformer {
    MoneyToLocalizedStringTransformer::new(None, None, None, None, None, None)
}

#[test]
fn testTransform() -> Result<(), Error> {
    Locale::set_default("de_AT");
    assert_equals(
        &Value::from("1,23"),
        &divisor_100(None, None).transform(&Value::Int(123))?,
    );
    Ok(())
}

#[test]
fn testTransformExpectsNumeric() {
    assert_exception(
        "TransformationFailedException",
        divisor_100(None, None).transform(&Value::from("abcd")),
    );
}

#[test]
fn testTransformEmptyString() -> Result<(), Error> {
    assert!(Value::from("").identical(&divisor_100(None, None).transform(&Value::from(""))?));
    Ok(())
}

#[test]
fn testTransformEmpty() -> Result<(), Error> {
    assert!(Value::from("").identical(&transformer().transform(&Value::Null)?));
    Ok(())
}

#[test]
fn testReverseTransform() -> Result<(), Error> {
    Locale::set_default("de_AT");
    assert_equals(
        &Value::Int(123),
        &divisor_100(None, None).reverse_transform(&Value::from("1,23"))?,
    );
    Ok(())
}

#[test]
fn testReverseTransformExpectsString() {
    assert_exception(
        "TransformationFailedException",
        divisor_100(None, None).reverse_transform(&Value::Int(12345)),
    );
}

#[test]
fn testReverseTransformEmpty() -> Result<(), Error> {
    assert!(matches!(
        transformer().reverse_transform(&Value::from(""))?,
        Value::Null
    ));
    Ok(())
}

#[test]
fn testFloatToIntConversionMismatchOnReverseTransform() -> Result<(), Error> {
    let transformer = divisor_100(None, None);
    Locale::set_default("de_AT");
    let result = match transformer.reverse_transform(&Value::from("36,55"))? {
        Value::Float(float) => php2rs_compatibility_tools::value::numeric::float_to_int(float),
        Value::Int(int) => int,
        other => panic!("{other:?}"),
    };
    assert_eq!(3655, result);
    Ok(())
}

#[test]
fn testFloatToIntConversionMismatchOnTransform() -> Result<(), Error> {
    let transformer = divisor_100(None, Some(NumberFormatter::ROUND_DOWN));
    Locale::set_default("de_AT");
    assert!(Value::from("10,20").identical(&transformer.transform(&Value::Int(1020))?));
    Ok(())
}

#[test]
fn testValidNumericValuesWithNonDotDecimalPointCharacter() -> Result<(), Error> {
    let transformer = divisor_100(Some(4), None);
    Locale::set_default("de_AT");
    assert!(Value::from("0,0035").identical(&transformer.transform(&Value::Float(12.0 / 34.0))?));
    Ok(())
}

#[test]
fn testHighIntNumberConversion() {
    let transformer = divisor_100(Some(4), None);
    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::Float(111_111_111_111_111_110.00)),
    );
}

/// `new MoneyToLocalizedStringTransformer($scale, false, null, 100, 'en',
/// 'integer')`.
fn integer_cents(scale: Option<i64>) -> MoneyToLocalizedStringTransformer {
    MoneyToLocalizedStringTransformer::new(
        scale,
        Some(false),
        None,
        Some(100),
        Some("en"),
        Some("integer"),
    )
}

#[test]
fn testReverseTransformBigNumbers() -> Result<(), Error> {
    Locale::set_default("en");

    for (expected, transformer, text) in [
        (
            Value::Float(1_234_567_890_123.45),
            transformer(),
            "1234567890123.45",
        ),
        (
            Value::Float(12_345_678_901_234.56),
            transformer(),
            "12345678901234.56",
        ),
        (
            Value::Float(123_456_789_012_345.0),
            divisor_100(None, None),
            "1234567890123.45",
        ),
        (
            Value::Int(123_456_789_012_345),
            MoneyToLocalizedStringTransformer::new(
                None,
                None,
                None,
                Some(100),
                None,
                Some("integer"),
            ),
            "1234567890123.45",
        ),
    ] {
        let actual = transformer.reverse_transform(&Value::from(text))?;
        assert!(expected.identical(&actual), "{expected:?}: {actual:?}");
    }
    Ok(())
}

#[test]
fn testIntegerAmountDoesNotLoseAMinorUnit() -> Result<(), Error> {
    let transformer = integer_cents(Some(2));
    for amount in [
        999_999_999_999_999,
        1_000_000_000_000_000,
        1_000_000_000_000_001,
        1_000_000_000_000_003,
        -1_000_000_000_000_003,
    ] {
        let text = transformer.transform(&Value::Int(amount))?;
        assert_eq!(Value::Int(amount), transformer.reverse_transform(&text)?);
    }

    // A genuine fraction of a minor unit must still be truncated.
    assert_eq!(
        Value::Int(1_000_000_000_000_003),
        integer_cents(Some(3)).reverse_transform(&Value::from("10000000000000.037"))?
    );
    Ok(())
}

#[test]
fn testReverseTransformDisallowsIntegerOverflow() {
    let transformer =
        MoneyToLocalizedStringTransformer::new(None, None, None, Some(100), None, Some("integer"));

    assert_exception(
        "TransformationFailedException",
        transformer.reverse_transform(&Value::from("92233720368547758.08")),
    );
}
