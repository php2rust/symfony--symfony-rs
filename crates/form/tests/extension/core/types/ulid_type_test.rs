//! Port of Extension/Core/Type/UlidTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/UlidTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::ulid_type;
use symfony_uid::Ulid;
use symfony_uid::value::{Uid, UidValue};

use super::base_type_test_case::{self as base, Case, assert_identical};

const CASE: Case = Case::new(ulid_type::CLASS);

const ULID: &str = "01D85PP1982GF6KTVFHQ7W78FB";

/// `uid` errors as form errors, for `?`.
fn uid_error(e: &symfony_uid::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        e.class().name(),
        e.message(),
        0,
    ))
}

#[test]
fn testPassUlidToView() -> Result<(), Error> {
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.set_data(UidValue::value(Uid::Ulid(
        Ulid::new(Some(ULID.as_bytes())).map_err(|e| uid_error(&e))?,
    )))?;

    assert_identical(&Value::from(ULID), &form.create_view(None)?.var("value"));
    Ok(())
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::from(""), Value::Null);
    let form = base::factory().create(
        CASE.tested_type,
        Value::Null,
        arr!["empty_data" => empty_data],
    )?;
    form.submit(Value::Null, true)?;

    assert_identical(&expected_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::Null)
}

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
