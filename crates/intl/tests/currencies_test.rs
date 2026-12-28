//! Upstream: symfony/intl Tests/CurrenciesTest.php
#![allow(clippy::expect_used)]

use std::collections::BTreeMap;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_rustfony_intl::{Currencies, Error, Validity};

use crate::resource_bundle_test_case::{
    assert_missing, entries, for_each_locale, json, keys, list, locale_aliases, map, set_up,
    sorted, values,
};

const T: &str = "CurrenciesTest";

/// `new \DateTimeImmutable($date, new \DateTimeZone('Etc/UTC'))`.
fn date(text: &str) -> DateTimeImmutable {
    let utc = DateTimeZone::new("Etc/UTC").expect("Etc/UTC");
    DateTimeImmutable::new(text, Some(&utc)).expect("a date")
}

/// `$legalTender, $active, $date, $includeUndated`.
fn validity(
    legal_tender: Option<bool>,
    active: Option<bool>,
    date: Option<&DateTimeImmutable>,
) -> Validity<'_> {
    Validity {
        legal_tender,
        active,
        date,
        include_undated: true,
    }
}

fn alpha3_to_numeric() -> Vec<(String, i64)> {
    map(T, "ALPHA3_TO_NUMERIC")
        .into_iter()
        .map(|(k, v)| (k, v.as_i64().expect("a numeric code")))
        .collect()
}

/// `getNumericToAlpha3Mapping()`.
fn numeric_to_alpha3() -> BTreeMap<i64, Vec<String>> {
    let mut numeric_to_alpha3 = BTreeMap::<i64, Vec<String>>::new();
    for (alpha3, numeric) in alpha3_to_numeric() {
        numeric_to_alpha3.entry(numeric).or_default().push(alpha3);
    }
    numeric_to_alpha3
}

#[test]
fn testGetCurrencyCodes() {
    set_up();
    assert_eq!(
        list(T, "CURRENCIES"),
        Currencies::get_currency_codes().expect("codes")
    );
}

#[test]
fn testGetNames() {
    set_up();
    let currencies = list(T, "CURRENCIES");
    for_each_locale(|display_locale| {
        let names = Currencies::get_names(Some(display_locale))?;
        assert_eq!(currencies, sorted(keys(&names)), "{display_locale}");

        // Names should be sorted
        let sorted_names: Vec<(String, String)> =
            keys(&names).into_iter().zip(values(&names)).collect();
        let mut names = sorted_names.clone();
        let collator =
            php2rs_compatibility_tools::intl::Collator::new(display_locale).expect("a collator");
        collator.asort(&mut names).expect("sorted");
        assert_eq!(sorted_names, names, "{display_locale}");
        Ok(())
    });
}

#[test]
fn testGetNamesDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    assert_eq!(
        json(&Currencies::get_names(Some("de_AT")).expect("names")),
        json(&Currencies::get_names(None).expect("names"))
    );
}

#[test]
fn testGetNamesSupportsAliases() {
    set_up();
    for (alias, of_locale) in locale_aliases() {
        // Can't use assertSame(), because some aliases contain scripts with
        // different collation (=order of output) than their aliased locale
        // e.g. sr_Latn_ME => sr_ME
        assert_eq!(
            entries(&Currencies::get_names(Some(&of_locale)).expect("names")),
            entries(&Currencies::get_names(Some(&alias)).expect("names")),
            "{alias} => {of_locale}"
        );
    }
}

#[test]
fn testGetName() {
    set_up();
    for_each_locale(|display_locale| {
        let expected = Currencies::get_names(Some(display_locale))?;
        for (currency, name) in keys(&expected).into_iter().zip(values(&expected)) {
            assert_eq!(
                name,
                Currencies::get_name(&currency, Some(display_locale))?,
                "{currency}"
            );
        }
        Ok(())
    });
}

#[test]
fn testGetNameDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    let expected = Currencies::get_names(Some("de_AT")).expect("names");
    for (currency, name) in keys(&expected).into_iter().zip(values(&expected)) {
        assert_eq!(name, Currencies::get_name(&currency, None).expect("name"));
    }
}

#[test]
fn testGetSymbol() {
    set_up();
    let currencies = Currencies::get_currency_codes().expect("codes");
    for display_locale in crate::resource_bundle_test_case::locales() {
        for currency in &currencies {
            let symbol = Currencies::get_symbol(currency, Some(&display_locale)).expect("symbol");
            assert!(symbol.chars().count() > 0, "{currency} in {display_locale}");
        }
    }
}

#[test]
fn testGetFractionDigits() {
    set_up();
    for currency in list(T, "CURRENCIES") {
        // ensure each currency code has a corresponding fraction digit
        Currencies::get_fraction_digits(&currency).expect("fraction digits");
    }
}

