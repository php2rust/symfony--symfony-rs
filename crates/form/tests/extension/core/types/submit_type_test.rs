//! Port of Extension/Core/Type/SubmitTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/SubmitTypeTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::Button;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{form_type, submit_type};
use php2rs_rustfony_form::form_interface::{Child, FormRef};

use super::base_type_test_case::{self as base, Case};
use super::button_type_test as button;

const CASE: Case = Case::new(submit_type::CLASS);

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

#[test]
fn testCreateSubmitButtonInstances() -> Result<(), Error> {
    let form = create(PhpArray::new())?;

    assert!(
        form.as_any()
            .downcast_ref::<Button>()
            .is_some_and(Button::is_submit)
    );
    Ok(())
}

#[test]
fn testNotClickedByDefault() -> Result<(), Error> {
    let button = create(PhpArray::new())?;

    assert_eq!(Some(false), button.is_clicked());
    Ok(())
}

#[test]
fn testNotClickedIfSubmittedWithNull() -> Result<(), Error> {
    let button = create(PhpArray::new())?;
    button.submit(Value::Null, true)?;

    assert_eq!(Some(false), button.is_clicked());
    Ok(())
}

#[test]
fn testClickedIfSubmittedWithEmptyString() -> Result<(), Error> {
    let button = create(PhpArray::new())?;
    button.submit(Value::from(""), true)?;

    assert_eq!(Some(true), button.is_clicked());
    Ok(())
}

#[test]
fn testClickedIfSubmittedWithUnemptyString() -> Result<(), Error> {
    let button = create(PhpArray::new())?;
    button.submit(Value::from("foo"), true)?;

    assert_eq!(Some(true), button.is_clicked());
    Ok(())
}

#[test]
fn testSubmitCanBeAddedToForm() -> Result<(), Error> {
    let form = base::factory()
        .create_builder(form_type::CLASS, Value::Null, PhpArray::new())?
        .get_form()?;

    // `$form->add()` returns `$form` in PHP; here it returns `()`.
    form.add(
        Child::Name("send".to_owned()),
        Some(CASE.tested_type),
        &PhpArray::new(),
    )?;
    assert!(form.has("send"));
    Ok(())
}

#[test]
fn testFormNoValidate() -> Result<(), Error> {
    let view = create(arr!["validate" => false])?.create_view(None)?;

    let attr = match base::var(&view, "attr") {
        Value::Array(attr) => attr,
        _ => PhpArray::new(),
    };
    assert!(
        attr.get(&Key::from("formnovalidate"))
            .is_some_and(|value| value.identical(&Value::Bool(true)))
    );
    Ok(())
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

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::Null)
}

// The tests inherited from `ButtonTypeTest`.

#[test]
fn testCreateButtonInstances() -> Result<(), Error> {
    button::test_create_button_instances(&CASE)
}

#[test]
fn testFormAttrOnRoot() -> Result<(), Error> {
    button::test_form_attr_on_root(&CASE)
}

#[test]
fn testFormAttrOnChild() -> Result<(), Error> {
    button::test_form_attr_on_child(&CASE)
}

#[test]
fn testFormAttrAsBoolWithNoId() {
    button::test_form_attr_as_bool_with_no_id(&CASE);
}

#[test]
fn testFormAttrAsStringWithNoId() -> Result<(), Error> {
    button::test_form_attr_as_string_with_no_id(&CASE)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() {
    button::test_submit_null_uses_default_empty_data(&CASE);
}
