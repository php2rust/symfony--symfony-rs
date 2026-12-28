//! Port of LengthValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LengthValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::length::{
    CountUnit, Length, LengthOptions, LengthValidator,
};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::common::{TestResult, std_class};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(LengthValidator))
}

fn length(options: LengthOptions) -> Length {
    match Length::new(options) {
        Ok(length) => length,
        Err(error) => panic!("{error:?}"),
    }
}

fn value(value: &str) -> Value {
    Value::String(PhpString::from(value))
}

/// `getThreeOrLessCharacters()`.
fn three_or_less_characters() -> Vec<(Value, i64)> {
    vec![
        (Value::Int(12), 2),
        (value("12"), 2),
        (value("üü"), 2),
        (value("éé"), 2),
        (Value::Int(123), 3),
        (value("123"), 3),
        (value("üüü"), 3),
        (value("ééé"), 3),
    ]
}

/// `getFourCharacters()`.
fn four_characters() -> Vec<Value> {
    vec![
        Value::Int(1234),
        value("1234"),
        value("üüüü"),
        value("éééé"),
    ]
}

/// `getFiveOrMoreCharacters()`.
fn five_or_more_characters() -> Vec<(Value, i64)> {
    vec![
        (Value::Int(12345), 5),
        (value("12345"), 5),
        (value("üüüüü"), 5),
        (value("ééééé"), 5),
        (Value::Int(123_456), 6),
        (value("123456"), 6),
        (value("üüüüüü"), 6),
        (value("éééééé"), 6),
    ]
}

/// `getOneCharset()`.
fn one_charset() -> Vec<(Value, &'static str, bool)> {
    vec![
        (value("é"), "utf8", true),
        (Value::String(PhpString::from(vec![0xe9])), "CP1252", true),
        (Value::String(PhpString::from(vec![0xe9])), "XXX", false),
        (Value::String(PhpString::from(vec![0xe9])), "utf8", false),
    ]
}

/// `getThreeCharactersWithWhitespaces()`.
fn three_characters_with_whitespaces() -> Vec<Value> {
    vec![
        value("\x20ccc"),
        value("\x09c\x09c"),
        value("\x0Accc\x0A"),
        value("ccc\x0D\x0D"),
        value("\x00ccc\x00"),
        value("\x0Bc\x0Bc\x0B"),
    ]
}

/// `'"'.$value.'"'`.
fn quoted(value: &Value) -> Value {
    let mut bytes = b"\"".to_vec();
    bytes.extend_from_slice(value.to_php_string().unwrap_or_default().as_bytes());
    bytes.push(b'"');
    Value::String(PhpString::from(bytes))
}