#[test]
fn testGetRoundingIncrement() {
    set_up();
    for currency in list(T, "CURRENCIES") {
        // assertIsNumeric(): an int.
        Currencies::get_rounding_increment(&currency).expect("rounding increment");
    }
}

#[test]
fn testGetNumericCode() {
    set_up();
    for (currency, numeric) in alpha3_to_numeric() {
        assert_eq!(
            numeric,
            Currencies::get_numeric_code(&currency).expect("code"),
            "{currency}"
        );
    }
}

#[test]
fn testGetNumericCodeFailsIfNoNumericEquivalent() {
    set_up();
    let with_numeric: Vec<String> = alpha3_to_numeric().into_iter().map(|(c, _)| c).collect();
    for currency in list(T, "CURRENCIES") {
        if !with_numeric.contains(&currency) {
            assert_missing(Currencies::get_numeric_code(&currency));
        }
    }
}

#[test]
fn testForNumericCode() {
    set_up();
    for (numeric, expected) in numeric_to_alpha3() {
        let actual = Currencies::for_numeric_code(numeric).expect("currencies");
        // Make sure that a different array order doesn't break the test
        assert_eq!(sorted(expected), sorted(actual), "{numeric}");
    }
}

#[test]
fn testForNumericCodeFailsIfInvalidNumericCode() {
    set_up();
    let valid = numeric_to_alpha3();
    for numeric in (0..=1000).filter(|n| !valid.contains_key(n)) {
        assert_missing(Currencies::for_numeric_code(numeric));
    }
}

#[test]
fn testGetNameWithInvalidCurrencyCode() {
    set_up();
    assert_missing(Currencies::get_name("foo", None));
}

#[test]
fn testGetSymbolAndNameOfLocalizedSymbols() {
    set_up();
    let symbol = |code, locale| Currencies::get_symbol(code, Some(locale)).expect("symbol");
    let name = |code, locale| Currencies::get_name(code, Some(locale)).expect("name");
    assert_eq!("ARS", symbol("ARS", "en"));
    assert_eq!("$AR", symbol("ARS", "fr"));
    assert_eq!("peso argentin", name("ARS", "fr"));
    assert_eq!("A$", symbol("AUD", "en"));
    assert_eq!("$AU", symbol("AUD", "fr"));
    assert_eq!("$\u{A0}AU", symbol("AUD", "fr_CA"));
    assert_eq!("dollar australien", name("AUD", "fr_CA"));
}

#[test]
fn testExists() {
    set_up();
    assert!(Currencies::exists("EUR").expect("exists"));
    assert!(!Currencies::exists("XXX").expect("exists"));
}

#[test]
fn testBefCurrencyNoLongerExistIn2025() {
    set_up();
    let date = date("2025-01-01");
    assert!(
        !Currencies::is_valid_in_any_country("BEF", &validity(Some(true), Some(true), Some(&date)))
            .expect("valid")
    );
}

#[test]
fn testUsdCurrencyExistsInAtLeastOneCountryIn2025() {
    set_up();
    let date = date("2025-01-01");
    assert!(
        Currencies::is_valid_in_any_country("USD", &validity(Some(true), Some(true), Some(&date)))
            .expect("valid")
    );
}

#[test]
fn testCheCurrencyIsNotRecognizedLegallyAnywhere() {
    set_up();
    assert!(
        Currencies::is_valid_in_any_country("CHE", &validity(None, None, None)).expect("valid")
    );
}

#[test]
fn testEsbCurrencyIsNotLegalTenderSomewhere() {
    set_up();
    assert!(
        !Currencies::is_valid_in_any_country("ESB", &validity(Some(true), None, None))
            .expect("valid")
    );
}

/// USS is only described by an expiry date: it has a "to" but no "from".
/// Such a currency is not undated, so its expiry must still be honored.
#[test]
fn testUssCurrencyIsExpiredAfterItsEndDate() {
    set_up();
    let date = date("2025-01-01");
    assert!(
        !Currencies::is_valid_in_any_country("USS", &validity(None, Some(true), Some(&date)))
            .expect("valid")
    );
}

#[test]
fn testUssCurrencyIsActiveBeforeItsEndDate() {
    set_up();
    let date = date("2010-01-01");
    assert!(
        Currencies::is_valid_in_any_country("USS", &validity(None, Some(true), Some(&date)))
            .expect("valid")
    );
}

#[test]
fn testUssCurrencyIsReportedAsInactiveAfterItsEndDate() {
    set_up();
    let date = date("2025-01-01");
    assert!(
        Currencies::is_valid_in_any_country("USS", &validity(None, Some(false), Some(&date)))
            .expect("valid")
    );
}

