//! Port of Extension/Core/Type/RepeatedTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/RepeatedTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{repeated_type, text_type};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::assert_exception;
use crate::fixtures::types::{NotMappedType, register_types};

const CASE: Case = Case::new(repeated_type::CLASS);

const INVALID_OPTIONS: &str =
    "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException";

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `setUp()`: `$this->form`.
fn set_up() -> Result<FormRef, Error> {
    create(arr!["type" => text_type::CLASS])
}

/// `$form[$name]->getConfig()->getOption($option)`.
fn option(form: &FormRef, name: &str, option: &str) -> Result<Value, Error> {
    Ok(form.get(name)?.get_config().get_option(option, Value::Null))
}

#[test]
fn testSetData() -> Result<(), Error> {
    let form = set_up()?;
    form.set_data(Value::from("foobar"))?;

    assert_identical(&Value::from("foobar"), &form.get("first")?.get_data()?);
    assert_identical(&Value::from("foobar"), &form.get("second")?.get_data()?);
    Ok(())
}

#[test]
fn testSetOptions() -> Result<(), Error> {
    let form = create(arr![
        "type" => text_type::CLASS,
        "options" => arr!["label" => "Global"],
    ])?;

    assert_identical(&Value::from("Global"), &option(&form, "first", "label")?);
    assert_identical(&Value::from("Global"), &option(&form, "second", "label")?);
    assert!(form.get("first")?.is_required());
    assert!(form.get("second")?.is_required());
    Ok(())
}

#[test]
fn testSetOptionsPerChild() -> Result<(), Error> {
    let form = create(arr![
        // the global required value cannot be overridden
        "type" => text_type::CLASS,
        "first_options" => arr!["label" => "Test", "required" => false],
        "second_options" => arr!["label" => "Test2"],
    ])?;

    assert_identical(&Value::from("Test"), &option(&form, "first", "label")?);
    assert_identical(&Value::from("Test2"), &option(&form, "second", "label")?);
    assert!(form.get("first")?.is_required());
    assert!(form.get("second")?.is_required());
    Ok(())
}

#[test]
fn testSetRequired() -> Result<(), Error> {
    let form = create(arr!["required" => false, "type" => text_type::CLASS])?;

    assert!(!form.get("first")?.is_required());
    assert!(!form.get("second")?.is_required());
    Ok(())
}

#[test]
fn testMappedOverridesDefault() -> Result<(), Error> {
    register_types();
    let form = base::factory().create(NotMappedType::CLASS, Value::Null, PhpArray::new())?;
    assert!(!form.get_config().get_mapped());

    let form = create(arr!["type" => NotMappedType::CLASS])?;

    assert!(form.get("first")?.get_config().get_mapped());
    assert!(form.get("second")?.get_config().get_mapped());
    Ok(())
}

#[test]
fn testNotMappedInnerIsOverridden() -> Result<(), Error> {
    // `notMappedConfigurationKeys()`
    for configuration_key in ["first_options", "second_options"] {
        let mut options = arr!["type" => text_type::CLASS];
        options.insert(
            php2rs_compatibility_tools::value::Key::from(configuration_key),
            Value::from(arr!["mapped" => false]),
        );
        let form = create(options)?;

        assert!(
            form.get("first")?.get_config().get_mapped(),
            "{configuration_key}"
        );
        assert!(
            form.get("second")?.get_config().get_mapped(),
            "{configuration_key}"
        );
    }
    Ok(())
}

#[test]
fn testSetInvalidOptions() {
    assert_exception(
        INVALID_OPTIONS,
        create(arr!["type" => text_type::CLASS, "options" => "bad value"]).map(drop),
    );
}

#[test]
fn testSetInvalidFirstOptions() {
    assert_exception(
        INVALID_OPTIONS,
        create(arr!["type" => text_type::CLASS, "first_options" => "bad value"]).map(drop),
    );
}

#[test]
fn testSetInvalidSecondOptions() {
    assert_exception(
        INVALID_OPTIONS,
        create(arr!["type" => text_type::CLASS, "second_options" => "bad value"]).map(drop),
    );
}

#[test]
fn testSetErrorBubblingToTrue() -> Result<(), Error> {
    let form = create(arr!["error_bubbling" => true])?;

    let yes = Value::from(true);
    assert_identical(
        &yes,
        &form.get_config().get_option("error_bubbling", Value::Null),
    );
    assert_identical(&yes, &option(&form, "first", "error_bubbling")?);
    assert_identical(&yes, &option(&form, "second", "error_bubbling")?);
    Ok(())
}

