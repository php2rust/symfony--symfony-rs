//! Port of symfony/string's `SluggerTest` (with ext-intl).
//!
//! Upstream: symfony/string Tests/SluggerTest.php

use std::sync::Arc;

use php2rs_rustfony_string::slugger::{AsciiSlugger, SluggerInterface, SymbolsMap};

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
    // provideSlug()
    for (string, locale, expected_slug) in [
        (
            "Стойността трябва да бъде лъжа",
            "bg",
            "Stoinostta-tryabva-da-bude-luzha",
        ),
        ("You & I", "en", "You-and-I"),
        ("symfony@symfony.com", "en", "symfony-at-symfony-com"),
        (
            "Dieser Wert sollte größer oder gleich",
            "de",
            "Dieser-Wert-sollte-groesser-oder-gleich",
        ),
        (
            "Dieser Wert sollte größer oder gleich",
            "de_AT",
            "Dieser-Wert-sollte-groesser-oder-gleich",
        ),
        (
            "Αυτή η τιμή πρέπει να είναι ψευδής",
            "el",
            "Avti-i-timi-prepi-na-inai-psevdhis",
        ),
        ("该变量的值应为", "zh", "gai-bian-liang-de-zhi-ying-wei"),
        ("該變數的值應為", "zh_TW", "gai-bian-shu-de-zhi-ying-wei"),
        ("Wôrķšƥáçè ~~sèťtïñğš~~", "C", "Workspace-settings"),
    ] {
        let slugger = AsciiSlugger::new(Some(locale), None);
        assert_eq!(expected_slug, slug(&slugger, string, "-", None), "{locale}");
    }
}

#[test]
fn testSeparatorWithoutLocale() {
    let slugger = AsciiSlugger::default();

    assert_eq!("hello-world", slug(&slugger, "hello world", "-", None));
    assert_eq!("hello_world", slug(&slugger, "hello world", "_", None));
}

#[test]
fn testSlugCharReplacementLocaleConstruct() {
    let slugger = AsciiSlugger::new(Some("fr"), Some(map("fr", &[("&", "et"), ("@", "chez")])));
    let slug = slug(
        &slugger,
        "toi & moi avec cette adresse slug@test.fr",
        "_",
        None,
    );

    assert_eq!("toi_et_moi_avec_cette_adresse_slug_chez_test_fr", slug);
}

#[test]
fn testSlugCharReplacementLocaleMethod() {
    let slugger = AsciiSlugger::new(None, Some(map("es", &[("&", "y"), ("@", "en senal")])));
    let slug = slug(
        &slugger,
        "yo & tu a esta dirección slug@test.es",
        "_",
        Some("es"),
    );
    assert_eq!("yo_y_tu_a_esta_direccion_slug_en_senal_test_es", slug);
}

#[test]
fn testSlugCharReplacementLocaleConstructWithoutSymbolsMap() {
    let slugger = AsciiSlugger::new(Some("en"), None);
    let slug = slug(
        &slugger,
        "you & me with this address slug@test.uk",
        "_",
        None,
    );

    assert_eq!("you_and_me_with_this_address_slug_at_test_uk", slug);
}

#[test]
fn testSlugCharReplacementParentLocaleConstructWithoutSymbolsMap() {
    let slugger = AsciiSlugger::new(Some("en_GB"), None);
    let slug = slug(
        &slugger,
        "you & me with this address slug@test.uk",
        "_",
        None,
    );

    assert_eq!("you_and_me_with_this_address_slug_at_test_uk", slug);
}

#[test]
fn testSlugCharReplacementParentLocaleConstruct() {
    let slugger = AsciiSlugger::new(
        Some("fr_FR"),
        Some(map("fr", &[("&", "et"), ("@", "chez")])),
    );
    let slug = slug(
        &slugger,
        "toi & moi avec cette adresse slug@test.fr",
        "_",
        None,
    );

    assert_eq!("toi_et_moi_avec_cette_adresse_slug_chez_test_fr", slug);
}

#[test]
fn testSlugCharReplacementParentLocaleMethod() {
    let slugger = AsciiSlugger::new(None, Some(map("es", &[("&", "y"), ("@", "en senal")])));
    let slug = slug(
        &slugger,
        "yo & tu a esta dirección slug@test.es",
        "_",
        Some("es_ES"),
    );
    assert_eq!("yo_y_tu_a_esta_direccion_slug_en_senal_test_es", slug);
}

#[test]
fn testSlugCharReplacementWithNonAsciiSymbols() {
    let symbols = [
        ("%", "percent"),
        ("€", "euro"),
        ("™", "trademark"),
        ("❤️", "love"),
    ];
    let slugger = AsciiSlugger::new(Some("en"), Some(map("en", &symbols)));

    assert_eq!(
        "10-percent-or-5-euro",
        slug(&slugger, "10% or 5€", "-", None)
    );
    assert_eq!(
        "10-percent-or-5-euro",
        slug(&slugger, "10% or 5€", "-", Some("en_GB"))
    );
    assert_eq!(
        "I-love-Symfony-trademark",
        slug(&slugger, "I ❤️ Symfony™", "-", None)
    );
}

#[test]
fn testSlugCharReplacementLeavesNonAsciiLettersToTheTransliterator() {
    let symbols = [("ä", "ae"), ("ß", "ss"), ("€", "Euro"), ("n°", "Nummer")];
    let slugger = AsciiSlugger::new(Some("de"), Some(map("de", &symbols)));

    assert_eq!(
        "Weisser-Kaese-Nummer-7-fuer-5-Euro",
        slug(&slugger, "Weißer Käse n°7 für 5€", "-", None)
    );
}

#[test]
fn testSlugClosure() {
    let slugger = AsciiSlugger::new(
        None,
        Some(SymbolsMap::Closure(Arc::new(|s, locale| {
            assert_eq!(Some("foo"), locale);

            s.replace("❤️", "love").replace('@', " àt ")
        }))),
    );

    assert_eq!("love", slug(&slugger, "❤️", "-", Some("foo")));
    assert_eq!("foo-at-bar", slug(&slugger, "foo@bar", "-", Some("foo")));
    assert_eq!(
        "foo-at-bar-e",
        slug(&slugger, "foo@bar é", "-", Some("foo"))
    );
    assert_eq!(
        "e-foo-at-bar",
        slug(&slugger, "é foo@bar", "-", Some("foo"))
    );
}
