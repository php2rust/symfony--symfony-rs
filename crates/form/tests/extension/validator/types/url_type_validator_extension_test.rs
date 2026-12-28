//! Port of Extension/Validator/Type/UrlTypeValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/UrlTypeValidatorExtensionTest.php

use php2rs_rustfony_form::extension::core::types::url_type;

use super::base_validator_extension_test_case::{self as base, Result};

/// `createForm()`: `$this->factory->create(UrlType::class, null, $options)`.
const TESTED_TYPE: &str = url_type::CLASS;

#[test]
fn testValidationGroupNullByDefault() -> Result {
    base::test_validation_group_null_by_default(TESTED_TYPE)
}

#[test]
fn testValidationGroupsTransformedToArray() -> Result {
    base::test_validation_groups_transformed_to_array(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToArray() -> Result {
    base::test_validation_groups_can_be_set_to_array(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToFalse() -> Result {
    base::test_validation_groups_can_be_set_to_false(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToCallback() -> Result {
    base::test_validation_groups_can_be_set_to_callback(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToClosure() -> Result {
    base::test_validation_groups_can_be_set_to_closure(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToGroupSequence() -> Result {
    base::test_validation_groups_can_be_set_to_group_sequence(TESTED_TYPE)
}

#[test]
fn testInvalidMessage() -> Result {
    base::test_invalid_message(TESTED_TYPE, "Please enter a valid URL.")
}
