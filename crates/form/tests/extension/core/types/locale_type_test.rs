//! Port of Extension/Core/Type/LocaleTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/LocaleTypeTest.php

use std::collections::HashSet;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::choice_list::view::ChoiceView;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::locale_type;
use symfony_intl::Locales;

use super::base_type_test_case::{self as base, Case};
use super::intl_type_test_case::{assert_contains_choice, choices};

/// `setUp()`: `IntlTestHelper::requireIntl($this)`, which sets the
/// default locale to `en`.
fn set_up() {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
}

const CASE: Case = Case::new(locale_type::CLASS);

#[test]
fn testLocalesAreSelectable() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr![])?;

    assert_contains_choice(&choices, "en", "English");
    assert_contains_choice(&choices, "en_GB", "English (United Kingdom)");
    assert_contains_choice(
        &choices,
        "zh_Hant_HK",
        "Chinese (Traditional, Hong Kong SAR China)",
    );
    Ok(())
}

#[test]
fn testLocalesWithTheSameTranslatedName() -> Result<(), Error> {
    set_up();
    let form = base::factory().create(
        CASE.tested_type,
        Value::Null,
        arr!["choice_translation_locale" => "zh_TW", "multiple" => true],
    )?;
    // Some versions of the locale data give gsw and de_CH the same name.
    let codes: Vec<String> = Locales::get_names(Some("zh_TW"))
        .unwrap_or_else(|error| panic!("{error:?}"))
        .keys()
        .map(|code| String::from_utf8_lossy(&code.bytes()).into_owned())
        .collect();
    let Value::Array(choices) = form.create_view(None)?.var("choices") else {
        panic!("no choices");
    };
    let labels: HashSet<String> = choices
        .values()
        .filter_map(|choice| {
            let view = choice.as_object()?.downcast_ref::<ChoiceView>()?;
            Some(view.label.to_php_string()?.to_string_lossy().into_owned())
        })
        .collect();
    let data = Value::from(PhpArray::list(
        codes.iter().map(|code| Value::from(code.as_str())),
    ));

    form.submit(data.clone(), true)?;

    assert!(form.is_valid()?);
    assert!(data.identical(&form.get_data()?));
    assert_eq!(codes.len(), labels.len());
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleOption() -> Result<(), Error> {
    set_up();
    let choices = choices(&CASE, arr!["choice_translation_locale" => "uk"])?;

    // Don't check objects for identity
    assert_contains_choice(&choices, "en", "англійська");
    assert_contains_choice(&choices, "en_GB", "англійська (Велика Британія)");
    assert_contains_choice(&choices, "zh_Hant_TW", "китайська (традиційна, Тайвань)");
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
