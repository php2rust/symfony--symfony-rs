//! Port of Extension/Core/Type/LanguageTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/LanguageTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::language_type;

use super::base_type_test_case::{self as base, Case};
use super::intl_type_test_case::{
    assert_contains_choice, assert_not_contains_choice, choices, choices_with,
};
use crate::common::assert_exception;

/// `setUp()`: `IntlTestHelper::requireIntl($this)`, which sets the
/// default locale to `en`.
fn set_up() {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
}

const CASE: Case = Case::new(language_type::CLASS);

#[test]
fn testCountriesAreSelectable() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr![])?;

    assert_contains_choice(&choices, "en", "English");
    assert_contains_choice(&choices, "fr", "French");
    assert_contains_choice(&choices, "my", "Burmese");
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleOption() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["choice_translation_locale" => "uk"])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "en", "англійська");
    assert_contains_choice(&choices, "fr", "французька");
    assert_contains_choice(&choices, "my", "бірманська");
    Ok(())
}

#[test]
fn testAlpha3Option() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["alpha3" => true])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "eng", "English");
    assert_contains_choice(&choices, "fra", "French");
    // Burmese has no three letter language code
    assert_not_contains_choice(&choices, "my", "Burmese");
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleAndAlpha3Option() -> Result<(), Error> {
    set_up();
    let choices = choices(
        &CASE,
        arr!["choice_translation_locale" => "uk", "alpha3" => true],
    )?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "eng", "англійська");
    assert_contains_choice(&choices, "fra", "французька");
    // Burmese has no three letter language code
    assert_not_contains_choice(&choices, "my", "бірманська");
    Ok(())
}

#[test]
fn testChoiceSelfTranslationOption() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["choice_self_translation" => true])?;

    assert_contains_choice(&choices, "cs", "čeština");
    assert_contains_choice(&choices, "es", "español");
    assert_contains_choice(&choices, "fr", "français");
    assert_contains_choice(&choices, "ta", "தமிழ்");
    assert_contains_choice(&choices, "uk", "українська");
    assert_contains_choice(&choices, "yi", "ייִדיש");
    assert_contains_choice(&choices, "zh", "中文");
    Ok(())
}

#[test]
fn testChoiceSelfTranslationAndAlpha3Options() -> Result<(), Error> {
    set_up();
    let choices = choices(
        &CASE,
        arr!["alpha3" => true, "choice_self_translation" => true],
    )?;

    assert_contains_choice(&choices, "spa", "español");
    assert_contains_choice(&choices, "yid", "ייִדיש");
    Ok(())
}

#[test]
fn testSelfTranslationNotAllowedWithChoiceTranslation() {
    set_up();
    assert_exception(
        "LogicException",
        base::factory()
            .create(
                CASE.tested_type,
                Value::Null,
                arr!["choice_translation_locale" => "es", "choice_self_translation" => true],
            )
            .map(drop),
    );
}

#[test]
fn testMultipleLanguagesIsNotIncluded() -> Result<(), Error> {
    set_up();
    let choices = choices_with(&CASE, Value::from("language"), arr![])?;

    assert_not_contains_choice(&choices, "mul", "Mehrsprachig");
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
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("en"), Value::from("en"))
}

// The tests inherited from `BaseTypeTestCase`.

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
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    set_up();
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    set_up();
    base::test_pass_multipart_false_to_view(&CASE)
}
