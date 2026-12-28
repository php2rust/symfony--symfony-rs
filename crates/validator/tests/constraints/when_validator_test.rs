//! Port of WhenValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/WhenValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint_violation::ConstraintViolation;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::abstract_comparison::ZeroComparisonOptions;
use php2rs_rustfony_validator::constraints::blank::Blank;
use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
use php2rs_rustfony_validator::constraints::comparisons::{NegativeOrZero, PositiveOrZero};
use php2rs_rustfony_validator::constraints::composite::{Nested, list};
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::when::{
    When, WhenExpression, WhenOptions, WhenValidator,
};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(WhenValidator::default()))
}

fn not_null() -> ConstraintRef {
    Arc::new(NotNull::new(None, Common::default()))
}

fn not_blank() -> ConstraintRef {
    Arc::new(NotBlank::new(NotBlankOptions::default()))
}

fn length_10() -> Result<ConstraintRef, Error> {
    Ok(Arc::new(Length::new(LengthOptions {
        exactly: Some(10),
        ..LengthOptions::default()
    })?))
}

fn callback() -> ConstraintRef {
    Arc::new(Callback::new(CallbackTarget::None, Common::default()))
}

fn positive_or_zero() -> ConstraintRef {
    Arc::new(PositiveOrZero::new(ZeroComparisonOptions::default()))
}

fn when(
    expression: impl Into<WhenExpression>,
    constraints: Vec<Nested>,
    options: WhenOptions,
) -> Result<When, Error> {
    When::new(expression, Some(constraints), options)
}

/// `new \stdClass()` with properties.
fn std_object(properties: &[(&str, Value)]) -> Object {
    let mut array = PhpArray::new();
    for (name, value) in properties {
        array.insert(*name, value.clone());
    }
    Arc::new(StdClass::from_array(array))
}

fn values(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in entries {
        array.insert(*name, value.clone());
    }
    array
}

#[test]
fn testConstraintsAreExecuted() -> Result<(), Error> {
    let constraints = vec![not_null(), not_blank()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("Foo"), constraints.clone(), None);
    test.validate(
        &Value::from("Foo"),
        &when("true", list(constraints), WhenOptions::default())?,
    )
}

#[test]
fn testConstraintsAreExecutedWhenClosureIsTrue() -> Result<(), Error> {
    let constraints = vec![not_null(), not_blank()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("Foo"), constraints.clone(), None);
    test.validate(
        &Value::from("Foo"),
        &when(
            WhenExpression::closure(|_| Value::Bool(true)),
            list(constraints),
            WhenOptions::default(),
        )?,
    )
}

#[test]
fn testClosureTakesSubject() -> Result<(), Error> {
    let subject = std_object(&[]);
    let expected = subject.clone();
    let mut test = test_case();
    test.set_object(Some(subject.clone()), None);
    test.validate(
        &Value::Object(subject),
        &when(
            WhenExpression::closure(move |arguments| {
                assert!(matches!(
                    arguments.first(),
                    Some(Value::Object(object)) if Arc::ptr_eq(object, &expected)
                ));
                Value::Null
            }),
            list([not_null()]),
            WhenOptions::default(),
        )?,
    )
}

#[test]
fn testConstraintIsExecuted() -> Result<(), Error> {
    let constraint = not_null();
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("Foo"), vec![constraint.clone()], None);
    test.validate(
        &Value::from("Foo"),
        &when("true", list([constraint]), WhenOptions::default())?,
    )
}

fn otherwise(expression: impl Into<WhenExpression>) -> Result<(), Error> {
    let otherwise = length_10()?;
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("Foo"), vec![otherwise.clone()], None);
    test.validate(
        &Value::from("Foo"),
        &when(
            expression,
            list([not_null()]),
            WhenOptions {
                otherwise: list([otherwise]),
                ..WhenOptions::default()
            },
        )?,
    )
}

#[test]
fn testOtherwiseIsExecutedWhenFalse() -> Result<(), Error> {
    otherwise("false")
}

#[test]
fn testOtherwiseIsExecutedWhenClosureReturnsFalse() -> Result<(), Error> {
    otherwise(WhenExpression::closure(|_| Value::Bool(false)))
}

#[test]
fn testConstraintsAreExecutedWithNull() -> Result<(), Error> {
    let constraints = vec![not_null()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::Null, constraints.clone(), None);
    test.validate(
        &Value::Null,
        &when("true", list(constraints), WhenOptions::default())?,
    )
}

#[test]
fn testConstraintsAreExecutedWithObject() -> Result<(), Error> {
    let number = std_object(&[("type", Value::from("positive")), ("value", Value::Int(1))]);
    let constraints = vec![positive_or_zero()];
    let mut test = test_case();
    test.set_object(Some(number), None);
    test.set_property_path("value");
    test.expect_validate_value(0, Value::Int(1), constraints.clone(), None);
    test.validate(
        &Value::Int(1),
        &when(
            "this.type === \"positive\"",
            list(constraints),
            WhenOptions::default(),
        )?,
    )
}

