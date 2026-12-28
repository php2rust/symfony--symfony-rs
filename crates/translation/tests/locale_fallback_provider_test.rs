//! LocaleFallbackProviderTest.php at symfony/translation v8.2.2. Names,
//! data sets and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/LocaleFallbackProviderTest.php

use php2rs_rustfony_translation::{Class, LocaleFallbackProvider};

fn compute(provider: &LocaleFallbackProvider, locale: &str) -> Vec<String> {
    provider
        .compute_fallback_locales(locale)
        .expect("fallbacks")
}

fn provider(fallbacks: &[&str]) -> LocaleFallbackProvider {
    LocaleFallbackProvider::new(fallbacks.iter().map(|l| (*l).to_owned()).collect())
        .expect("provider")
}

#[test]
fn testConstructorValidatesLocales() {
    let e = LocaleFallbackProvider::new(vec!["en".into(), "invalid locale!".into()])
        .expect_err("invalid");
    assert_eq!(*e.class(), Class::InvalidArgument);
}

#[test]
fn testComputeFallbackLocalesValidatesLocale() {
    let e = LocaleFallbackProvider::default()
        .compute_fallback_locales("invalid locale!")
        .expect_err("invalid");
    assert_eq!(*e.class(), Class::InvalidArgument);
}

#[test]
fn testComputeFallbackLocalesShortensSubTags() {
    assert_eq!(compute(&provider(&[]), "en_US"), ["en"]);
}

#[test]
fn testComputeFallbackLocalesUsesIcuParents() {
    for (name, locale, expected) in [
        ("ICU root parent terminates chain", "az_Cyrl", &[][..]),
        ("ICU explicit parent chain", "en_150", &["en_001", "en"][..]),
        (
            "locale sub-tag shortening",
            "sl_Latn_IT",
            &["sl_Latn", "sl"][..],
        ),
    ] {
        assert_eq!(compute(&provider(&[]), locale), expected, "{name}");
    }
}

#[test]
fn testComputeFallbackLocalesAppendsUltimateFallbacks() {
    assert_eq!(
        compute(&provider(&["de", "fr"]), "en_US"),
        ["en", "de", "fr"]
    );
}

#[test]
fn testComputeFallbackLocalesExcludesOriginFromUltimateFallbacks() {
    assert_eq!(compute(&provider(&["en_US", "fr"]), "en_US"), ["en", "fr"]);
}

#[test]
fn testComputeFallbackLocalesReturnsUniqueLocales() {
    // en_US -> en (sub-tag shortening) -> en (ultimate fallback, duplicate)
    assert_eq!(compute(&provider(&["en", "fr"]), "en_US"), ["en", "fr"]);
}

#[test]
fn testComputeFallbackLocalesForRootIcuParentReturnsEmpty() {
    // az_Cyrl has ICU explicit parent 'root', meaning no fallback chain
    assert_eq!(compute(&provider(&[]), "az_Cyrl"), Vec::<String>::new());
}

#[test]
fn testValidateLocalePassesForValidLocales() {
    for locale in ["en", "en_US", "en-US", "fr_FR.UTF8", "sr@latin", ""] {
        assert!(
            LocaleFallbackProvider::validate_locale(locale).is_ok(),
            "{locale}"
        );
    }
}

#[test]
fn testValidateLocaleThrowsForInvalidLocales() {
    for locale in INVALID_LOCALES {
        let e = LocaleFallbackProvider::validate_locale(locale).expect_err(locale);
        assert_eq!(*e.class(), Class::InvalidArgument);
    }
}

/// `provideInvalidLocales()`.
pub const INVALID_LOCALES: [&str; 11] = [
    "fr FR",
    "français",
    "fr+en",
    "utf#8",
    "fr&en",
    "fr~FR",
    " fr",
    "fr ",
    "fr*",
    "fr/FR",
    "fr\\FR",
];
