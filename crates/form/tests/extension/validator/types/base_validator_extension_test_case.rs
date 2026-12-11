//! Port of Extension/Validator/Type/BaseValidatorExtensionTestCase.php:
//! the tests that every type's validator extension test class runs.
//!
//! Each test class calls these functions from its own `#[test]`s, with
//! its `createForm()` type.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/BaseValidatorExtensionTestCase.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_form::extension::validator::validator_extension::validator_extension;
use symfony_form::form_factory_builder::FormFactoryBuilder;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::{Callable, FormRef};
use symfony_validator::constraints::group_sequence::GroupSequence;
use symfony_validator::validator_builder::ValidatorBuilder;

use crate::common::assert_equals;

/// The result of one test.
pub type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// `FormIntegrationTestCase::setUp()` with `getExtensions()`:
/// `$this->factory` with a `ValidatorExtension`.
///
/// # Errors
///
/// When the validator extension cannot be built.
pub fn factory() -> Result<FormFactoryRef> {
    let validator = ValidatorBuilder::new().get_validator();
    let extension = validator_extension(validator, None, None, None)?;
    let factory: FormFactoryRef = FormFactoryBuilder::new(false)
        .add_extension(Arc::new(extension))
        .get_form_factory();
    Ok(factory)
}

/// `createForm($options)`: `$this->factory->create($type, null, $options)`.
///
/// # Errors
///
/// When the form cannot be created.
pub fn create_form(tested_type: &str, options: PhpArray) -> Result<FormRef> {
    Ok(factory()?.create(tested_type, Value::Null, options)?)
}

/// `['validation_groups' => $groups]`.
fn validation_groups(groups: Value) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("validation_groups", groups);
    options
}

/// `$form->getConfig()->getOption('validation_groups')`.
fn option(form: &FormRef) -> Value {
    form.get_config()
        .get_option("validation_groups", Value::Null)
}

/// `testValidationGroupNullByDefault()`.
pub fn test_validation_group_null_by_default(tested_type: &str) -> Result {
    let form = create_form(tested_type, PhpArray::new())?;

    assert!(option(&form).is_null());
    Ok(())
}

/// `testValidationGroupsTransformedToArray()`.
pub fn test_validation_groups_transformed_to_array(tested_type: &str) -> Result {
    let form = create_form(tested_type, validation_groups(Value::from("group")))?;

    assert_equals(&Value::Array(list!["group"]), &option(&form));
    Ok(())
}

/// `testValidationGroupsCanBeSetToArray()`.
pub fn test_validation_groups_can_be_set_to_array(tested_type: &str) -> Result {
    let form = create_form(
        tested_type,
        validation_groups(Value::Array(list!["group1", "group2"])),
    )?;

    assert_equals(&Value::Array(list!["group1", "group2"]), &option(&form));
    Ok(())
}

/// `testValidationGroupsCanBeSetToFalse()`.
pub fn test_validation_groups_can_be_set_to_false(tested_type: &str) -> Result {
    let form = create_form(tested_type, validation_groups(Value::from(false)))?;

    assert_equals(&Value::Array(PhpArray::new()), &option(&form));
    Ok(())
}

/// `testValidationGroupsCanBeSetToCallback()`: the test method itself
/// (`$this->testValidationGroupsCanBeSetToCallback(...)`) is the callback.
pub fn test_validation_groups_can_be_set_to_callback(tested_type: &str) -> Result {
    let callback = Callable::new(|_| Ok(Value::Null)).to_value();
    let form = create_form(tested_type, validation_groups(callback))?;

    assert!(Callable::from_value(&option(&form)).is_some());
    Ok(())
}

/// `testValidationGroupsCanBeSetToClosure()`.
pub fn test_validation_groups_can_be_set_to_closure(tested_type: &str) -> Result {
    let closure = Callable::new(|_form| Ok(Value::Null)).to_value();
    let form = create_form(tested_type, validation_groups(closure))?;

    assert!(Callable::from_value(&option(&form)).is_some());
    Ok(())
}

/// `testValidationGroupsCanBeSetToGroupSequence()`.
pub fn test_validation_groups_can_be_set_to_group_sequence(tested_type: &str) -> Result {
    let sequence = Value::new_object(GroupSequence::new(["group1", "group2"]));
    let form = create_form(tested_type, validation_groups(sequence))?;

    let option = option(&form);
    assert!(
        option
            .as_object()
            .is_some_and(|object| object.downcast_ref::<GroupSequence>().is_some())
    );
    Ok(())
}

/// `assertSame($message, $form->getConfig()->getOption('invalid_message'))`
/// of each type's `testInvalidMessage()`.
pub fn test_invalid_message(tested_type: &str, message: &str) -> Result {
    let form = create_form(tested_type, PhpArray::new())?;

    assert_eq!(
        Some(message),
        form.get_config()
            .get_option("invalid_message", Value::Null)
            .as_string()
            .and_then(|s| s.to_str())
    );
    Ok(())
}
