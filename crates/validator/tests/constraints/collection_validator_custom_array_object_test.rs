//! Port of CollectionValidatorCustomArrayObjectTest.php: `CollectionValidatorTestCase` on
//! `prepareTestData()` = `custom_array_object`.
//!
//! Upstream: symfony/validator Tests/Constraints/CollectionValidatorCustomArrayObjectTest.php

use super::collection_validator_test_case as case;
use crate::common::TestResult;

#[test]
fn testNullIsValid() -> TestResult {
    case::null_is_valid(case::custom_array_object)
}

#[test]
fn testFieldsAsDefaultOption() -> TestResult {
    case::fields_as_default_option(case::custom_array_object)
}

#[test]
fn testThrowsExceptionIfNotTraversable() {
    case::throws_exception_if_not_traversable(case::custom_array_object);
}

#[test]
fn testWalkSingleConstraint() -> TestResult {
    case::walk_single_constraint(case::custom_array_object)
}

#[test]
fn testWalkMultipleConstraints() -> TestResult {
    case::walk_multiple_constraints(case::custom_array_object)
}

#[test]
fn testExtraFieldsDisallowed() -> TestResult {
    case::extra_fields_disallowed(case::custom_array_object)
}

#[test]
fn testExtraFieldsDisallowedWithOptionalValues() -> TestResult {
    case::extra_fields_disallowed_with_optional_values(case::custom_array_object)
}

#[test]
fn testNullNotConsideredExtraField() -> TestResult {
    case::null_not_considered_extra_field(case::custom_array_object)
}

#[test]
fn testExtraFieldsAllowed() -> TestResult {
    case::extra_fields_allowed(case::custom_array_object)
}

#[test]
fn testMissingFieldsDisallowed() -> TestResult {
    case::missing_fields_disallowed(case::custom_array_object)
}

#[test]
fn testMissingFieldsAllowed() -> TestResult {
    case::missing_fields_allowed(case::custom_array_object)
}

#[test]
fn testOptionalFieldPresent() -> TestResult {
    case::optional_field_present(case::custom_array_object)
}

#[test]
fn testOptionalFieldNotPresent() -> TestResult {
    case::optional_field_not_present(case::custom_array_object)
}

#[test]
fn testOptionalFieldSingleConstraint() -> TestResult {
    case::optional_field_single_constraint(case::custom_array_object)
}

#[test]
fn testOptionalFieldMultipleConstraints() -> TestResult {
    case::optional_field_multiple_constraints(case::custom_array_object)
}

#[test]
fn testRequiredFieldPresent() -> TestResult {
    case::required_field_present(case::custom_array_object)
}

#[test]
fn testRequiredFieldNotPresent() -> TestResult {
    case::required_field_not_present(case::custom_array_object)
}

#[test]
fn testRequiredFieldSingleConstraint() -> TestResult {
    case::required_field_single_constraint(case::custom_array_object)
}

#[test]
fn testRequiredFieldMultipleConstraints() -> TestResult {
    case::required_field_multiple_constraints(case::custom_array_object)
}

#[test]
fn testObjectShouldBeLeftUnchanged() -> TestResult {
    case::object_should_be_left_unchanged(case::custom_array_object)
}
