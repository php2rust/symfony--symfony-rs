//! Port of ExpressionSyntaxValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ExpressionSyntaxValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_rustfony_validator::constraints::expression_syntax::{
    ExpressionSyntax, ExpressionSyntaxOptions, ExpressionSyntaxValidator,
};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_expression_language::ExpressionLanguage;

const STRINGABLE_VALUE: &str =
    "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue";

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| {
        Arc::new(ExpressionSyntaxValidator::with_language(Arc::new(
            ExpressionLanguage::new(),
        )))
    })
}

fn stringable(value: &str) -> Value {
    Value::new_object(StringableObject::new(STRINGABLE_VALUE, value))
}

fn allowed(names: &[&str]) -> ExpressionSyntax {
    ExpressionSyntax::new(ExpressionSyntaxOptions {
        message: Some("myMessage".to_owned()),
        allowed_variables: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        ..ExpressionSyntaxOptions::default()
    })
}

fn assert_valid(value: &Value, constraint: &ExpressionSyntax) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(value, constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_not_valid(value: &Value) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(value, &allowed(&[]))?;
    test.build_violation("myMessage")
        .set_parameter(
            "{{ syntax_error }}",
            "\"Variable \"a\" is not valid around position 1 for expression `a + 1`.\"",
        )
        .set_invalid_value("a + 1")
        .set_code(ExpressionSyntax::EXPRESSION_SYNTAX_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    assert_valid(
        &Value::Null,
        &ExpressionSyntax::new(ExpressionSyntaxOptions::default()),
    )
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid(
        &Value::from(""),
        &ExpressionSyntax::new(ExpressionSyntaxOptions::default()),
    )
}

#[test]
fn testExpressionValid() -> Result<(), Error> {
    assert_valid(&Value::from("1 + 1"), &allowed(&[]))
}

#[test]
fn testStringableExpressionValid() -> Result<(), Error> {
    assert_valid(&stringable("1 + 1"), &allowed(&[]))
}

#[test]
fn testExpressionWithoutNames() -> Result<(), Error> {
    assert_valid(&Value::from("1 + 1"), &allowed(&[]))
}

#[test]
fn testExpressionWithAllowedVariableName() -> Result<(), Error> {
    assert_valid(&Value::from("a + 1"), &allowed(&["a"]))
}

#[test]
fn testExpressionWithNullAllowedVariables() -> Result<(), Error> {
    assert_valid(
        &Value::from("a + 1"),
        &ExpressionSyntax::new(ExpressionSyntaxOptions::default()),
    )
}

#[test]
fn testExpressionIsNotValid() -> Result<(), Error> {
    assert_not_valid(&Value::from("a + 1"))
}

#[test]
fn testStringableExpressionIsNotValid() -> Result<(), Error> {
    assert_not_valid(&stringable("a + 1"))
}

#[test]
fn testConstantFunctionWithDefaultExpressionLanguage() -> Result<(), Error> {
    let mut test =
        ConstraintValidatorTestCase::new(|| Arc::new(ExpressionSyntaxValidator::default()));
    test.validate(
        &Value::from("constant(\"PHP_VERSION\")"),
        &ExpressionSyntax::new(ExpressionSyntaxOptions::default()),
    )?;
    test.assert_no_violation();
    Ok(())
}
