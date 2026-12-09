//! Port of CountValidatorArrayTest.php: the `CountValidatorTestCase` tests
//! on arrays.
//!
//! Upstream: symfony/validator Tests/Constraints/CountValidatorArrayTest.php

use php_value::Value;
use symfony_validator::exception::Error;

use crate::constraints::count_validator_test_case::{self as case, CreateCollection};

/// `createCollection()`: the array itself.
const CREATE: CreateCollection = |content| Value::Array(content);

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
