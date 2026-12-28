//! `setUpBeforeClass()` turns the user-assigned codes on; here each test
//! does, as `withUserAssigned()` is kept per thread.
//!
//! Upstream: symfony/intl Tests/CountriesWithUserAssignedTest.php
#![allow(clippy::expect_used)]

use std::collections::HashMap;

use php2rs_rustfony_intl::Countries;

use crate::resource_bundle_test_case::{
    assert_missing, constant, entries, for_each_locale, json, keys, list, locale_aliases, map,
    sorted, values,
};

const T: &str = "CountriesWithUserAssignedTest";

fn set_up() {
    crate::resource_bundle_test_case::set_up();
    // @see CountriesEnvVarTest for ENV var interaction
    Countries::with_user_assigned(Some(true));
}

fn alpha2_to_alpha3() -> HashMap<String, String> {
    map(T, "ALPHA2_TO_ALPHA3_WITH_USER_ASSIGNED")
        .into_iter()
        .map(|(k, v)| (k, v.as_str().expect("a code").to_owned()))
        .collect()
}

#[test]
fn testAllGettersGenerateTheSameDataSetCount() {
    set_up();
    let expected = list(T, "COUNTRIES_WITH_USER_ASSIGNED").len();
    let alpha2_count = Countries::get_country_codes().expect("codes").len();
    let alpha3_count = Countries::get_alpha3_codes().expect("codes").len();
    let numeric_codes_count = Countries::get_numeric_codes().expect("codes").len();
    let names_count = Countries::get_names(None).expect("names").len();

    // we compare against our test list to check that optional user assigned is included
    assert_eq!(expected, names_count, "Names count does not match");
    assert_eq!(expected, alpha2_count, "Alpha 2 count does not match");
    assert_eq!(expected, alpha3_count, "Alpha 3 count does not match");
    assert_eq!(
        expected, numeric_codes_count,
        "Numeric codes count does not match"
    );
}

#[test]
fn testGetCountryCodes() {
    set_up();
    assert_eq!(
        list(T, "COUNTRIES_WITH_USER_ASSIGNED"),
        Countries::get_country_codes().expect("codes")
    );
}

#[test]
fn testGetNames() {
    set_up();
    let expected = sorted(list(T, "COUNTRIES_WITH_USER_ASSIGNED"));
    for_each_locale(|display_locale| {
        let countries = keys(&Countries::get_names(Some(display_locale))?);
        // Can't use assertSame(), because country names differ in different locales
        // we want to know that both arrays are canonically equal though
        assert_eq!(expected, sorted(countries), "{display_locale}");
        Ok(())
    });
}

/// This test is for backward compatibility; testGetNames already checks
/// `XK` is included.
#[test]
fn testGetNamesSupportsAliases() {
    set_up();
    for (alias, of_locale) in locale_aliases() {
        assert_eq!(
            entries(&Countries::get_names(Some(&of_locale)).expect("names")),
            entries(&Countries::get_names(Some(&alias)).expect("names")),
            "{alias} => {of_locale}"
        );
    }
}

/// This test is for backward compatibility; testGetNames already checks
/// `XK` is included.
#[test]
fn testGetName() {
    set_up();
    for_each_locale(|display_locale| {
        let names = Countries::get_names(Some(display_locale))?;
        for (country, name) in keys(&names).into_iter().zip(values(&names)) {
            assert_eq!(
                name,
                Countries::get_name(&country, Some(display_locale))?,
                "{country}"
            );
        }
        Ok(())
    });
}

#[test]
fn testLocaleAliasesAreLoaded() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("zh_TW");
    let country_name_zh_tw = Countries::get_name("AD", None).expect("name");

    php2rs_compatibility_tools::intl::Locale::set_default("zh_Hant_TW");
    let country_name_hant_zh_tw = Countries::get_name("AD", None).expect("name");

    php2rs_compatibility_tools::intl::Locale::set_default("zh");
    let country_name_zh = Countries::get_name("AD", None).expect("name");

    assert_eq!(
        country_name_zh_tw, country_name_hant_zh_tw,
        "zh_TW is an alias to zh_Hant_TW"
    );
    assert_ne!(
        country_name_zh, country_name_zh_tw,
        "zh_TW does not fall back to zh"
    );
}

#[test]
fn testGetNameWithInvalidCountryCode() {
    set_up();
    assert_missing(Countries::get_name("PAL", None)); // PSE is commonly confused with PAL
}

#[test]
fn testExists() {
    set_up();
    assert!(Countries::exists("NL").expect("exists"));
    assert!(Countries::exists("XK").expect("exists"));
    assert!(!Countries::exists("ZZ").expect("exists"));
}

#[test]
fn testGetAlpha3Codes() {
    set_up();
    assert_eq!(
        *constant(T, "ALPHA2_TO_ALPHA3_WITH_USER_ASSIGNED"),
        json(&Countries::get_alpha3_codes().expect("codes"))
    );
}

