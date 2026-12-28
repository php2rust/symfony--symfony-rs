//! Port of Extension/Validator/Type/PercentTypeValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/PercentTypeValidatorExtensionTest.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_rustfony_form::extension::core::types::percent_type;

use super::base_validator_extension_test_case::{self as base, Result, WithDefaults};

/// `createForm()`: `$this->factory->create(PercentType::class, null,
/// $options + ['rounding_mode' => \NumberFormatter::ROUND_CEILING])`.
const TESTED_TYPE: WithDefaults = WithDefaults {
    class: percent_type::CLASS,
    defaults: || arr!["rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING)],
};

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
    base::test_invalid_message(TESTED_TYPE, "Please enter a percentage value.")
}
