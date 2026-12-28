//! Port of Extension/Core/Type/TimezoneTypeTest.php.
//!
//! testIntlTimeZoneInputWithBc and testIntlTimeZoneInputWithBcAndIntl are
//! not ported: upstream skips them for an ICU with `TZData` 2017 or later,
//! and this port has ICU 78.3's zones.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/TimezoneTypeTest.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::intl::IntlTimeZone;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::choice_list::values::choice_list_of;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::timezone_type;
use php2rs_rustfony_form::intl_time_zone::intl_time_zone_value;
use symfony_deprecation_contracts::collect;

use super::base_type_test_case::{self as base, Case, assert_identical};
use super::intl_type_test_case::{assert_contains_choice, choices};
use crate::common::{assert_equals, assert_exception};

const CASE: Case = Case::new(timezone_type::CLASS);

/// `new \DateTimeZone($name)`.
fn zone(name: &str) -> Value {
    let Ok(zone) = DateTimeZone::new(name) else {
        panic!("no zone {name}");
    };
    Value::new_object(zone)
}

/// `\IntlTimeZone::createTimeZone($id)`.
fn intl_zone(id: &str) -> Value {
    let Ok(zone) = IntlTimeZone::create_time_zone(id) else {
        panic!("no zone {id}");
    };
    intl_time_zone_value(zone)
}

#[test]
fn testTimezonesAreSelectable() -> Result<(), Error> {
    let choices = choices(&CASE, arr![])?;

    assert_contains_choice(&choices, "Africa/Kinshasa", "Africa / Kinshasa");
    assert_contains_choice(&choices, "America/New_York", "America / New York");
    Ok(())
}

