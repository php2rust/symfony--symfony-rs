//! Upstream: symfony/intl Tests/LocalesTest.php
#![allow(clippy::expect_used)]

use php2rs_rustfony_intl::Locales;

use crate::resource_bundle_test_case::{
    assert_missing, constant, diff, entries, for_each_locale, json, keys, locale_aliases, locales,
    set_up, sorted, values,
};

#[test]
fn testGetLocales() {
    set_up();
    assert_eq!(locales(), Locales::get_locales().expect("locales"));
}

#[test]
fn testGetAliases() {
    set_up();
    assert_eq!(
        *constant("ResourceBundleTestCase", "LOCALE_ALIASES"),
        json(&Locales::get_aliases().expect("aliases"))
    );
}

#[test]
fn testGetNames() {
    set_up();
    let all = locales();
    for_each_locale(|display_locale| {
        let locales = sorted(keys(&Locales::get_names(Some(display_locale))?));
        // We can't assert on exact list of locale, as there's too many variations.
        // The best we can do is to make sure getNames() returns a subset of what getLocales() returns.
        assert_ne!(Vec::<String>::new(), locales);
        assert_eq!(
            Vec::<String>::new(),
            diff(&locales, &all),
            "{display_locale}"
        );
        Ok(())
    });
}

#[test]
fn testGetNamesDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    assert_eq!(
        json(&Locales::get_names(Some("de_AT")).expect("names")),
        json(&Locales::get_names(None).expect("names"))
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
            entries(&Locales::get_names(Some(&of_locale)).expect("names")),
            entries(&Locales::get_names(Some(&alias)).expect("names")),
            "{alias} => {of_locale}"
        );
    }
}

#[test]
fn testGetName() {
    set_up();
    for_each_locale(|display_locale| {
        let names = Locales::get_names(Some(display_locale))?;
        for (locale, name) in keys(&names).into_iter().zip(values(&names)) {
            assert_eq!(
                name,
                Locales::get_name(&locale, Some(display_locale))?,
                "{locale}"
            );
        }
        Ok(())
    });
}

#[test]
fn testGetNameDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    let names = Locales::get_names(Some("de_AT")).expect("names");
    for (locale, name) in keys(&names).into_iter().zip(values(&names)) {
        assert_eq!(name, Locales::get_name(&locale, None).expect("name"));
    }
}

#[test]
fn testGetNameWithInvalidLocale() {
    set_up();
    assert_missing(Locales::get_name("foo", None));
}

#[test]
fn testGetNameWithAliasLocale() {
    set_up();
    assert_eq!(
        "Tagalog (Philippines)",
        Locales::get_name("tl_PH", None).expect("name")
    );
    assert_eq!(
        "Filipino (Philippines)",
        Locales::get_name("fil_PH", None).expect("name")
    );
}

/// `Locales::getName($locale, $displayLocale)`.
#[track_caller]
fn assert_name(expected: &str, locale: &str, display_locale: &str) {
    set_up();
    assert_eq!(
        expected,
        Locales::get_name(locale, Some(display_locale)).expect("name")
    );
}

#[test]
fn testGetNameWithScriptAndRegion() {
    assert_name("serbe (latin, Serbie)", "sr_Latn_RS", "fr");
    assert_name("中文（简体，中国）", "zh_Hans_CN", "zh");
}

#[test]
fn testGetNameWithRegionThatIsNotACountry() {
    assert_name("espagnol (Amérique latine)", "es_419", "fr");
    assert_name("anglais (Europe)", "en_150", "fr");
}

#[test]
fn testGetNameInDefaultLocaleWhenNotFullyTranslated() {
    assert_name("Buriat (Russia)", "bua_RU", "af");
}

#[test]
fn testGetNameUsesTheNamesOfParentLocales() {
    assert_name("bosnio (Bosnia y Herzegovina)", "bs_BA", "es_MX");
}

#[test]
fn testGetNamesWithHyphenatedDisplayLocale() {
    set_up();
    assert_eq!(
        json(&Locales::get_names(Some("pt")).expect("names")),
        json(&Locales::get_names(Some("pt-BR")).expect("names"))
    );
    for (expected, locale, display_locale) in [
        ("francês (França)", "fr_FR", "pt-BR"),
        ("Buriat (Russia)", "bua_RU", "af-ZA"),
    ] {
        let name = Locales::get_name(locale, Some(display_locale)).expect("name");
        assert_eq!(expected, name);
    }
}

#[test]
fn testExistsWithHyphenatedDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("pt-BR");

    assert!(Locales::exists("nl_NL").expect("exists"));
    assert!(!Locales::exists("zxx_ZZ").expect("exists"));
}

#[test]
fn testExists() {
    set_up();
    assert!(Locales::exists("nl_NL").expect("exists"));
    assert!(Locales::exists("tl_PH").expect("exists"));
    assert!(Locales::exists("fil_PH").expect("exists")); // alias for "tl_PH"
    assert!(Locales::exists("es_419").expect("exists"));
    assert!(Locales::exists("ckb").expect("exists"));
    assert!(Locales::exists("yue_Hant_HK").expect("exists"));
    assert!(!Locales::exists("zxx_ZZ").expect("exists"));
}
