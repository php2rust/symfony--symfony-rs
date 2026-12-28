//! Port of ExpressionValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ExpressionValidatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint_violation::ConstraintViolation;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::expression::{
    Expression, ExpressionLanguageProvider, ExpressionOptions, ExpressionValidator,
};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validator::ConstraintObject;
use symfony_expression_language::{
    CacheItemPool, ExpressionLanguage, ParsedExpression, application_constants,
};

use crate::class_def::{ClassDef, fixture, returns};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(ExpressionValidator::default()))
}

fn expression(source: &str, message: Option<&str>) -> Result<Expression, Error> {
    Expression::new(ExpressionOptions {
        expression: Some(source.into()),
        message: message.map(str::to_owned),
        ..ExpressionOptions::default()
    })
}

fn thrown(error: Thrown) -> Error {
    Error::php(error)
}

/// `new Entity()` (`Fixtures/NestedAttribute/Entity.php`) with
/// `$entity->$name = $value`.
fn entity(properties: &[(&str, Value)]) -> Result<Object, Error> {
    let object = ClassDef::of(&fixture("NestedAttribute\\Entity"))
        .new_object(&[])
        .map_err(thrown)?;
    for (name, value) in properties {
        engine::write_property(&object, name, value.clone()).map_err(thrown)?;
    }
    Ok(object)
}

/// `new ToString()` with `$object->data = $data`.
fn to_string(data: &str) -> Result<Object, Error> {
    let object = ClassDef::of(&fixture("ToString"))
        .body("__toString", returns("toString"))
        .new_object(&[])
        .map_err(thrown)?;
    engine::write_property(&object, "data", Value::from(data)).map_err(thrown)?;
    Ok(object)
}

/// `setProperty($object, 'data')`: the object is the node's object.
fn set_property(test: &mut ConstraintValidatorTestCase, object: Option<Object>) {
    test.set_object(object, None);
}