#[test]
fn testNullIsValid() -> TestResult {
    let mut test = test_case();
    test.validate(
        &Value::Null,
        &length(LengthOptions {
            exactly: Some(6),
            ..LengthOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsInvalid() -> TestResult {
    let limit = 6;
    let mut test = test_case();
    test.validate(
        &value(""),
        &length(LengthOptions {
            exactly: Some(limit),
            exact_message: Some("myMessage".to_owned()),
            ..LengthOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"\"")
        .set_parameter("{{ limit }}", limit)
        .set_parameter("{{ min }}", limit)
        .set_parameter("{{ max }}", limit)
        .set_parameter("{{ value_length }}", 0)
        .set_invalid_value("")
        .set_plural(limit)
        .set_code(Length::NOT_EQUAL_LENGTH_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &std_class(),
        &length(LengthOptions {
            exactly: Some(5),
            ..LengthOptions::default()
        }),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

#[test]
fn testValidValuesMin() -> TestResult {
    for (value, _) in five_or_more_characters() {
        let mut test = test_case();
        test.validate(
            &value,
            &length(LengthOptions {
                min: Some(5),
                ..LengthOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidValuesMax() -> TestResult {
    for (value, _) in three_or_less_characters() {
        let mut test = test_case();
        test.validate(
            &value,
            &length(LengthOptions {
                max: Some(3),
                ..LengthOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidValuesExact() -> TestResult {
    for value in four_characters() {
        let mut test = test_case();
        test.validate(
            &value,
            &length(LengthOptions {
                exactly: Some(4),
                ..LengthOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidNormalizedValues() -> TestResult {
    for value in three_characters_with_whitespaces() {
        let mut test = test_case();
        test.validate(
            &value,
            &length(LengthOptions {
                min: Some(3),
                max: Some(3),
                normalizer: Some(Normalizer::trim()),
                ..LengthOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `"A\u{0300}"` with `$min = $max = $limit` in `$countUnit` is valid.
fn assert_valid_count(count_unit: CountUnit, limit: i64) -> TestResult {
    let mut test = test_case();
    test.validate(
        &value("A\u{0300}"),
        &length(LengthOptions {
            min: Some(limit),
            max: Some(limit),
            count_unit: Some(count_unit),
            ..LengthOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidGraphemesValues() -> TestResult {
    assert_valid_count(CountUnit::Graphemes, 1)
}

#[test]
fn testValidCodepointsValues() -> TestResult {
    assert_valid_count(CountUnit::Codepoints, 2)
}

#[test]
fn testValidBytesValues() -> TestResult {
    assert_valid_count(CountUnit::Bytes, 3)
}

/// The violation of the invalid-value tests: `limit_key` is `{{ min }}`
/// or `{{ max }}`; `both` adds the other one (the exact tests).
fn assert_invalid(
    options: &LengthOptions,
    values: Vec<(Value, i64)>,
    limit_keys: &[&str],
    code: &str,
) -> TestResult {
    for (value, value_length) in values {
        let mut test = test_case();
        test.validate(&value, &length(options.clone()))?;
        let mut assertion = test
            .build_violation("myMessage")
            .set_parameter("{{ value }}", quoted(&value))
            .set_parameter("{{ limit }}", 4);
        for key in limit_keys {
            assertion = assertion.set_parameter(key, 4);
        }
        assertion
            .set_parameter("{{ value_length }}", value_length)
            .set_invalid_value(value)
            .set_plural(4)
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

fn min_4() -> LengthOptions {
    LengthOptions {
        min: Some(4),
        min_message: Some("myMessage".to_owned()),
        ..LengthOptions::default()
    }
}

fn max_4() -> LengthOptions {
    LengthOptions {
        max: Some(4),
        max_message: Some("myMessage".to_owned()),
        ..LengthOptions::default()
    }
}

fn min_max_4() -> LengthOptions {
    LengthOptions {
        min: Some(4),
        max: Some(4),
        exact_message: Some("myMessage".to_owned()),
        ..LengthOptions::default()
    }
}

fn exactly_4() -> LengthOptions {
    LengthOptions {
        exactly: Some(4),
        exact_message: Some("myMessage".to_owned()),
        ..LengthOptions::default()
    }
}

#[test]
fn testInvalidValuesMin() -> TestResult {
    assert_invalid(
        &min_4(),
        three_or_less_characters(),
        &["{{ min }}"],
        Length::TOO_SHORT_ERROR,
    )
}

#[test]
fn testInvalidValuesMinNamed() -> TestResult {
    assert_invalid(
        &min_4(),
        three_or_less_characters(),
        &["{{ min }}"],
        Length::TOO_SHORT_ERROR,
    )
}

/// `'a'` with a limit of 0.
fn assert_too_long_for_zero(options: LengthOptions, limit_keys: &[&str], code: &str) -> TestResult {
    let mut test = test_case();
    test.validate(&Value::from("a"), &length(options))?;
    let mut assertion = test
        .build_violation("myMessage")
        .set_parameter("{{ value }}", "\"a\"")
        .set_parameter("{{ limit }}", 0);
    for key in limit_keys {
        assertion = assertion.set_parameter(key, 0);
    }
    assertion
        .set_parameter("{{ value_length }}", 1)
        .set_invalid_value("a")
        .set_plural(0)
        .set_code(code)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidValueWithZeroMaximumLength() -> TestResult {
    assert_too_long_for_zero(
        LengthOptions {
            max: Some(0),
            max_message: Some("myMessage".to_owned()),
            ..LengthOptions::default()
        },
        &["{{ max }}"],
        Length::TOO_LONG_ERROR,
    )
}

#[test]
fn testInvalidValueWithExactZeroLength() -> TestResult {
    assert_too_long_for_zero(
        LengthOptions {
            exactly: Some(0),
            exact_message: Some("myMessage".to_owned()),
            ..LengthOptions::default()
        },
        &["{{ min }}", "{{ max }}"],
        Length::NOT_EQUAL_LENGTH_ERROR,
    )
}

#[test]
fn testInvalidValuesMax() -> TestResult {
    assert_invalid(
        &max_4(),
        five_or_more_characters(),
        &["{{ max }}"],
        Length::TOO_LONG_ERROR,
    )
}

#[test]
fn testInvalidValuesMaxNamed() -> TestResult {
    assert_invalid(
        &max_4(),
        five_or_more_characters(),
        &["{{ max }}"],
        Length::TOO_LONG_ERROR,
    )
}

#[test]
fn testInvalidValuesExactLessThanFour() -> TestResult {
    assert_invalid(
        &min_max_4(),
        three_or_less_characters(),
        &["{{ min }}", "{{ max }}"],
        Length::NOT_EQUAL_LENGTH_ERROR,
    )
}

#[test]
fn testInvalidValuesExactLessThanFourNamed() -> TestResult {
    assert_invalid(
        &exactly_4(),
        three_or_less_characters(),
        &["{{ min }}", "{{ max }}"],
        Length::NOT_EQUAL_LENGTH_ERROR,
    )
}

#[test]
fn testInvalidValuesExactMoreThanFour() -> TestResult {
    assert_invalid(
        &min_max_4(),
        five_or_more_characters(),
        &["{{ min }}", "{{ max }}"],
        Length::NOT_EQUAL_LENGTH_ERROR,
    )
}

#[test]
fn testOneCharset() -> TestResult {
    for (value, charset, is_valid) in one_charset() {
        let mut test = test_case();
        test.validate(
            &value,
            &length(LengthOptions {
                min: Some(1),
                max: Some(1),
                charset: Some(charset.to_owned()),
                charset_message: Some("myMessage".to_owned()),
                ..LengthOptions::default()
            }),
        )?;
        if is_valid {
            test.assert_no_violation();
        } else {
            test.build_violation("myMessage")
                .set_parameter("{{ value }}", quoted(&value))
                .set_parameter("{{ charset }}", charset)
                .set_invalid_value(value)
                .set_code(Length::INVALID_CHARACTERS_ERROR)
                .assert_raised();
        }
    }
    Ok(())
}

/// `"A\u{0300}"` against `$min = $max = 1`: the exact violation with
/// `value_length`.
fn assert_grapheme_input(count_unit: Option<CountUnit>, value_length: i64) -> TestResult {
    let mut test = test_case();
    test.validate(
        &value("A\u{0300}"),
        &length(LengthOptions {
            min: Some(1),
            max: Some(1),
            count_unit,
            exact_message: Some("myMessage".to_owned()),
            ..LengthOptions::default()
        }),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"A\u{0300}\"")
        .set_parameter("{{ limit }}", 1)
        .set_parameter("{{ min }}", 1)
        .set_parameter("{{ max }}", 1)
        .set_parameter("{{ value_length }}", value_length)
        .set_invalid_value("A\u{0300}")
        .set_plural(1)
        .set_code(Length::NOT_EQUAL_LENGTH_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidValuesExactDefaultCountUnitWithGraphemeInput() -> TestResult {
    assert_grapheme_input(None, 2)
}

#[test]
fn testInvalidValuesExactBytesCountUnitWithGraphemeInput() -> TestResult {
    assert_grapheme_input(Some(CountUnit::Bytes), 3)
}
