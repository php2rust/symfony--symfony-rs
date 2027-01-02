//! Port of CharsetValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CharsetValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{StdClass, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraints::charset::{Charset, CharsetValidator};
use php2rs_rustfony_validator::constraints::{Common, Names};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CharsetValidator))
}

fn one(name: &str) -> Names {
    Names::One(name.to_owned())
}

fn many(names: &[&str]) -> Names {
    Names::Many(names.iter().map(|&name| name.to_owned()).collect())
}

fn charset(encodings: Names) -> Result<Charset, Error> {
    Charset::new(Some(encodings), None, Common::default())
}

fn stringable(string: &str) -> Value {
    Value::new_object(StringableObject::new(
        "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue",
        string,
    ))
}

/// `provideValidValues()`.
fn provide_valid_values() -> Vec<(Value, Names)> {
    vec![
        (Value::from("my ascii string"), many(&["ASCII"])),
        (Value::from("my ascii string"), many(&["UTF-8"])),
        (Value::from("my ascii string"), one("UTF-8")),
        (Value::from("my ascii string"), many(&["ASCII", "UTF-8"])),
        (Value::from("my ûtf 8"), many(&["ASCII", "UTF-8"])),
        (Value::from("my ûtf 8"), many(&["UTF-8"])),
        (Value::from("string"), many(&["ISO-8859-1"])),
        (Value::from("my ûtf 8"), one("utf-8")),
        (Value::from("my ûtf 8"), many(&["ascii", "utf8"])),
        (
            Value::String(PhpString::from(b"my latin 1 \xE9".to_vec())),
            many(&["latin1"]),
        ),
        (Value::from("my ascii string"), one("UTF-8, ASCII")),
        (stringable("my ûtf 8"), many(&["UTF-8"])),
    ]
}

/// `provideInvalidValues()`.
fn provide_invalid_values() -> Vec<(&'static str, Names)> {
    vec![
        ("my non-Äscîi string", one("ASCII")),
        ("my non-Äscîi string", many(&["ASCII"])),
        ("😊", many(&["7bit"])),
    ]
}

#[test]
fn testEncodingIsValid() -> Result<(), Error> {
    for (value, encodings) in provide_valid_values() {
        let mut test = test_case();
        test.validate(&value, &charset(encodings)?)?;

        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testInvalidValues() -> Result<(), Error> {
    for (value, encodings) in provide_invalid_values() {
        let mut test = test_case();
        test.validate(&Value::from(value), &charset(encodings.clone())?)?;

        test.build_violation("The detected character encoding is invalid ({{ detected }}). Allowed encodings are {{ encodings }}.")
            .set_parameter("{{ detected }}", "UTF-8")
            .set_parameter("{{ encodings }}", encodings.as_slice().join(", "))
            .set_code(Charset::BAD_ENCODING_ERROR)
            .assert_raised();
    }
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
        let result = test.validate(&value, &charset(many(&["UTF-8"]))?);
        assert!(
            matches!(&result, Err(e) if matches!(e.class, Class::UnexpectedValue { .. })
                && e.message.starts_with("Expected argument of type \"string\", \"")
                && e.message.ends_with("\" given")),
            "{value:?}: {result:?}"
        );
    }
    Ok(())
}
