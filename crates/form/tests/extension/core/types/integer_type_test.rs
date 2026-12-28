//! Port of Extension/Core/Type/IntegerTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! `IntlTestHelper::requireIntl()` passes and sets the default locale to
//! `en`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/IntegerTypeTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::integer_type;

use super::base_type_test_case::{self as base, Case, assert_identical};

const CASE: Case = Case::new(integer_type::CLASS);

/// `setUp()`.
fn set_up() {
    Locale::set_default("en");
}

#[test]
fn testArabicLocale() -> Result<(), Error> {
    set_up();
    Locale::set_default("ar@numbers=arab");
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.submit(Value::from("123456"), true)?;

    assert_identical(&Value::Int(123_456), &form.get_data()?);
    assert_identical(&Value::from("123456"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testArabicLocaleNonHtml5() -> Result<(), Error> {
    set_up();
    Locale::set_default("ar@numbers=arab");
    let form = base::factory().create(CASE.tested_type, Value::Null, arr!["grouping" => true])?;
    form.submit(Value::from("123456"), true)?;

    assert_identical(&Value::Int(123_456), &form.get_data()?);
    assert_identical(&Value::from("١٢٣٬٤٥٦"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testNumericInputmodeWhenGrouping() -> Result<(), Error> {
    set_up();
    let view = base::factory()
        .create(CASE.tested_type, Value::Null, arr!["grouping" => true])?
        .create_view(None)?;

    assert_identical(&Value::from("text"), &view.var("type"));
    let attr = view.var("attr");
    let inputmode = attr
        .as_array()
        .and_then(|attr| attr.get(&Key::from("inputmode")));
    assert_eq!(Some(&Value::from("numeric")), inputmode);
    Ok(())
}

#[test]
fn testSubmitRejectsFloats() -> Result<(), Error> {
    set_up();
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.submit(Value::from("1.678"), true)?;

    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    assert!(!form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    set_up();
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    set_up();
    let (empty_data, expected_data) = (Value::from("10"), Value::Int(10));
    let form = base::factory().create(
        CASE.tested_type,
        Value::Null,
        arr!["empty_data" => empty_data.clone()],
    )?;
    form.submit(Value::Null, true)?;

    assert_identical(&empty_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmittedLargeIntegersAreNotCastToFloat() -> Result<(), Error> {
    set_up();
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.submit(Value::from("201803221011791"), true)?;

    assert_identical(&Value::Int(201_803_221_011_791), &form.get_data()?);
    assert_identical(&Value::from("201803221011791"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testTooSmallIntegersAreNotValid() -> Result<(), Error> {
    set_up();
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.submit(Value::from("-9223372036854775809"), true)?;

    assert!(!form.is_synchronized());
    Ok(())
}

#[test]
fn testMinimumIntegerIsValid() -> Result<(), Error> {
    set_up();
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.submit(Value::from(i64::MIN.to_string()), true)?;

    assert!(form.is_synchronized());
    assert_identical(&Value::Int(i64::MIN), &form.get_data()?);
    Ok(())
}

#[test]
fn testTooGreatIntegersAreNotValid() -> Result<(), Error> {
    set_up();
    let form = base::factory().create(CASE.tested_type, Value::Null, PhpArray::new())?;
    form.submit(Value::from("9223372036854775808"), true)?;

    assert!(!form.is_synchronized());
    Ok(())
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    set_up();
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    set_up();
    base::test_pass_multipart_false_to_view(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    set_up();
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_translation_domain(&CASE)
}