#[test]
fn testRegionsOptionIsDeprecated() -> Result<(), Error> {
    let (form, deprecations) = collect(|| {
        base::factory().create(
            CASE.tested_type,
            Value::Null,
            arr!["regions" => DateTimeZone::EUROPE],
        )
    });
    form?;

    let messages: Vec<_> = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect();
    assert_eq!(
        vec![
            "Since symfony/form 8.2: The \"regions\" option is deprecated. It has had no effect since 5.0 and will be removed in 9.0."
        ],
        messages
    );
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let empty_data = Value::from("Africa/Kinshasa");
    let expected_data = Value::from("Africa/Kinshasa");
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

/// Checks that a field with the `input` option shows `America/New_York`
/// and reads submitted zones back as `zone` makes them.
fn assert_zone_input(input: &str, zone: fn(&str) -> Value) -> Result<(), Error> {
    let factory = base::factory();
    let form = factory.create(
        CASE.tested_type,
        zone("America/New_York"),
        arr!["input" => input],
    )?;

    assert_identical(
        &Value::from("America/New_York"),
        &form.create_view(None)?.var("value"),
    );

    form.submit(Value::from("Europe/Amsterdam"), true)?;

    assert_equals(&zone("Europe/Amsterdam"), &form.get_data()?);

    let form = factory.create(
        CASE.tested_type,
        Value::from(PhpArray::list([zone("America/New_York")])),
        arr!["input" => input, "multiple" => true],
    )?;

    assert_identical(
        &Value::from(list!["America/New_York"]),
        &form.create_view(None)?.var("value"),
    );

    form.submit(Value::from(list!["Europe/Amsterdam", "Europe/Paris"]), true)?;

    assert_equals(
        &Value::from(PhpArray::list([
            zone("Europe/Amsterdam"),
            zone("Europe/Paris"),
        ])),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testDateTimeZoneInput() -> Result<(), Error> {
    assert_zone_input("datetimezone", zone)
}

#[test]
fn testDateTimeZoneInputWithBc() -> Result<(), Error> {
    let form = base::factory().create(
        CASE.tested_type,
        Value::Null,
        arr!["input" => "datetimezone"],
    )?;
    form.submit(Value::from("Europe/Saratov"), true)?;

    assert_equals(&zone("Europe/Saratov"), &form.get_data()?);
    let Some(choice_list) =
        choice_list_of(&form.get_config().get_attribute("choice_list", Value::Null))
    else {
        panic!("no choice list");
    };
    assert!(
        choice_list
            .get_values()?
            .iter()
            .any(|(_, value)| value.identical(&Value::from("Europe/Saratov")))
    );
    Ok(())
}

#[test]
fn testIntlTimeZoneInput() -> Result<(), Error> {
    assert_zone_input("intltimezone", intl_zone)
}

#[test]
fn testTimezonesAreSelectableWithIntl() -> Result<(), Error> {
    // IntlTestHelper::requireIntl($this)
    php2rs_compatibility_tools::intl::Locale::set_default("en");

    let choices = choices(&CASE, arr!["intl" => true])?;

    assert_contains_choice(
        &choices,
        "Europe/Amsterdam",
        "Central European Time (Amsterdam)",
    );
    assert_contains_choice(&choices, "Etc/UTC", "Coordinated Universal Time");
    Ok(())
}

/// `$form->getConfig()->getAttribute('choice_list')->getValues()`.
fn choice_list_values(form: &FormRef) -> Result<Vec<Value>, Error> {
    let choice_list = form.get_config().get_attribute("choice_list", Value::Null);
    let Some(choice_list) = choice_list_of(&choice_list) else {
        panic!("no choice list");
    };
    Ok(choice_list.get_values()?.values().cloned().collect())
}

/// `$this->factory->create(static::TESTED_TYPE, $data, ['intl' => $intl])`.
fn create_intl(data: impl Into<Value>, intl: bool) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, data.into(), arr!["intl" => intl])
}

#[test]
fn testIntlTimezonesOfferTheCanonicalIdentifier() -> Result<(), Error> {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
    let values = choice_list_values(&create_intl(Value::Null, true)?)?;
    let offered = |zone: &str| values.contains(&Value::from(zone));

    assert!(offered("Asia/Kolkata"));
    assert!(!offered("Asia/Calcutta"));

    assert!(offered("Pacific/Chuuk"));
    assert!(!offered("Pacific/Truk"));
    Ok(())
}

/// `provideAliasedIdentifiers()`.
const ALIASED_IDENTIFIERS: [(&str, bool, &str, &str); 5] = [
    (
        "alias offered before",
        true,
        "Asia/Calcutta",
        "Asia/Kolkata",
    ),
    (
        "canonical offered before",
        true,
        "Europe/Kiev",
        "Europe/Kyiv",
    ),
    (
        "offered identifier is left alone",
        true,
        "Asia/Kolkata",
        "Asia/Kolkata",
    ),
    (
        "identifier absent from the ICU data",
        true,
        "UTC",
        "Etc/UTC",
    ),
    (
        "identifier absent from the PHP list",
        false,
        "Etc/UTC",
        "UTC",
    ),
];

#[test]
fn testAnAliasIsResolvedToTheOfferedIdentifier() -> Result<(), Error> {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
    for (name, intl, alias, offered) in ALIASED_IDENTIFIERS {
        let form = create_intl(Value::Null, intl)?;
        form.submit(Value::from(alias), true)?;

        assert!(form.is_valid()?, "{name}");
        assert_eq!(Value::from(offered), form.get_data()?, "{name}");

        let view = create_intl(alias, intl)?.create_view(None)?;

        assert_eq!(Value::from(offered), view.var("value"), "{name}");
        let values = choice_list_values(&form)?;
        assert!(values.contains(&Value::from(offered)), "{name}");
    }
    Ok(())
}

#[test]
fn testUnknownIdentifierIsNotSubmittable() -> Result<(), Error> {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
    // provideIntlOption()
    for intl in [true, false] {
        let form = create_intl(Value::Null, intl)?;
        form.submit(Value::from("Not/AZone"), true)?;

        assert!(!form.is_valid()?, "{intl}");
        assert_identical(&Value::Null, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleOptionWithIntl() -> Result<(), Error> {
    let choices = choices(
        &CASE,
        arr!["intl" => true, "choice_translation_locale" => "uk"],
    )?;

    assert_contains_choice(
        &choices,
        "Europe/Amsterdam",
        "за центральноєвропейським часом (Амстердам)",
    );
    assert_contains_choice(&choices, "Etc/UTC", "за всесвітнім координованим часом");
    Ok(())
}

#[test]
fn testChoiceTranslationLocaleOptionWithoutIntl() {
    let result = base::factory().create(
        CASE.tested_type,
        Value::Null,
        arr!["choice_translation_locale" => "uk"],
    );

    if let Err(error) = &result {
        assert_eq!(
            "The \"choice_translation_locale\" option can only be used if the \"intl\" option is set to true.",
            error.message
        );
    }
    assert_exception("LogicException", result.map(drop));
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
