//! Port of CountValidatorCountableTest.php: the `CountValidatorTestCase` tests
//! on a `\Countable` object.
//!
//! Upstream: symfony/validator Tests/Constraints/CountValidatorCountableTest.php

use php2rs_rustfony_validator::exception::Error;

use crate::constraints::count_validator_test_case::{self as case, CreateCollection};

/// `createCollection()`: `new Countable($content)`.
const CREATE: CreateCollection = case::countable;

#[test]
fn testNullIsValid() -> Result<(), Error> {
    case::null_is_valid()
}

#[test]
fn testExpectsCountableType() {
    case::expects_countable_type();
}

#[test]
fn testValidValuesMaxNamed() -> Result<(), Error> {
    case::valid_values_max_named(CREATE)
}

#[test]
fn testValidValuesMinNamed() -> Result<(), Error> {
    case::valid_values_min_named(CREATE)
}

#[test]
fn testValidValuesExactNamed() -> Result<(), Error> {
    case::valid_values_exact_named(CREATE)
}

#[test]
fn testTooManyValuesNamed() -> Result<(), Error> {
    case::too_many_values_named(CREATE)
}

#[test]
fn testTooFewValuesNamed() -> Result<(), Error> {
    case::too_few_values_named(CREATE)
}

#[test]
fn testTooManyValuesExactNamed() -> Result<(), Error> {
    case::too_many_values_exact_named(CREATE)
}

#[test]
fn testTooFewValuesExact() -> Result<(), Error> {
    case::too_few_values_exact(CREATE)
}

#[test]
fn testDefaultOption() {
    case::default_option();
}

#[test]
fn testConstraintAttributeDefaultOption() {
    case::constraint_attribute_default_option();
}

#[test]
fn testDivisibleBy() -> Result<(), Error> {
    case::divisible_by()
}

#[test]
fn testDivisibleByIsValidatedInNonDefaultGroup() -> Result<(), Error> {
    case::divisible_by_is_validated_in_non_default_group(CREATE)
}

#[test]
fn testDivisibleByViolationKeepsThePayload() -> Result<(), Error> {
    case::divisible_by_violation_keeps_the_payload(CREATE)
}

#[test]
fn testTooManyValuesWithZeroMax() -> Result<(), Error> {
    case::too_many_values_with_zero_max(CREATE)
}
