//! Port of SequentiallyValidatorTest.php. `Validation::createValidator()`
//! is a `RecursiveValidator` with a metadata factory without a loader and
//! the default validator factory, as `ValidatorBuilder` builds it.
//!
//! Upstream: symfony/validator Tests/Constraints/SequentiallyValidatorTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_translation_contracts::translator_trait::TranslatorTrait;
use symfony_validator::constraint_validator_factory::ConstraintValidatorFactory;
use symfony_validator::constraint_violation::ConstraintViolation;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::abstract_comparison::ComparisonOptions;
use symfony_validator::constraints::comparisons::{GreaterThan, NotEqualTo};
use symfony_validator::constraints::composite::list;
use symfony_validator::constraints::range::{Range, RangeOptions};
use symfony_validator::constraints::regex::{Regex, RegexOptions};
use symfony_validator::constraints::sequentially::{Sequentially, SequentiallyValidator};
use symfony_validator::constraints::type_constraint::Type;
use symfony_validator::context::execution_context_factory::ExecutionContextFactory;
use symfony_validator::groups::Groups;
use symfony_validator::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use symfony_validator::test::ConstraintValidatorTestCase;
use symfony_validator::validator::ValidatorInterface;
use symfony_validator::validator::recursive_validator::RecursiveValidator;
use symfony_validator::violation::constraint_violation_builder::TranslationDomain;
use symfony_validator::{ConstraintRef, Error};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(SequentiallyValidator))
}

fn sequentially(constraints: &[ConstraintRef], common: Common) -> Sequentially {
    match Sequentially::new(list(constraints.iter().cloned()), common) {
        Ok(constraint) => constraint,
        Err(error) => panic!("{error:?}"),
    }
}

fn ok<T>(result: Result<T, Error>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn groups(names: &[&str]) -> Common {
    Common {
        groups: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        ..Common::default()
    }
}

#[test]
fn testWalkThroughConstraints() -> Result<(), Error> {
    let constraints: [ConstraintRef; 2] = [
        Arc::new(ok(Type::new(
            Some("number".into()),
            None,
            Common::default(),
        ))),
        Arc::new(ok(Range::new(RangeOptions {
            min: Value::Int(4),
            ..RangeOptions::default()
        }))),
    ];

    let value = Value::Int(6);

    let mut test = test_case();
    test.expect_validate_value(0, value.clone(), vec![constraints[0].clone()], None);
    test.expect_validate_value(1, value.clone(), vec![constraints[1].clone()], None);

    test.validate(&value, &sequentially(&constraints, Common::default()))?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testStopsAtFirstConstraintWithViolations() -> Result<(), Error> {
    let constraints: [ConstraintRef; 3] = [
        Arc::new(ok(Type::new(
            Some("string".into()),
            None,
            Common::default(),
        ))),
        Arc::new(ok(Regex::new(RegexOptions {
            pattern: Some("[a-z]".to_owned()),
            ..RegexOptions::default()
        }))),
        Arc::new(ok(NotEqualTo::new(ComparisonOptions {
            value: Value::from("Foo"),
            ..ComparisonOptions::default()
        }))),
    ];

    let value = Value::from("Foo");

    let mut test = test_case();
    test.expect_validate_value(0, value.clone(), vec![constraints[0].clone()], None);
    test.expect_failing_value_validation(
        1,
        value.clone(),
        vec![constraints[1].clone()],
        None,
        ConstraintViolation::new(
            "regex error",
            None,
            PhpArray::new(),
            Value::Null,
            Some(String::new()),
            Value::Null,
        )
        .with_code(Some("regex".to_owned())),
    );

    test.validate(&value, &sequentially(&constraints, Common::default()))?;

    assert_eq!(test.context.get_violations().count(), 1);
    Ok(())
}

#[test]
fn testNestedConstraintsAreNotExecutedWhenGroupDoesNotMatch() -> Result<(), Error> {
    let validator = RecursiveValidator::new(
        Arc::new(ExecutionContextFactory::new(
            Arc::new(TranslatorTrait::default()),
            TranslationDomain::Default,
        )),
        Arc::new(LazyLoadingMetadataFactory::new(None)),
        Arc::new(ConstraintValidatorFactory::new([])),
        Vec::new(),
        None,
        false,
    );

    let constraints: [ConstraintRef; 2] = [
        Arc::new(ok(GreaterThan::new(ComparisonOptions {
            value: Value::Int(55),
            common: groups(&["senior"]),
            ..ComparisonOptions::default()
        }))),
        Arc::new(ok(Range::new(RangeOptions {
            min: Value::Int(18),
            max: Value::Int(55),
            common: groups(&["adult"]),
            ..RangeOptions::default()
        }))),
    ];

    let violations = validator.validate(
        &Value::Int(50),
        Some(symfony_validator::validator::Constraints::One(Arc::new(
            sequentially(&constraints, groups(&["adult", "senior"])),
        ))),
        Some(Groups::from("adult")),
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}
