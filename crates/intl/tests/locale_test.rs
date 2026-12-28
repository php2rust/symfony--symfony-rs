//! Upstream: symfony/intl Tests/LocaleTest.php

use php2rs_rustfony_intl::Locale;

use crate::resource_bundle_test_case::set_up;

/// `provideGetFallbackTests()`, with `locale_parse()` available.
const GET_FALLBACK_TESTS: [(Option<&str>, &str); 9] = [
    (Some("sl_Latn_IT"), "sl_Latn_IT_nedis"),
    (Some("sl_Latn"), "sl_Latn_IT"),
    (Some("fr"), "fr_FR"),
    (Some("fr"), "fr-FR"),
    (Some("en"), "fr"),
    (Some("root"), "en"),
    (None, "root"),
    (Some("sl_Latn_IT"), "sl-Latn-IT-nedis"),
    (Some("sl_Latn"), "sl-Latn_IT"),
];

#[test]
fn testGetFallback() {
    set_up();
    for (expected, locale) in GET_FALLBACK_TESTS {
        assert_eq!(
            expected.map(str::to_owned),
            Locale::get_fallback(locale),
            "{locale}"
        );
    }
}

#[test]
fn testNoDefaultFallback() {
    set_up();
    let prev = Locale::get_default_fallback();
    Locale::set_default_fallback(None);
    assert_eq!(Some("nl".to_owned()), Locale::get_fallback("nl_NL"));
    assert_eq!(None, Locale::get_fallback("nl"));
    assert_eq!(None, Locale::get_fallback("root"));
    Locale::set_default_fallback(prev.as_deref());
}

#[test]
fn testDefaultRootFallback() {
    set_up();
    let prev = Locale::get_default_fallback();
    Locale::set_default_fallback(Some("root"));
    assert_eq!(Some("nl".to_owned()), Locale::get_fallback("nl_NL"));
    assert_eq!(Some("root".to_owned()), Locale::get_fallback("nl"));
    assert_eq!(None, Locale::get_fallback("root"));
    Locale::set_default_fallback(prev.as_deref());
}

#[test]
fn testLongLocaleFallback() {
    set_up();
    let locale = concat!(
        "LC_TYPE=fr_FR.UTF-8;LC_NUMERIC=C;LC_TIME=fr_FR.UTF-8;LC_COLLATE=fr_FR.UTF-8;",
        "LC_MONETARY=fr_FR.UTF-8;LC_MESSAGES=fr_FR.UTF-8;LC_PAPER=fr_FR.UTF-8;LC_NAME=fr_FR.UTF-8;",
        "LC_ADDRESS=fr_FR.UTF-8;LC_TELEPHONE=fr_FR.UTF-8;LC_MEASUREMENT=fr_FR.UTF-8;LC_IDENTIFICATION=fr_FR.UTF-8"
    );
    assert_eq!(None, Locale::get_fallback(locale));
}
