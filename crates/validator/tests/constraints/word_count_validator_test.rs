//! Port of WordCountValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/WordCountValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{StdClass, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::word_count::{
    WordCount, WordCountOptions, WordCountValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(WordCountValidator))
}

fn word_count(options: WordCountOptions) -> Result<WordCount, Error> {
    WordCount::new(options)
}

/// `provideValidValues()`: the value and its word count.
fn provide_valid_values() -> Vec<(Value, i64)> {
    vec![
        (Value::from("my ascii string"), 3),
        (Value::from("   with a\nnewline"), 3),
        (Value::from("皆さん、こんにちは。"), 2),
        (Value::from("你好，世界！这是一个测试。"), 6),
        (
            Value::new_object(StringableObject::new(
                "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue",
                "my ûtf 8",
            )),
            3,
        ),
        // null should always pass and eventually be handled by NotNullValidator
        (Value::Null, 1),
        // empty string should always pass and eventually be handled by NotBlankValidator
        (Value::from(""), 1),
        (Value::from("My String 0"), 3),
        (Value::from("Hello, world!"), 2),
        (Value::from("Bonjour\u{a0}!"), 1),
        (Value::from("a well-known \"quote\""), 4),
        (Value::from("I don't have 1,000.50"), 4),
        (Value::from("สวัสดีครับ"), 2),
    ]
}

#[test]
fn testValidWordCount() -> Result<(), Error> {
    for (value, expected_word_count) in provide_valid_values() {
        let mut test = test_case();
        test.validate(
            &value,
            &word_count(WordCountOptions {
                min: Some(expected_word_count),
                max: Some(expected_word_count),
                ..WordCountOptions::default()
            })?,
        )?;

        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testTooShort() -> Result<(), Error> {
    let constraint = word_count(WordCountOptions {
        min: Some(4),
        min_message: Some("myMessage".to_owned()),
        ..WordCountOptions::default()
    })?;
    let mut test = test_case();
    test.validate(&Value::from("my ascii string"), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ count }}", 3)
        .set_parameter("{{ min }}", 4)
        .set_plural(4)
        .set_invalid_value("my ascii string")
        .set_code(WordCount::TOO_SHORT_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testPunctuationOnly() -> Result<(), Error> {
    let constraint = word_count(WordCountOptions {
        min: Some(1),
        min_message: Some("myMessage".to_owned()),
        ..WordCountOptions::default()
    })?;
    let mut test = test_case();
    test.validate(&Value::from("..."), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ count }}", 0)
        .set_parameter("{{ min }}", 1)
        .set_plural(1)
        .set_invalid_value("...")
        .set_code(WordCount::TOO_SHORT_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testTooLong() -> Result<(), Error> {
    let constraint = word_count(WordCountOptions {
        max: Some(3),
        max_message: Some("myMessage".to_owned()),
        ..WordCountOptions::default()
    })?;
    let mut test = test_case();
    test.validate(&Value::from("my beautiful ascii string"), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ count }}", 4)
        .set_parameter("{{ max }}", 3)
        .set_plural(3)
        .set_invalid_value("my beautiful ascii string")
        .set_code(WordCount::TOO_LONG_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNonStringValues() -> Result<(), Error> {
    let values = [
        Value::Bool(true),
        Value::Bool(false),
        Value::Int(1),
        Value::Float(1.1),
        Value::Array(PhpArray::new()),
        StdClass::object(PhpArray::new()),
    ];
    for value in values {
        let mut test = test_case();
        let result = test.validate(
            &value,
            &word_count(WordCountOptions {
                min: Some(1),
                ..WordCountOptions::default()
            })?,
        );
        assert!(
            matches!(&result, Err(e) if matches!(e.class, Class::UnexpectedValue { .. })
                && e.message.starts_with("Expected argument of type \"string\", \"")
                && e.message.ends_with("\" given")),
            "{value:?}: {result:?}"
        );
    }
    Ok(())
}
