//! Port of RegexValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/RegexValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions, RegexValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(RegexValidator))
}

fn regex(options: RegexOptions) -> Regex {
    match Regex::new(options) {
        Ok(regex) => regex,
        Err(error) => panic!("{error:?}"),
    }
}

fn digits() -> RegexOptions {
    RegexOptions {
        pattern: Some("/^[0-9]+$/".to_owned()),
        ..RegexOptions::default()
    }
}

/// `new class { public function __toString(): string { ... } }`.
#[derive(Debug)]
struct Stringable(&'static str);

impl PhpObject for Stringable {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0))
    }
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &regex(digits()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &regex(digits()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &regex(digits()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// `getValidValues()`.
fn get_valid_values() -> Vec<Value> {
    vec![
        Value::Int(0),
        Value::from("0"),
        Value::from("090909"),
        Value::Int(90909),
        Value::new_object(Stringable("090909")),
    ]
}

#[test]
fn testValidValues() -> Result<(), Error> {
    for value in get_valid_values() {
        let mut test = test_case();
        test.validate(&value, &regex(digits()))?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getValidValuesWithWhitespaces()`.
fn get_valid_values_with_whitespaces() -> Vec<Value> {
    [
        "\x207",
        "\x09\x09070707\x09\x09",
        "70707\x0A",
        "7\x0D\x0D",
        "\x00070707\x00",
        "\x0B\x0B70707\x0B\x0B",
    ]
    .into_iter()
    .map(Value::from)
    .collect()
}

#[test]
fn testValidValuesWithWhitespacesNamed() -> Result<(), Error> {
    for value in get_valid_values_with_whitespaces() {
        let mut test = test_case();
        let constraint = regex(RegexOptions {
            normalizer: Some(Normalizer::trim()),
            ..digits()
        });
        test.validate(&value, &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getInvalidValues()`: each value and its string.
fn get_invalid_values() -> Vec<(Value, &'static str)> {
    vec![
        (Value::from("abcd"), "abcd"),
        (Value::from("090foo"), "090foo"),
        (Value::new_object(Stringable("abcd")), "abcd"),
    ]
}

#[test]
fn testInvalidValuesNamed() -> Result<(), Error> {
    for (value, string) in get_invalid_values() {
        let mut test = test_case();
        let constraint = regex(RegexOptions {
            message: Some("myMessage".to_owned()),
            ..digits()
        });
        test.validate(&value, &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{string}\"").as_str())
            .set_parameter("{{ pattern }}", "/^[0-9]+$/")
            .set_code(Regex::REGEX_FAILED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testMatchFalseWithTooManyBacktrackingShouldNotPass() -> Result<(), Error> {
    let value = format!(
        "<{}<a href=\"javascript:alert(1)\">test</a>",
        "a".repeat(1_000_000)
    );
    let pattern =
        r#"/<script|([^>]*?)(on\w+\s*=\s*(["']).*?\3|href\s*=\s*(["'])javascript:.*?\4)[^>]*?>/is"#;
    let constraint = regex(RegexOptions {
        pattern: Some(pattern.to_owned()),
        message: Some("myMessage".to_owned()),
        r#match: Some(false),
        ..RegexOptions::default()
    });

    let mut test = test_case();
    test.validate(&Value::from(value.as_str()), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_parameter("{{ pattern }}", pattern)
        .set_code(Regex::REGEX_FAILED_ERROR)
        .assert_raised();
    Ok(())
}