#[test]
fn testConstraintsAreExecutedWithNestedObject() -> Result<(), Error> {
    let parent = std_object(&[
        ("child", Value::Object(std_object(&[]))),
        ("ok", Value::Bool(true)),
    ]);
    let constraints = vec![positive_or_zero()];
    let mut test = test_case();
    test.set_object(Some(parent.clone()), None);
    test.set_property_path("child.value");
    test.set_root(Value::Object(parent));
    test.expect_validate_value(0, Value::Int(1), constraints.clone(), None);
    test.validate(
        &Value::Int(1),
        &when(
            "context.getRoot().ok === true",
            list(constraints),
            WhenOptions::default(),
        )?,
    )
}

#[test]
fn testConstraintsAreExecutedWithValue() -> Result<(), Error> {
    let constraints = vec![callback()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("foo"), constraints.clone(), None);
    test.validate(
        &Value::from("foo"),
        &when(
            "value === \"foo\"",
            list(constraints),
            WhenOptions::default(),
        )?,
    )
}

#[test]
fn testConstraintsAreExecutedWithExpressionValues() -> Result<(), Error> {
    let constraints = vec![callback()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("foo"), constraints.clone(), None);
    test.validate(
        &Value::from("foo"),
        &when(
            "activated && value === compared_value",
            list(constraints),
            WhenOptions {
                values: Some(values(&[
                    ("activated", Value::Bool(true)),
                    ("compared_value", Value::from("foo")),
                ])),
                ..WhenOptions::default()
            },
        )?,
    )
}

#[test]
fn testConstraintsNotExecuted() -> Result<(), Error> {
    let mut test = test_case();
    test.expect_no_validate();
    test.validate(
        &Value::from(""),
        &when(
            "false",
            list([not_null(), not_blank()]),
            WhenOptions::default(),
        )?,
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testOtherwiseIsExecutedWhenTrue() -> Result<(), Error> {
    let constraints = vec![not_null()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::from(""), constraints.clone(), None);
    test.validate(
        &Value::from(""),
        &when(
            "true",
            list(constraints),
            WhenOptions {
                otherwise: list([length_10()?]),
                ..WhenOptions::default()
            },
        )?,
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testConstraintsNotExecutedWithObject() -> Result<(), Error> {
    let number = std_object(&[("type", Value::from("positive")), ("value", Value::Int(1))]);
    let mut test = test_case();
    test.set_object(Some(number), None);
    test.set_property_path("value");
    test.expect_no_validate();
    test.validate(
        &Value::Int(1),
        &when(
            "this.type !== \"positive\"",
            list([
                Arc::new(NegativeOrZero::new(ZeroComparisonOptions::default())) as ConstraintRef,
            ]),
            WhenOptions::default(),
        )?,
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testConstraintsNotExecutedWithValue() -> Result<(), Error> {
    let mut test = test_case();
    test.expect_no_validate();
    test.validate(
        &Value::from("foo"),
        &when("value === null", list([callback()]), WhenOptions::default())?,
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testConstraintsNotExecutedWithExpressionValues() -> Result<(), Error> {
    let mut test = test_case();
    test.expect_no_validate();
    test.validate(
        &Value::from("foo"),
        &when(
            "activated && value === compared_value",
            list([callback()]),
            WhenOptions {
                values: Some(values(&[
                    ("activated", Value::Bool(true)),
                    ("compared_value", Value::from("bar")),
                ])),
                ..WhenOptions::default()
            },
        )?,
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testConstraintViolations() -> Result<(), Error> {
    let constraints: Vec<ConstraintRef> =
        vec![Arc::new(Blank::new(Some("my_message"), Common::default()))];
    let mut parameters = PhpArray::new();
    parameters.insert("{{ value }}", Value::from("foo"));
    let mut test = test_case();
    test.expect_failing_value_validation(
        0,
        Value::from("foo"),
        constraints.clone(),
        None,
        ConstraintViolation::new(
            "my_message",
            Some(PhpString::from("my_message")),
            parameters,
            Value::Null,
            Some(String::new()),
            Value::Null,
        )
        .with_code(Some(Blank::NOT_BLANK_ERROR.to_owned())),
    );
    test.validate(
        &Value::from("foo"),
        &When::new("true", Some(list(constraints)), WhenOptions::default())?,
    )
}

/// `PHP_INT_SIZE` is a constant that the program declares.
#[test]
fn testConstantFunction() -> Result<(), Error> {
    symfony_expression_language::application_constants::define(|constants| {
        constants.define("PHP_INT_SIZE", Value::Int(8));
    });
    let constraints = vec![not_null()];
    let mut test = test_case();
    test.expect_validate_value(0, Value::from("Foo"), constraints.clone(), None);
    test.validate(
        &Value::from("Foo"),
        &when(
            "constant(\"PHP_INT_SIZE\") > 0",
            list(constraints),
            WhenOptions::default(),
        )?,
    )
}
