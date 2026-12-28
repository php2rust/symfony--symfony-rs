//! Port of JsonValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/JsonValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::json::{Json, JsonValidator};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(JsonValidator))
}

#[test]
fn testJsonIsValid() -> Result<(), Error> {
    let values = [
        Value::from(
            "{\"planet\":\"earth\", \"country\": \"Morocco\",\"city\": \"Rabat\" ,\"postcode\" : 10160, \"is_great\": true,\n\t\t\t  \"img\" : null, \"area\": 118.5, \"foo\": 15 }",
        ),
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
        test.validate(&value, &Json::default_constraint())?;
        test.assert_no_violation();
    }
    Ok(())
}

const INVALID_VALUES: [&str; 4] = [
    "{\"foo\": 3 \"bar\": 4}",
    "{\"foo\": 3 ,\"bar\": 4",
    "{foo\": 3, \"bar\": 4}",
    "foo",
];

#[test]
fn testInvalidValues() -> Result<(), Error> {
    for value in INVALID_VALUES {
        let mut test = test_case();
        let constraint = Json::new(Some("myMessageTest"), Common::default());
        test.validate(&Value::from(value), &constraint)?;
        test.build_violation("myMessageTest")
            .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
            .set_code(Json::INVALID_JSON_ERROR)
            .assert_raised();
    }
    Ok(())
}
