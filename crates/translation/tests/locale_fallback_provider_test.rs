//! Port of Symfony\Component\Translation\Tests\LocaleFallbackProviderTest.php.
//!
//! Upstream: symfony/translation Tests/LocaleFallbackProviderTest.php

use php_value::PhpString;
use symfony_translation::{Class, LocaleFallbackProvider};

fn locales(list: &[&str]) -> Vec<PhpString> {
    list.iter().map(|l| PhpString::from(*l)).collect()
}

fn provider(fallbacks: &[&str]) -> LocaleFallbackProvider {
    LocaleFallbackProvider::new(locales(fallbacks)).unwrap()
}

#[test]
fn testConstructorValidatesLocales() {
    let e = LocaleFallbackProvider::new(locales(&["en", "invalid locale!"])).unwrap_err();
    assert_eq!(*e.class(), Class::InvalidArgument);
}

#[test]
fn testComputeFallbackLocalesValidatesLocale() {
    let e = provider(&[])
        .compute_fallback_locales(b"invalid locale!")
        .unwrap_err();
    assert_eq!(*e.class(), Class::InvalidArgument);
}

#[test]
fn testComputeFallbackLocalesShortensSubTags() {
    assert_eq!(
        provider(&[]).compute_fallback_locales(b"en_US").unwrap(),
        locales(&["en"])
    );
}

#[test]
fn testComputeFallbackLocalesUsesIcuParents() {
    // provideIcuParentLocales()
    for (locale, expected) in [
        // ICU root parent terminates chain
        ("az_Cyrl", &[][..]),
        // ICU explicit parent chain
        ("en_150", &["en_001", "en"][..]),
        // locale sub-tag shortening
        ("sl_Latn_IT", &["sl_Latn", "sl"][..]),
    ] {
        assert_eq!(
            provider(&[])
                .compute_fallback_locales(locale.as_bytes())
                .unwrap(),
            locales(expected),
            "{locale}"
        );
    }
}

#[test]
fn testComputeFallbackLocalesAppendsUltimateFallbacks() {
    let result = provider(&["de", "fr"])
        .compute_fallback_locales(b"en_US")
        .unwrap();

    assert_eq!(result, locales(&["en", "de", "fr"]));
}

#[test]
fn testComputeFallbackLocalesExcludesOriginFromUltimateFallbacks() {
    let result = provider(&["en_US", "fr"])
        .compute_fallback_locales(b"en_US")
        .unwrap();

    assert_eq!(result, locales(&["en", "fr"]));
}

#[test]
fn testComputeFallbackLocalesReturnsUniqueLocales() {
    // en_US -> en (sub-tag shortening) -> en (ultimate fallback, duplicate)
    let result = provider(&["en", "fr"])
        .compute_fallback_locales(b"en_US")
        .unwrap();

    assert_eq!(result, locales(&["en", "fr"]));
}

#[test]
fn testComputeFallbackLocalesForRootIcuParentReturnsEmpty() {
    // az_Cyrl has ICU explicit parent 'root', meaning no fallback chain
    assert_eq!(
        provider(&[]).compute_fallback_locales(b"az_Cyrl").unwrap(),
        Vec::<PhpString>::new()
    );
}

#[test]
fn testValidateLocalePassesForValidLocales() {
    // provideValidLocales()
    for locale in ["en", "en_US", "en-US", "fr_FR.UTF8", "sr@latin", ""] {
        LocaleFallbackProvider::validate_locale(locale.as_bytes()).unwrap();
    }
}

#[test]
fn testValidateLocaleThrowsForInvalidLocales() {
    // provideInvalidLocales()
    for locale in [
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
    ] {
        let e = LocaleFallbackProvider::validate_locale(locale.as_bytes()).unwrap_err();
        assert_eq!(*e.class(), Class::InvalidArgument, "{locale}");
        assert_eq!(
            e.get_message(),
            format!("Invalid \"{locale}\" locale.").as_bytes()
        );
    }
}