#[test]
fn testGetAlpha3Code() {
    set_up();
    let alpha2_to_alpha3 = alpha2_to_alpha3();
    for country in list(T, "COUNTRIES_WITH_USER_ASSIGNED") {
        assert_eq!(
            alpha2_to_alpha3[&country],
            Countries::get_alpha3_code(&country).expect("code")
        );
    }
}

#[test]
fn testGetAlpha2Code() {
    set_up();
    let alpha2_to_alpha3 = alpha2_to_alpha3();
    for alpha2_code in list(T, "COUNTRIES_WITH_USER_ASSIGNED") {
        let alpha3_code = &alpha2_to_alpha3[&alpha2_code];
        assert_eq!(
            alpha2_code,
            Countries::get_alpha2_code(alpha3_code).expect("code")
        );
    }
}

#[test]
fn testAlpha3CodeExists() {
    set_up();
    assert!(Countries::alpha3_code_exists("ALB").expect("exists"));
    assert!(Countries::alpha3_code_exists("DEU").expect("exists"));
    assert!(Countries::alpha3_code_exists("XKK").expect("exists"));
    assert!(!Countries::alpha3_code_exists("DE").expect("exists"));
    assert!(!Countries::alpha3_code_exists("URU").expect("exists"));
    assert!(!Countries::alpha3_code_exists("ZZZ").expect("exists"));
}

#[test]
fn testGetAlpha3Name() {
    set_up();
    let alpha2_to_alpha3 = alpha2_to_alpha3();
    for_each_locale(|display_locale| {
        let names = Countries::get_names(Some(display_locale))?;
        for (alpha2, name) in keys(&names).into_iter().zip(values(&names)) {
            let alpha3 = &alpha2_to_alpha3[&alpha2];
            assert_eq!(
                name,
                Countries::get_alpha3_name(alpha3, Some(display_locale))?,
                "{alpha3}"
            );
        }
        Ok(())
    });
}

#[test]
fn testGetAlpha3NameWithInvalidCountryCode() {
    set_up();
    assert_missing(Countries::get_alpha3_name("ZZZ", None));
}

#[test]
fn testGetAlpha3Names() {
    set_up();
    let alpha3_values = sorted(alpha2_to_alpha3().into_values().collect());
    for_each_locale(|display_locale| {
        let names = Countries::get_alpha3_names(Some(display_locale))?;
        assert_eq!(alpha3_values, sorted(keys(&names)), "{display_locale}");

        let alpha2_names = Countries::get_names(Some(display_locale))?;
        assert_eq!(
            sorted(values(&alpha2_names)),
            sorted(values(&names)),
            "{display_locale}"
        );
        Ok(())
    });
}

#[test]
fn testGetNumericCodes() {
    set_up();
    assert_eq!(
        *constant(T, "ALPHA2_TO_NUMERIC_WITH_USER_ASSIGNED"),
        json(&Countries::get_numeric_codes().expect("codes"))
    );
}

#[test]
fn testGetNumericCode() {
    set_up();
    let alpha2_to_numeric: HashMap<_, _> = map(T, "ALPHA2_TO_NUMERIC_WITH_USER_ASSIGNED")
        .into_iter()
        .collect();
    for country in list(T, "COUNTRIES_WITH_USER_ASSIGNED") {
        assert_eq!(
            alpha2_to_numeric[&country].as_str().expect("a code"),
            Countries::get_numeric_code(&country).expect("code")
        );
    }
}

#[test]
fn testNumericCodeExists() {
    set_up();
    assert!(Countries::numeric_code_exists("250").expect("exists"));
    assert!(Countries::numeric_code_exists("008").expect("exists"));
    assert!(Countries::numeric_code_exists("716").expect("exists"));
    assert!(Countries::numeric_code_exists("983").expect("exists")); // this is `XK`
    assert!(!Countries::numeric_code_exists("667").expect("exists"));
}

#[test]
fn testGetAlpha2FromNumeric() {
    set_up();
    let alpha2_to_numeric = map(T, "ALPHA2_TO_NUMERIC_WITH_USER_ASSIGNED");
    // `array_flip()`: the last alpha-2 code of a numeric code wins.
    let alpha2_lookup: HashMap<_, _> = alpha2_to_numeric
        .iter()
        .map(|(alpha2, numeric)| (numeric.as_str().expect("a code"), alpha2.clone()))
        .collect();
    for (_, numeric) in &alpha2_to_numeric {
        let numeric = numeric.as_str().expect("a code");
        assert_eq!(
            alpha2_lookup[numeric],
            Countries::get_alpha2_from_numeric(numeric).expect("code")
        );
    }
}

#[test]
fn testNumericCodesDoNotContainDenyListItems() {
    set_up();
    let numeric_codes = keys(&Countries::get_numeric_codes().expect("codes"));
    for code in ["EZ", "XA", "ZZ"] {
        assert!(!numeric_codes.iter().any(|c| c == code), "{code}");
    }
}
