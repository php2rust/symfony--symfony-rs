//! Port of CountValidatorTestCase.php: the tests of `CountValidator`,
//! run by `CountValidatorArrayTest` and `CountValidatorCountableTest` with
//! their `createCollection()`.
//!
//! Upstream: symfony/validator Tests/Constraints/CountValidatorTestCase.php Tests/Fixtures/Countable.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::count::{
    Count, CountOptions, CountValidator, php_count,
};
use php2rs_rustfony_validator::constraints::divisible_by::DivisibleBy;
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::groups::Groups;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validation::create_validator;
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface as _};

use crate::class_def::{ClassDef, first, fixture};

/// `createCollection(array $content)`.
pub type CreateCollection = fn(PhpArray) -> Value;

/// `new Countable($content)` (Tests/Fixtures/Countable.php).
pub fn countable(content: PhpArray) -> Value {
    let class = ClassDef::of(&fixture("Countable"))
        .body("__construct", |this, args| {
            this.set("content", first(args));
            Ok(Value::Null)
        })
        .body("count", |this, _| match this.get("content")? {
            Value::Array(content) => Ok(Value::Int(i64::try_from(content.len()).unwrap_or(0))),
            _ => Ok(Value::Int(0)),
        });
    match class.value(&[Value::Array(content)]) {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CountValidator))
}