#[test]
fn testSetErrorBubblingToFalse() -> Result<(), Error> {
    let form = create(arr!["error_bubbling" => false])?;

    let no = Value::from(false);
    assert_identical(
        &no,
        &form.get_config().get_option("error_bubbling", Value::Null),
    );
    assert_identical(&no, &option(&form, "first", "error_bubbling")?);
    assert_identical(&no, &option(&form, "second", "error_bubbling")?);
    Ok(())
}

#[test]
fn testSetErrorBubblingIndividually() -> Result<(), Error> {
    let form = create(arr![
        "error_bubbling" => true,
        "options" => arr!["error_bubbling" => false],
        "second_options" => arr!["error_bubbling" => true],
    ])?;

    assert_identical(
        &Value::from(true),
        &form.get_config().get_option("error_bubbling", Value::Null),
    );
    assert_identical(
        &Value::from(false),
        &option(&form, "first", "error_bubbling")?,
    );
    assert_identical(
        &Value::from(true),
        &option(&form, "second", "error_bubbling")?,
    );
    Ok(())
}

#[test]
fn testSetOptionsPerChildAndOverwrite() -> Result<(), Error> {
    let form = create(arr![
        "type" => text_type::CLASS,
        "options" => arr!["label" => "Label"],
        "second_options" => arr!["label" => "Second label"],
    ])?;

    assert_identical(&Value::from("Label"), &option(&form, "first", "label")?);
    assert_identical(
        &Value::from("Second label"),
        &option(&form, "second", "label")?,
    );
    assert!(form.get("first")?.is_required());
    assert!(form.get("second")?.is_required());
    Ok(())
}

/// `emptyDataProvider()`: `($emptyData, $submittedData, $expected)`.
fn empty_data_provider() -> Vec<(Value, Value, Value)> {
    let mut rows = Vec::new();
    for empty_data in [Value::from(""), Value::Null] {
        let submitted = [
            Value::Null,
            Value::from(arr!["first" => Value::Null, "second" => Value::Null]),
            Value::from(arr!["first" => "", "second" => Value::Null]),
            Value::from(arr!["first" => Value::Null, "second" => ""]),
            Value::from(arr!["first" => "", "second" => ""]),
        ];
        for submitted_data in submitted {
            rows.push((empty_data.clone(), submitted_data, empty_data.clone()));
        }
    }
    rows
}

#[test]
fn testSubmitNullForTextTypeWithEmptyDataOptionSetToEmptyString() -> Result<(), Error> {
    for (empty_data, submitted_data, expected) in empty_data_provider() {
        let mut options = PhpArray::new();
        options.insert(
            php2rs_compatibility_tools::value::Key::from("empty_data"),
            empty_data,
        );
        let form = create(arr!["type" => text_type::CLASS, "options" => options])?;
        form.submit(submitted_data, true)?;

        assert_identical(&expected, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testSubmitUnequal() -> Result<(), Error> {
    let form = set_up()?;
    let input = Value::from(arr!["first" => "foo", "second" => "bar"]);

    form.submit(input.clone(), true)?;

    assert_identical(&Value::from("foo"), &form.get("first")?.get_view_data()?);
    assert_identical(&Value::from("bar"), &form.get("second")?.get_view_data()?);
    assert!(!form.is_synchronized());
    assert_identical(&input, &form.get_view_data()?);
    assert_identical(&Value::Null, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitEqual() -> Result<(), Error> {
    let form = set_up()?;
    let input = Value::from(arr!["first" => "foo", "second" => "foo"]);

    form.submit(input.clone(), true)?;

    assert_identical(&Value::from("foo"), &form.get("first")?.get_view_data()?);
    assert_identical(&Value::from("foo"), &form.get("second")?.get_view_data()?);
    assert!(form.is_synchronized());
    assert_identical(&input, &form.get_view_data()?);
    assert_identical(&Value::from("foo"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(
        &CASE,
        &Value::Null,
        &Value::Null,
        &Value::from(arr!["first" => Value::Null, "second" => Value::Null]),
    )
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("empty"), Value::Null)
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    base::test_pass_multipart_false_to_view(&CASE)
}