#[test]
fn testExpressionIsEvaluatedWithNullValue() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &expression("false", Some("myMessage"))?)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "null")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testExpressionIsEvaluatedWithEmptyStringValue() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &expression("false", Some("myMessage"))?)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"\"")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testSucceedingExpressionAtObjectLevel() -> Result<(), Error> {
    let mut test = test_case();
    let object = entity(&[("data", Value::from("1"))])?;
    test.set_object(Some(object.clone()), None);
    test.validate(&Value::Object(object), &expression("this.data == 1", None)?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testFailingExpressionAtObjectLevel() -> Result<(), Error> {
    let mut test = test_case();
    let object = entity(&[("data", Value::from("2"))])?;
    test.set_object(Some(object.clone()), None);
    test.validate(
        &Value::Object(object),
        &expression("this.data == 1", Some("myMessage"))?,
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "object")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testSucceedingExpressionAtObjectLevelWithToString() -> Result<(), Error> {
    let mut test = test_case();
    let object = to_string("1")?;
    test.set_object(Some(object.clone()), None);
    test.validate(&Value::Object(object), &expression("this.data == 1", None)?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testFailingExpressionAtObjectLevelWithToString() -> Result<(), Error> {
    let mut test = test_case();
    let object = to_string("2")?;
    test.set_object(Some(object.clone()), None);
    test.validate(
        &Value::Object(object),
        &expression("this.data == 1", Some("myMessage"))?,
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "toString")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testSucceedingExpressionAtPropertyLevel() -> Result<(), Error> {
    let mut test = test_case();
    let object = entity(&[("data", Value::from("1"))])?;
    test.set_root(Value::Object(object.clone()));
    test.set_property_path("data");
    set_property(&mut test, Some(object));
    test.validate(&Value::from("1"), &expression("value == this.data", None)?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testFailingExpressionAtPropertyLevel() -> Result<(), Error> {
    let mut test = test_case();
    let object = entity(&[("data", Value::from("1"))])?;
    test.set_root(Value::Object(object.clone()));
    test.set_property_path("data");
    set_property(&mut test, Some(object));
    test.validate(
        &Value::from("2"),
        &expression("value == this.data", Some("myMessage"))?,
    )?;
    test.build_violation("myMessage")
        .at_path("data")
        .set_parameter("{{ value }}", "\"2\"")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testSucceedingExpressionAtNestedPropertyLevel() -> Result<(), Error> {
    let mut test = test_case();
    let object = entity(&[("data", Value::from("1"))])?;
    let root = entity(&[("reference", Value::Object(object.clone()))])?;
    test.set_root(Value::Object(root));
    test.set_property_path("reference.data");
    set_property(&mut test, Some(object));
    test.validate(&Value::from("1"), &expression("value == this.data", None)?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testFailingExpressionAtNestedPropertyLevel() -> Result<(), Error> {
    let mut test = test_case();
    let object = entity(&[("data", Value::from("1"))])?;
    let root = entity(&[("reference", Value::Object(object.clone()))])?;
    test.set_root(Value::Object(root));
    test.set_property_path("reference.data");
    set_property(&mut test, Some(object));
    test.validate(
        &Value::from("2"),
        &expression("value == this.data", Some("myMessage"))?,
    )?;
    test.build_violation("myMessage")
        .at_path("reference.data")
        .set_parameter("{{ value }}", "\"2\"")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

/// When `validatePropertyValue()` is called with a class name
/// (symfony/symfony#11498).
#[test]
fn testSucceedingExpressionAtPropertyLevelWithoutRoot() -> Result<(), Error> {
    let mut test = test_case();
    test.set_root(Value::from("1"));
    test.set_property_path("");
    set_property(&mut test, None);
    test.validate(&Value::from("1"), &expression("value == \"1\"", None)?)?;
    test.assert_no_violation();
    Ok(())
}

/// When `validatePropertyValue()` is called with a class name
/// (symfony/symfony#11498).
#[test]
fn testFailingExpressionAtPropertyLevelWithoutRoot() -> Result<(), Error> {
    let mut test = test_case();
    test.set_root(Value::from("2"));
    test.set_property_path("");
    set_property(&mut test, None);
    test.validate(
        &Value::from("2"),
        &expression("value == \"1\"", Some("myMessage"))?,
    )?;
    test.build_violation("myMessage")
        .at_path("")
        .set_parameter("{{ value }}", "\"2\"")
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

/// A cache that notes that it was used.
#[derive(Debug, Default)]
struct UsedCache(AtomicBool);

impl CacheItemPool for UsedCache {
    fn get_item(&self, _key: &[u8]) -> Option<Arc<ParsedExpression>> {
        self.0.store(true, Ordering::SeqCst);
        None
    }

    fn save(&self, _key: &[u8], _value: Arc<ParsedExpression>) -> bool {
        true
    }
}

/// Upstream stubs `evaluate()`; here the custom instance shows that it was
/// used through its cache.
#[test]
fn testExpressionLanguageUsage() -> Result<(), Error> {
    let cache = Arc::new(UsedCache::default());
    let pool: Arc<dyn CacheItemPool> = cache.clone();
    let language = ExpressionLanguage::with(Some(pool), &[])
        .map_err(|error| Error::php(Thrown::new("Error", error.message().clone(), 0)))?;
    let mut test = test_case();
    test.validator = Arc::new(ExpressionValidator::with_language(Arc::new(language)));
    test.validate(&Value::Null, &expression("false", None)?)?;
    assert!(
        cache.0.load(Ordering::SeqCst),
        "Failed asserting that custom ExpressionLanguage instance is used."
    );
    Ok(())
}

fn custom_values() -> PhpArray {
    let mut values = PhpArray::new();
    values.insert("custom", Value::Int(1));
    values
}

#[test]
fn testPassingCustomValues() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::Int(1),
        &Expression::new(ExpressionOptions {
            expression: Some("value + custom == 2".into()),
            values: Some(custom_values()),
            ..ExpressionOptions::default()
        })?,
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testViolationOnPass() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::Int(2),
        &Expression::new(ExpressionOptions {
            expression: Some("value + custom != 2".into()),
            values: Some(custom_values()),
            negate: Some(false),
            ..ExpressionOptions::default()
        })?,
    )?;
    test.build_violation("This value is not valid.")
        .at_path("property.path")
        .set_parameter("{{ value }}", Value::Int(2))
        .set_code(Expression::EXPRESSION_FAILED_ERROR)
        .assert_raised();
    Ok(())
}

fn is_valid_expression(constraints: &[ConstraintRef]) -> Result<Expression, Error> {
    let mut values = PhpArray::new();
    values.insert("a", ConstraintObject::list(constraints));
    Expression::new(ExpressionOptions {
        expression: Some("is_valid(this.data, a)".into()),
        values: Some(values),
        ..ExpressionOptions::default()
    })
}

#[test]
fn testIsValidExpression() -> Result<(), Error> {
    let constraints: Vec<ConstraintRef> = vec![
        Arc::new(NotNull::new(None, Common::default())),
        Arc::new(Range::new(RangeOptions {
            min: Value::Int(2),
            ..RangeOptions::default()
        })?),
    ];
    let constraint = is_valid_expression(&constraints)?;
    let object = entity(&[("data", Value::Int(7))])?;

    let mut test = test_case();
    test.set_object(Some(object.clone()), None);
    test.expect_validate_value(0, Value::Int(7), constraints, None);
    test.validate(&Value::Object(object), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testIsValidExpressionInvalid() -> Result<(), Error> {
    let constraints: Vec<ConstraintRef> = vec![Arc::new(Range::new(RangeOptions {
        min: Value::Int(2),
        max: Value::Int(5),
        ..RangeOptions::default()
    })?)];
    let constraint = is_valid_expression(&constraints)?;
    let object = entity(&[("data", Value::Int(7))])?;

    let mut test = test_case();
    test.set_object(Some(object.clone()), None);
    test.expect_failing_value_validation(
        0,
        Value::Int(7),
        constraints,
        None,
        // new ConstraintViolation('error_range', '', [], '', '', 7, null, 'range')
        ConstraintViolation::new(
            "error_range",
            Some(PhpString::from("")),
            PhpArray::new(),
            Value::from(""),
            Some(String::new()),
            Value::Int(7),
        )
        .with_code(Some("range".to_owned())),
    );
    test.validate(&Value::Object(object), &constraint)?;
    assert_eq!(test.context.get_violations().count(), 2);
    Ok(())
}

const COMPILE_IS_VALID: [(&str, &[&str], &str); 3] = [
    (
        "is_valid(\"foo\", constraints)",
        &["constraints"],
        "(0 === $context->getValidator()->inContext($context)->validate(\"foo\", $constraints)->getViolations()->count())",
    ),
    (
        "is_valid(this.data, constraints, groups)",
        &["this", "constraints", "groups"],
        "(0 === $context->getValidator()->inContext($context)->validate($this->data, $constraints, $groups)->getViolations()->count())",
    ),
    (
        "not is_valid(this.data)",
        &["this"],
        "(!(0 === $context->getValidator()->inContext($context)->validate($this->data)->getViolations()->count()))",
    ),
];

#[test]
fn testCompileIsValid() -> Result<(), Error> {
    for (source, names, expected) in COMPILE_IS_VALID {
        let language = ExpressionLanguage::with(None, &[&ExpressionLanguageProvider])
            .map_err(|error| Error::php(Thrown::new("Error", error.message().clone(), 0)))?;
        let names = PhpArray::list(names.iter().map(|name| Value::from(*name)));
        let result = language
            .compile(source, &names)
            .map_err(|error| Error::php(Thrown::new("Error", error.message().clone(), 0)))?;
        assert_eq!(result.as_bytes(), expected.as_bytes());
    }
    Ok(())
}

/// `PHP_INT_SIZE` is a constant that the program declares.
#[test]
fn testConstantFunction() -> Result<(), Error> {
    application_constants::define(|constants| constants.define("PHP_INT_SIZE", Value::Int(8)));
    let mut test = test_case();
    test.validate(
        &Value::Null,
        &expression("constant(\"PHP_INT_SIZE\") > 0", None)?,
    )?;
    test.assert_no_violation();
    Ok(())
}
