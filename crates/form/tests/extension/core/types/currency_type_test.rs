//! Port of Extension/Core/Type/CurrencyTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/CurrencyTypeTest.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::currency_type;

use super::base_type_test_case::{self as base, Case};
use super::intl_type_test_case::{
    assert_contains_choice, assert_not_contains_choice, choice, choices, contains_equals, values,
};

/// `setUp()`: `IntlTestHelper::requireIntl($this)`, which sets the
/// default locale to `en`.
fn set_up() {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
}

const CASE: Case = Case::new(currency_type::CLASS);

/// `new \DateTimeImmutable($date, new \DateTimeZone('Etc/UTC'))`.
fn utc_date(date: &str) -> Value {
    let Ok(utc) = DateTimeZone::new("Etc/UTC") else {
        panic!("no zone Etc/UTC");
    };
    let Ok(date) = DateTimeImmutable::new(date, Some(&utc)) else {
        panic!("no date {date}");
    };
    Value::new_object(date)
}

#[test]
fn testCurrenciesAreSelectable() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr![])?;

    assert_contains_choice(&choices, "EUR", "Euro");
    assert_contains_choice(&choices, "USD", "US Dollar");
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleOption() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["choice_translation_locale" => "uk"])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "EUR", "євро");
    assert_contains_choice(&choices, "USD", "долар США");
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
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("EUR"), Value::from("EUR"))
}

#[test]
fn testAnActiveAndLegalTenderCurrencyIn2006() -> Result<(), Error> {
    set_up();
    let choices = choices(
        &CASE,
        arr![
            "choice_translation_locale" => "fr",
            "active_at" => utc_date("2006-01-01"),
            "legal_tender" => true,
        ],
    )?;

    assert_contains_choice(&choices, "SIT", "tolar slovène");
    Ok(())
}

#[test]
fn testActiveAtDefaultsToToday() -> Result<(), Error> {
    set_up();
    // 2006-01-01 12:00:00 UTC
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_136_116_800);

    let values = values(&choices(&CASE, arr![])?);

    assert!(values.iter().any(|value| value == "SIT"));
    Ok(())
}

#[test]
fn testAnExpiredCurrencyIn2007() -> Result<(), Error> {
    set_up();
    let choices = choices(
        &CASE,
        arr![
            "choice_translation_locale" => "fr",
            "legal_tender" => true,
            // The SIT currency expired on 2007-01-14.
            "active_at" => utc_date("2007-01-15"),
        ],
    )?;

    assert_not_contains_choice(&choices, "SIT", "tolar slovène");
    Ok(())
}

#[test]
fn testRetrieveExpiredCurrenciesIn2007() -> Result<(), Error> {
    set_up();
    let choices = choices(
        &CASE,
        arr![
            "choice_translation_locale" => "fr",
            "legal_tender" => true,
            "active_at" => Value::Null,
            // The SIT currency expired on 2007-01-14.
            "not_active_at" => utc_date("2007-01-15"),
        ],
    )?;

    assert_contains_choice(&choices, "SIT", "tolar slovène");
    Ok(())
}

/// The choice loader is cached per process on a key built from the options.
/// `active_at` and `not_active_at` select opposite sets of currencies, so
/// building both in the same process must not make the second form reuse
/// the choice list of the first one.
#[test]
fn testActiveAtAndNotActiveAtDoNotShareTheirChoiceListForTheSameDate() -> Result<(), Error> {
    set_up();
    // The SIT currency expired on 2007-01-14.
    let date = utc_date("2007-01-15");
    let sit = choice("SIT", "tolar slovène");

    let factory = base::factory();
    let view_choices = |options| -> Result<_, Error> {
        let view = factory
            .create(CASE.tested_type, Value::Null, options)?
            .create_view(None)?;
        Ok(match view.var("choices") {
            Value::Array(choices) => choices,
            _ => php2rs_compatibility_tools::value::PhpArray::new(),
        })
    };

    let active_choices = view_choices(arr![
        "choice_translation_locale" => "fr",
        "legal_tender" => true,
        "active_at" => date.clone(),
    ])?;

    let not_active_choices = view_choices(arr![
        "choice_translation_locale" => "fr",
        "legal_tender" => true,
        "active_at" => Value::Null,
        "not_active_at" => date,
    ])?;

    assert!(!contains_equals(&active_choices, &sit));
    assert!(contains_equals(&not_active_choices, &sit));
    Ok(())
}

#[test]
fn testNullActiveAtListsLegalTenderCurrenciesWhateverTheirDates() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["active_at" => Value::Null])?;

    let values = values(&choices);

    assert!(values.iter().any(|v| v == "EUR"));
    assert!(values.iter().any(|v| v == "SIT"));
    assert!(!values.iter().any(|v| v == "USN"));
    Ok(())
}

#[test]
fn testNullActiveAtListsNonLegalTenderCurrenciesWhateverTheirDates() -> Result<(), Error> {
    set_up();
    let choices = choices(
        &CASE,
        arr!["active_at" => Value::Null, "legal_tender" => false],
    )?;

    let values = values(&choices);

    assert!(values.iter().any(|v| v == "USN"));
    assert!(!values.iter().any(|v| v == "EUR"));
    assert!(!values.iter().any(|v| v == "SIT"));
    Ok(())
}

#[test]
fn testAnExceptionShouldBeThrownWhenTheActiveAtAndNotActiveAtOptionsAreBothSet() {
    set_up();
    let result = choices(
        &CASE,
        arr![
            "active_at" => utc_date("now"),
            "not_active_at" => utc_date("now"),
        ],
    );

    let Err(error) = result else {
        panic!("expected an InvalidOptionsException");
    };
    assert!(error.is_a("Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException"));
    assert!(
        error
            .message
            .contains("The \"active_at\" and \"not_active_at\" options cannot be used together.")
    );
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
