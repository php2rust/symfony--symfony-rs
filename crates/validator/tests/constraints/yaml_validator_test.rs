//! Port of YamlValidatorTest.php. `DeprecatedObjectFixture` is a class
//! of the parser's environment whose constructor (`__unserialize()`)
//! triggers an `E_USER_DEPRECATED`.
//!
//! Upstream: symfony/validator Tests/Constraints/YamlValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::Classes;
use php2rs_compatibility_tools::value::{Value, error_handler};
use php2rs_rustfony_validator::constraints::yaml::{Yaml, YamlOptions, YamlValidator};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use rstest::rstest;
use symfony_yaml::{Environment, Flags};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(YamlValidator::default()))
}

/// `DeprecatedObjectFixture::class`.
const DEPRECATED_OBJECT_FIXTURE: &str =
    "Symfony\\Component\\Validator\\Tests\\Constraints\\DeprecatedObjectFixture";

/// `serialize(new DeprecatedObjectFixture())` (`__serialize()` gives `[]`).
const SERIALIZED: &str =
    "O:69:\"Symfony\\Component\\Validator\\Tests\\Constraints\\DeprecatedObjectFixture\":0:{}";

/// The defined classes: `DeprecatedObjectFixture`, whose `__unserialize()`
/// runs `@trigger_error('This is a simulated deprecation',
/// E_USER_DEPRECATED)`.
fn environment() -> Arc<Environment> {
    let mut environment = Environment::new();
    let mut classes = Classes::new();
    classes.allow_with_try(
        DEPRECATED_OBJECT_FIXTURE,
        Arc::new(|properties| {
            error_handler::user_deprecated("This is a simulated deprecation")?;
            Ok(Arc::new(GenericObject::new(
                DEPRECATED_OBJECT_FIXTURE,
                properties,
            )))
        }),
    );
    environment.classes = classes;
    Arc::new(environment)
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

/// `getDeprecationOnLinesData()`.
#[rstest]
#[case::deprecation_at_line_1(1, "object: !php/object '{SERIALIZED}'")]
#[case::deprecation_at_line_2(2, "valid: yaml\nobject: !php/object '{SERIALIZED}'")]
#[case::deprecation_at_line_5(
    5,
    "line1: value\nline2: value\nline3: value\nline4: value\nobject: !php/object '{SERIALIZED}'"
)]
fn testDeprecationTriggersParseException(
    #[case] yaml_line: i64,
    #[case] yaml_value: &str,
) -> Result<(), Error> {
    let yaml_value = yaml_value.replace("{SERIALIZED}", SERIALIZED);
    let error_line = yaml_value.split('\n').next_back().unwrap_or_default();
    let expected_error =
        format!("This is a simulated deprecation at line {yaml_line} (near \"{error_line}\")");

    let constraint = yaml(YamlOptions {
        message: Some("myMessageTest".to_owned()),
        flags: Some(i64::from(Flags::PARSE_OBJECT.0)),
        ..YamlOptions::default()
    })?;
    let mut test = ConstraintValidatorTestCase::new(|| {
        Arc::new(YamlValidator::with_environment(environment()))
    });
    test.validate(&Value::from(yaml_value.as_str()), &constraint)?;
    test.build_violation("myMessageTest")
        .set_parameter("{{ error }}", expected_error)
        .set_parameter("{{ line }}", yaml_line)
        .set_code(Yaml::INVALID_YAML_ERROR)
        .assert_raised();
    Ok(())
}