#[test]
fn testExpiredUndatedStartCurrenciesAreExcludedFromTheirCountry() {
    set_up();
    let date = date("2025-01-01");
    let currencies = Currencies::for_country("US", &validity(None, Some(true), Some(&date)))
        .expect("currencies");
    assert!(!currencies.contains(&"USS".to_owned()));
}

#[test]
fn testCurrenciesOfSwitzerlandIn2025() {
    set_up();
    let date = date("2025-01-01");
    assert_eq!(
        vec!["CHF"],
        Currencies::for_country("CH", &validity(Some(true), Some(true), Some(&date)))
            .expect("currencies")
    );
}

#[test]
fn testBefCurrencyExistedLegallyInTheHistory() {
    set_up();
    let currencies =
        Currencies::for_country("BE", &validity(Some(true), None, None)).expect("currencies");
    assert!(currencies.contains(&"BEF".to_owned()));
}

#[test]
fn testBefCurrencyWasValidIn2001InBelgium() {
    set_up();
    let date = date("2001-01-01");
    assert!(
        Currencies::is_valid_in_country(
            "BE",
            "BEF",
            &validity(Some(true), Some(true), Some(&date))
        )
        .expect("valid")
    );
}

#[test]
fn testEurCurrencyIsValidIn2025InFrance() {
    set_up();
    let date = date("2025-01-01");
    assert!(
        Currencies::is_valid_in_country(
            "FR",
            "EUR",
            &validity(Some(true), Some(true), Some(&date))
        )
        .expect("valid")
    );
}

#[test]
fn testCheCurrencyIsValidInSwitzerland() {
    set_up();
    assert!(
        Currencies::is_valid_in_country("CH", "CHE", &validity(Some(false), None, None))
            .expect("valid")
    );
}

#[test]
fn testInactiveCurrenciesOfFranceIn2025() {
    set_up();
    let date = date("2025-01-01");
    assert_eq!(
        vec!["FRF"],
        Currencies::for_country("FR", &validity(None, Some(false), Some(&date)))
            .expect("currencies")
    );
}

#[test]
fn testUsdCurrencyDoesNotExistInFranceIn2025() {
    set_up();
    let date = date("2025-01-01");
    assert!(
        !Currencies::is_valid_in_country("FR", "USD", &validity(Some(true), None, Some(&date)))
            .expect("valid")
    );
}

#[test]
fn testChfCurrencyNotConsideredLegalTender() {
    set_up();
    assert!(
        !Currencies::is_valid_in_country("CH", "CHF", &validity(Some(false), None, None))
            .expect("valid")
    );
}

#[test]
fn testCheCurrencyIncluded() {
    set_up();
    let today = date("today");
    let validity = Validity {
        include_undated: true,
        ..validity(Some(false), Some(true), Some(&today))
    };
    assert!(Currencies::is_valid_in_country("CH", "CHE", &validity).expect("valid"));
}

#[test]
fn testCheCurrencyExcluded() {
    set_up();
    let today = date("today");
    let validity = Validity {
        include_undated: false,
        ..validity(Some(false), Some(true), Some(&today))
    };
    assert!(!Currencies::is_valid_in_country("CH", "CHE", &validity).expect("valid"));
}

/// Special case because the official dataset contains XXX to indicate
/// that Antartica has no currency, but it is excluded from the generated
/// data on purpose.
#[test]
fn testAntarticaHasNoCurrenciesIn2025() {
    set_up();
    let date = date("2025-01-01");
    assert_eq!(
        Vec::<String>::new(),
        Currencies::for_country("AQ", &validity(None, Some(true), Some(&date)))
            .expect("currencies")
    );
}

#[test]
fn testIsValidInCountryWithUnknownCurrencyThrowsException() {
    set_up();
    let e = Currencies::is_valid_in_country(
        "CH",
        "UNKNOWN-CURRENCY-FROM-ISO-4217",
        &Validity::default(),
    )
    .expect_err("an exception");
    assert!(matches!(e, Error::PhpInvalidArgument(_)));
    assert_eq!(
        "The currency UNKNOWN-CURRENCY-FROM-ISO-4217 does not exist.",
        e.message()
    );
}

#[test]
fn testIsValidInAnyCountryWithUnknownCurrencyThrowsException() {
    set_up();
    let e =
        Currencies::is_valid_in_any_country("UNKNOWN-CURRENCY-FROM-ISO-4217", &Validity::default())
            .expect_err("an exception");
    assert!(matches!(e, Error::PhpInvalidArgument(_)));
    assert_eq!(
        "The currency UNKNOWN-CURRENCY-FROM-ISO-4217 does not exist.",
        e.message()
    );
}