fn count(options: CountOptions) -> Count {
    match Count::new(options) {
        Ok(count) => count,
        Err(error) => panic!("{error:?}"),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message() -> Option<String> {
    Some("myMessage".to_owned())
}

fn list(values: &[i64]) -> PhpArray {
    (0_i64..)
        .zip(values.iter().map(|&v| Value::Int(v)))
        .collect()
}

fn map(entries: &[(&str, i64)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, Value::Int(*value));
    }
    array
}

/// `getThreeOrLessElements()`.
fn three_or_less(create: CreateCollection) -> Vec<Value> {
    vec![
        create(list(&[1])),
        create(list(&[1, 2])),
        create(list(&[1, 2, 3])),
        create(map(&[("a", 1), ("b", 2), ("c", 3)])),
    ]
}

/// `getFourElements()`.
fn four(create: CreateCollection) -> Vec<Value> {
    vec![
        create(list(&[1, 2, 3, 4])),
        create(map(&[("a", 1), ("b", 2), ("c", 3), ("d", 4)])),
    ]
}

/// `getFiveOrMoreElements()`.
fn five_or_more(create: CreateCollection) -> Vec<Value> {
    vec![
        create(list(&[1, 2, 3, 4, 5])),
        create(list(&[1, 2, 3, 4, 5, 6])),
        create(map(&[("a", 1), ("b", 2), ("c", 3), ("d", 4), ("e", 5)])),
    ]
}

/// `\count($value)`.
fn count_of(value: &Value) -> i64 {
    match php_count(value) {
        Ok(Some(count)) => count,
        other => panic!("{other:?}"),
    }
}

/// `testNullIsValid`.
pub fn null_is_valid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::Null,
        &count(CountOptions {
            exactly: Some(6),
            ..CountOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

/// `testExpectsCountableType`.
pub fn expects_countable_type() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &count(CountOptions {
            exactly: Some(5),
            ..CountOptions::default()
        }),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

fn assert_valid(values: Vec<Value>, options: &CountOptions) -> Result<(), Error> {
    for value in values {
        let mut test = test_case();
        test.validate(&value, &count(options.clone()))?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `testValidValuesMaxNamed`.
pub fn valid_values_max_named(create: CreateCollection) -> Result<(), Error> {
    assert_valid(
        three_or_less(create),
        &CountOptions {
            max: Some(3),
            ..CountOptions::default()
        },
    )
}

/// `testValidValuesMinNamed`.
pub fn valid_values_min_named(create: CreateCollection) -> Result<(), Error> {
    assert_valid(
        five_or_more(create),
        &CountOptions {
            min: Some(5),
            ..CountOptions::default()
        },
    )
}

/// `testValidValuesExactNamed`.
pub fn valid_values_exact_named(create: CreateCollection) -> Result<(), Error> {
    assert_valid(
        four(create),
        &CountOptions {
            exactly: Some(4),
            ..CountOptions::default()
        },
    )
}

fn assert_violation(values: Vec<Value>, options: &CountOptions, code: &str) -> Result<(), Error> {
    for value in values {
        let mut test = test_case();
        test.validate(&value, &count(options.clone()))?;
        test.build_violation("myMessage")
            .set_parameter("{{ count }}", Value::Int(count_of(&value)))
            .set_parameter("{{ limit }}", Value::Int(4))
            .set_invalid_value(value)
            .set_plural(4)
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

/// `testTooManyValuesNamed`.
pub fn too_many_values_named(create: CreateCollection) -> Result<(), Error> {
    assert_violation(
        five_or_more(create),
        &CountOptions {
            max: Some(4),
            max_message: message(),
            ..CountOptions::default()
        },
        Count::TOO_MANY_ERROR,
    )
}

/// `testTooFewValuesNamed`.
pub fn too_few_values_named(create: CreateCollection) -> Result<(), Error> {
    assert_violation(
        three_or_less(create),
        &CountOptions {
            min: Some(4),
            min_message: message(),
            ..CountOptions::default()
        },
        Count::TOO_FEW_ERROR,
    )
}

/// `testTooManyValuesExactNamed`.
pub fn too_many_values_exact_named(create: CreateCollection) -> Result<(), Error> {
    assert_violation(
        five_or_more(create),
        &CountOptions {
            exactly: Some(4),
            exact_message: message(),
            ..CountOptions::default()
        },
        Count::NOT_EQUAL_COUNT_ERROR,
    )
}

/// `testTooFewValuesExact`.
pub fn too_few_values_exact(create: CreateCollection) -> Result<(), Error> {
    assert_violation(
        three_or_less(create),
        &CountOptions {
            min: Some(4),
            max: Some(4),
            exact_message: message(),
            ..CountOptions::default()
        },
        Count::NOT_EQUAL_COUNT_ERROR,
    )
}

/// `testDefaultOption`.
pub fn default_option() {
    let constraint = count(CountOptions {
        exactly: Some(5),
        ..CountOptions::default()
    });
    assert_eq!(constraint.min, Some(5));
    assert_eq!(constraint.max, Some(5));
}

/// `testConstraintAttributeDefaultOption`.
pub fn constraint_attribute_default_option() {
    let constraint = count(CountOptions {
        exactly: Some(5),
        exact_message: Some("message".to_owned()),
        ..CountOptions::default()
    });
    assert_eq!(constraint.min, Some(5));
    assert_eq!(constraint.max, Some(5));
    assert_eq!(constraint.exact_message, "message");
}

/// `testDivisibleBy`: the contextual validator is a mock, so this only
/// asserts that it is called with the right `DivisibleBy` constraint.
pub fn divisible_by() -> Result<(), Error> {
    let constraint = count(CountOptions {
        divisible_by: Some(123),
        divisible_by_message: Some("foo {{ compared_value }}".to_owned()),
        ..CountOptions::default()
    });
    let mut test = test_case();
    let expected = DivisibleBy::new(ComparisonOptions {
        value: Value::Int(123),
        message: Some("foo {{ compared_value }}".to_owned()),
        common: Common {
            groups: Some(vec!["Default".to_owned()]),
            ..Common::default()
        },
        ..ComparisonOptions::default()
    })?;
    let group = Groups::from(test.group.as_str());
    test.expect_validate_value(0, Value::Int(3), vec![Arc::new(expected)], Some(group));

    let value: PhpArray = (0_i64..)
        .zip(["foo", "bar", "ccc"].map(Value::from))
        .collect();
    test.validate(&Value::Array(value), &constraint)?;

    test.assert_no_violation();
    Ok(())
}

/// `testDivisibleByIsValidatedInNonDefaultGroup`.
pub fn divisible_by_is_validated_in_non_default_group(
    create: CreateCollection,
) -> Result<(), Error> {
    let constraint = count(CountOptions {
        divisible_by: Some(3),
        common: Common {
            groups: Some(vec!["foo".to_owned()]),
            ..Common::default()
        },
        ..CountOptions::default()
    });

    let violations = create_validator().validate(
        &create(list(&[1, 2])),
        Some(Constraints::One(Arc::new(constraint))),
        Some(Groups::from("foo")),
    )?;

    assert_eq!(violations.count(), 1);
    assert_eq!(
        violations.get(0)?.get_code(),
        Some(DivisibleBy::NOT_DIVISIBLE_BY)
    );
    Ok(())
}

/// `testDivisibleByViolationKeepsThePayload`.
pub fn divisible_by_violation_keeps_the_payload(create: CreateCollection) -> Result<(), Error> {
    let mut payload = PhpArray::new();
    payload.insert("severity", Value::from("warning"));
    let payload = Value::Array(payload);
    let constraint = count(CountOptions {
        divisible_by: Some(3),
        common: Common {
            payload: payload.clone(),
            ..Common::default()
        },
        ..CountOptions::default()
    });

    let violations = create_validator().validate(
        &create(list(&[1, 2])),
        Some(Constraints::One(Arc::new(constraint))),
        None,
    )?;

    assert_eq!(violations.count(), 1);
    assert_eq!(
        violations
            .get(0)?
            .get_constraint()
            .map(|constraint| constraint.payload()),
        Some(&payload)
    );
    Ok(())
}

/// `testTooManyValuesWithZeroMax`.
pub fn too_many_values_with_zero_max(create: CreateCollection) -> Result<(), Error> {
    let value = create(PhpArray::list([Value::from("foo")]));
    let constraint = count(CountOptions {
        max: Some(0),
        max_message: message(),
        ..CountOptions::default()
    });
    let mut test = test_case();

    test.validate(&value, &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ count }}", 1)
        .set_parameter("{{ limit }}", 0)
        .set_invalid_value(value)
        .set_plural(0)
        .set_code(Count::TOO_MANY_ERROR)
        .assert_raised();
    Ok(())
}
