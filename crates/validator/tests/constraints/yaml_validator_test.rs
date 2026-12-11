//! Port of YamlValidatorTest.php. `testDeprecationTriggersParseException`
//! is pending: its fixture's `__unserialize()` triggers a deprecation,
//! and the Rust `unserialize()` of `!php/object` values runs no user code.
//!
//! Upstream: symfony/validator Tests/Constraints/YamlValidatorTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_validator::constraints::yaml::{Yaml, YamlOptions, YamlValidator};
use symfony_validator::exception::Error;
use symfony_validator::test::ConstraintValidatorTestCase;
use symfony_yaml::Flags;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(YamlValidator))
}

fn yaml(options: YamlOptions) -> Result<Yaml, Error> {
    Yaml::new(options)
}

#[test]
fn testYamlIsValid() -> Result<(), Error> {
    let values = [
        Value::from("planet_diameters: {earth: 12742, mars: 6779, saturn: 116460, mercury: 4879}"),
        Value::from("key:\n  value"),
        Value::Null,
        Value::from(""),
        Value::from("\"null\""),
        Value::from("null"),
        Value::from("\"string\""),
        Value::from("1"),
        Value::from("true"),
        Value::Int(1),
    ];
    for value in values {
        let mut test = test_case();
        test.validate(&value, &yaml(YamlOptions::default())?)?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testYamlWithFlags() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("date: 2023-01-01"),
        &yaml(YamlOptions {
            flags: Some(i64::from(Flags::PARSE_DATETIME.0)),
            ..YamlOptions::default()
        })?,
    )?;
    test.assert_no_violation();
    Ok(())
}

const INVALID_VALUES: [(&str, &str, i64); 2] = [
    (
        "{:INVALID]",
        "Malformed unquoted YAML string at line 1 (near \"{:INVALID]\").",
        1,
    ),
    (
        "key:\nvalue",
        "Unable to parse at line 2 (near \"value\").",
        2,
    ),
];

#[test]
fn testInvalidValues() -> Result<(), Error> {
    for (value, message, line) in INVALID_VALUES {
        let mut test = test_case();
        let constraint = yaml(YamlOptions {
            message: Some("myMessageTest".to_owned()),
            ..YamlOptions::default()
        })?;

        test.validate(&Value::from(value), &constraint)?;

        test.build_violation("myMessageTest")
            .set_parameter("{{ error }}", message)
            .set_parameter("{{ line }}", line)
            .set_code(Yaml::INVALID_YAML_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidFlags() -> Result<(), Error> {
    let mut test = test_case();
    let value = "tags: [!tagged app.myclass]";
    test.validate(&Value::from(value), &yaml(YamlOptions::default())?)?;
    test.build_violation("This value is not valid YAML.")
        .set_parameter(
            "{{ error }}",
            "Tags support is not enabled. Enable the \"Yaml::PARSE_CUSTOM_TAGS\" flag to use \"!tagged\" at line 1 (near \"tags: [!tagged app.myclass]\").",
        )
        .set_parameter("{{ line }}", 1)
        .set_code(Yaml::INVALID_YAML_ERROR)
        .assert_raised();
    Ok(())
}
