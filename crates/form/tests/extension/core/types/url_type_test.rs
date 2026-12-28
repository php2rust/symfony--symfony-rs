//! Port of Extension/Core/Type/UrlTypeTest.php, with the tests it
//! inherits from `TextTypeTest`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/UrlTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::url_type;

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::assert_exception;

const CASE: Case = Case::new(url_type::CLASS);

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<php2rs_rustfony_form::FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

#[test]
fn testSubmitAddsNoDefaultProtocolIfAlreadyIncluded() -> Result<(), Error> {
    let form = create(arr!["default_protocol" => "http"])?;

    form.submit(Value::from("ftp://www.domain.com"), true)?;

    assert_identical(&Value::from("ftp://www.domain.com"), &form.get_data()?);
    assert_identical(&Value::from("ftp://www.domain.com"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitAddsNoDefaultProtocolIfEmpty() -> Result<(), Error> {
    let form = create(arr!["default_protocol" => "http"])?;

    form.submit(Value::from(""), true)?;

    assert_identical(&Value::Null, &form.get_data()?);
    assert_identical(&Value::from(""), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitAddsNoDefaultProtocolIfNull() -> Result<(), Error> {
    let form = create(arr!["default_protocol" => "http"])?;

    form.submit(Value::Null, true)?;

    assert_identical(&Value::Null, &form.get_data()?);
    assert_identical(&Value::from(""), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitAddsNoDefaultProtocolIfSetToNull() -> Result<(), Error> {
    let form = create(arr!["default_protocol" => Value::Null])?;

    form.submit(Value::from("www.domain.com"), true)?;

    assert_identical(&Value::from("www.domain.com"), &form.get_data()?);
    assert_identical(&Value::from("www.domain.com"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testThrowExceptionIfDefaultProtocolIsInvalid() {
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        create(arr!["default_protocol" => PhpArray::new()]).map(drop),
    );
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::from("empty"), Value::from("http://empty"));
    let mut options = arr!["default_protocol" => "http"];
    options.insert(
        php2rs_compatibility_tools::value::Key::from("empty_data"),
        empty_data,
    );
    let form = create(options)?;
    form.submit(Value::Null, true)?;

    // listener normalizes data on submit
    assert_identical(&expected_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

// The tests inherited from `TextTypeTest`.

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullReturnsNullWithEmptyDataAsString() -> Result<(), Error> {
    let form = base::factory().create(
        CASE.tested_type,
        Value::from("name"),
        CASE.options(&arr!["empty_data" => ""]),
    )?;

    form.submit(Value::Null, true)?;
    assert_identical(&Value::from(""), &form.get_data()?);
    assert_identical(&Value::from(""), &form.get_norm_data()?);
    assert_identical(&Value::from(""), &form.get_view_data()?);
    Ok(())
}

/// `provideZeros()`.
fn provide_zeros() -> [(Value, &'static str); 3] {
    [
        (Value::from(0), "0"),
        (Value::from("0"), "0"),
        (Value::from("00000"), "00000"),
    ]
}

#[test]
fn testSetDataThroughParamsWithZero() -> Result<(), Error> {
    for (data, data_as_string) in provide_zeros() {
        let mut options = PhpArray::new();
        options.insert(php2rs_compatibility_tools::value::Key::from("data"), data);
        let form = CASE.create(&options)?;
        let view = form.create_view(None)?;

        assert!(!form.is_empty()?);

        assert_identical(&Value::from(data_as_string), &view.var("value"));
        assert_identical(&Value::from(data_as_string), &form.get_data()?);
    }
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
