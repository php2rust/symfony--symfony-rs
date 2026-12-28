//! Port of Extension/Core/Type/CountryTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/CountryTypeTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::country_type;

use super::base_type_test_case::{self as base, Case};
use super::intl_type_test_case::{assert_contains_choice, choices, choices_with, values};

/// `setUp()`: `IntlTestHelper::requireIntl($this)`, which sets the
/// default locale to `en`.
fn set_up() {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
}

const CASE: Case = Case::new(country_type::CLASS);

#[test]
fn testCountriesAreSelectable() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr![])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "DE", "Germany");
    assert_contains_choice(&choices, "GB", "United Kingdom");
    assert_contains_choice(&choices, "US", "United States");
    assert_contains_choice(&choices, "FR", "France");
    assert_contains_choice(&choices, "MY", "Malaysia");
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleOption() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["choice_translation_locale" => "uk"])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "DE", "Німеччина");
    assert_contains_choice(&choices, "GB", "Велика Британія");
    assert_contains_choice(&choices, "US", "Сполучені Штати");
    assert_contains_choice(&choices, "FR", "Франція");
    assert_contains_choice(&choices, "MY", "Малайзія");
    Ok(())
}

#[test]
fn testAlpha3Option() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["alpha3" => true])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "DEU", "Germany");
    assert_contains_choice(&choices, "GBR", "United Kingdom");
    assert_contains_choice(&choices, "USA", "United States");
    assert_contains_choice(&choices, "FRA", "France");
    assert_contains_choice(&choices, "MYS", "Malaysia");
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
    assert_contains_choice(&choices, "DEU", "Німеччина");
    assert_contains_choice(&choices, "GBR", "Велика Британія");
    assert_contains_choice(&choices, "USA", "Сполучені Штати");
    assert_contains_choice(&choices, "FRA", "Франція");
    assert_contains_choice(&choices, "MYS", "Малайзія");
    Ok(())
}

#[test]
fn testUnknownCountryIsNotIncluded() -> Result<(), Error> {
    set_up();
    let choices = choices_with(&CASE, Value::from("country"), arr![])?;

    let country_codes = values(&choices);

    assert!(!country_codes.iter().any(|code| code == "ZZ"));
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
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("FR"), Value::from("FR"))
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
