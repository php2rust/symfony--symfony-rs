//! Port of symfony/string's `AsciiSluggerTest` (with ext-intl). The
//! emoji tests (`testSlugEmoji`, `testSlugEmojiWithSetLocale`,
//! `testHyphenatedLocaleUsesParentEmojiTransliterator`) need
//! symfony/emoji, which is not ported.
//!
//! Upstream: symfony/string Tests/Slugger/AsciiSluggerTest.php

use symfony_string::slugger::{AsciiSlugger, SluggerInterface, SymbolsMap};
use symfony_translation_contracts::LocaleAwareInterface;

fn slug(slugger: &AsciiSlugger, string: &str, separator: &str, locale: Option<&str>) -> String {
    slugger
        .slug(string, separator, locale)
        .unwrap_or_else(|e| panic!("slug {string:?}: {e}"))
        .into_string()
}

fn map(locale: &str, pairs: &[(&str, &str)]) -> SymbolsMap {
    SymbolsMap::Map(vec![(
        locale.to_owned(),
        pairs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
    )])
}

#[test]
fn testSlug() {
    // provideSlugTests(), with transliterator_transliterate()
    for (expected, string, separator, locale) in [
        ("", "", "-", None),
        ("foo", " foo ", "-", None),
        ("foo-bar", "foo bar", "-", None),
        ("foo-bar", "foo@bar", "-", None),
        ("foo-at-bar", "foo@bar", "-", Some("en")),
        ("e-a", "é$!à", "-", None),
        ("e_a", "é$!à", "_", None),
        ("a", "ä", "-", None),
        ("a", "ä", "-", Some("fr")),
        ("ae", "ä", "-", Some("de")),
        // Ensure we get the parent locale
        ("ae", "ä", "-", Some("de_fr")),
        ("ae", "ä", "-", Some("de-FR")),
        ("g", "ғ", "-", None),
        ("gh", "ғ", "-", Some("uz")),
        // Ensure we get the parent locale
        ("gh", "ғ", "-", Some("uz_fr")),
    ] {
        let slugger = AsciiSlugger::default();

        assert_eq!(
            expected,
            slug(&slugger, string, separator, locale),
            "{string} {locale:?}"
        );
    }
}

#[test]
fn testSluggingParentLocaleDoesNotDependOnPreviousCalls() {
    let slugger = AsciiSlugger::default();

    assert_eq!("g", slug(&slugger, "ғ", "-", Some("uz_Latn_UZ")));
    assert_eq!("gh", slug(&slugger, "ғ", "-", Some("uz_Latn")));
    assert_eq!("g", slug(&slugger, "ғ", "-", Some("uz_Latn_UZ")));
    assert_eq!("gh", slug(&slugger, "ғ", "-", Some("uz_Latn")));
}

#[test]
fn testHyphenatedLocaleUsesParentTransliterator() {
    let slugger = AsciiSlugger::default();

    assert_eq!(
        slug(&slugger, "ғ", "-", Some("uz_fr")),
        slug(&slugger, "ғ", "-", Some("uz-FR"))
    );
}

#[test]
fn testParentSymbolsMapPreservesHyphens() {
    let slugger = AsciiSlugger::new(None, Some(map("en-US", &[("@", "custom")])));

    assert_eq!(
        "foo-custom-bar",
        slug(&slugger, "foo@bar", "-", Some("en-US_POSIX"))
    );
}

#[test]
fn testHyphenatedParentSymbolsMap() {
    let slugger = AsciiSlugger::new(None, Some(map("en-US", &[("@", "custom")])));

    assert_eq!(
        "foo-custom-bar",
        slug(&slugger, "foo@bar", "-", Some("en-US-POSIX"))
    );
}

#[test]
fn testHyphenatedLocaleUsesScriptTransliterator() {
    let slugger = AsciiSlugger::default();
    let expected = slug(&slugger, "љђ", "-", Some("sr_Cyrl"));

    assert_eq!(expected, slug(&slugger, "љђ", "-", Some("sr-Cyrl")));
    assert_eq!(expected, slug(&slugger, "љђ", "-", Some("sr-Cyrl-RS")));
}

#[test]
fn testHyphenatedArabicLocaleUsesParentSymbolsMap() {
    let slugger = AsciiSlugger::new(None, Some(map("ar", &[("@", "at")])));

    assert_eq!("foo-at-bar", slug(&slugger, "foo@bar", "-", Some("ar-TN")));
}

#[test]
fn testGetLocaleDefaultsToEmptyString() {
    let mut slugger = AsciiSlugger::default();

    assert_eq!("", slugger.get_locale());

    slugger.set_locale("en");
    assert_eq!("en", slugger.get_locale());
}
