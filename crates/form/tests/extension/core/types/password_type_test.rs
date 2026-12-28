//! Port of Extension/Core/Type/PasswordTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/PasswordTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::password_type;

use super::base_type_test_case::{self as base, Case, assert_identical};

const CASE: Case = Case::new(password_type::CLASS);

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<php2rs_rustfony_form::FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

#[test]
fn testEmptyIfNotSubmitted() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    form.set_data(Value::from("pAs5w0rd"))?;

    assert_identical(&Value::from(""), &form.create_view(None)?.var("value"));
    Ok(())
}

#[test]
fn testEmptyIfSubmitted() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    form.submit(Value::from("pAs5w0rd"), true)?;

    assert_identical(&Value::from(""), &form.create_view(None)?.var("value"));
    Ok(())
}

#[test]
fn testNotEmptyIfSubmittedAndNotAlwaysEmpty() -> Result<(), Error> {
    let form = create(arr!["always_empty" => false])?;
    form.submit(Value::from("pAs5w0rd"), true)?;

    assert_identical(
        &Value::from("pAs5w0rd"),
        &form.create_view(None)?.var("value"),
    );
    Ok(())
}

#[test]
fn testNotTrimmed() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    form.submit(Value::from(" pAs5w0rd "), true)?;

    assert_identical(&Value::from(" pAs5w0rd "), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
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
