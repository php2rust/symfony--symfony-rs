//! Port of Extension/Validator/Type/CollectionTypeValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/CollectionTypeValidatorExtensionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString, Value};
use php2rs_rustfony_form::extension::core::types::{collection_type, text_type};
use php2rs_rustfony_form::extension::http_foundation::HttpFoundationRequestHandler;
use php2rs_rustfony_form::extension::validator::constraints::Form;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_validator::constraint_violation::ViolationObject;

use super::base_validator_extension_test_case::{self as base, Result};

/// `createForm()`: `$this->factory->create(CollectionType::class, null, $options)`.
const TESTED_TYPE: &str = collection_type::CLASS;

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
fn testInvalidSubmittedEntryNamesProduceExtraFieldsError() -> Result {
    let builder = base::factory()?.create_named_builder(
        "tags",
        TESTED_TYPE,
        Value::from(arr!["existing" => "old"]),
        arr!["entry_type" => text_type::CLASS, "allow_add" => true],
    )?;
    builder.set_request_handler(Arc::new(HttpFoundationRequestHandler::new(None)))?;
    let form = builder.get_form()?;
    let request = Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            parameters: arr![
                "tags" => arr!["existing" => "updated", "a.b" => "invalid", "01" => "added"],
            ],
            ..Create::default()
        },
    )
    .unwrap_or_else(|error| panic!("request: {error:?}"));

    form.handle_request(&RequestObject::value(Handle::new(request)))?;

    assert!(!form.is_valid()?);
    assert_eq!(
        Value::from(arr!["existing" => "updated", "01" => "added"]),
        form.get_data()?
    );
    assert_eq!(arr!["a.b" => "invalid"], form.get_extra_data());
    let errors = form.get_errors(false, true)?;
    assert_eq!(1, errors.count());
    let error = errors
        .offset_get(0)?
        .error()
        .cloned()
        .unwrap_or_else(|| panic!("no error"));
    let violation = ViolationObject::of(error.get_cause()).unwrap_or_else(|| panic!("no cause"));
    assert_eq!(Some(Form::NO_SUCH_FIELD_ERROR), violation.get_code());
    assert!(
        error
            .get_origin()
            .is_some_and(|origin| Arc::ptr_eq(&origin, &form))
    );
    let view = form.create_view(None)?;
    assert_eq!(
        Value::from("tags[01]"),
        view.offset_get("01")
            .unwrap_or_else(|| panic!("no entry"))
            .var("full_name")
    );
    Ok(())
}

#[test]
fn testInvalidMessage() -> Result {
    base::test_invalid_message(TESTED_TYPE, "The collection is invalid.")
}
