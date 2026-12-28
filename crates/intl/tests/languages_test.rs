//! Upstream: symfony/intl Tests/LanguagesTest.php
#![allow(clippy::expect_used)]

use std::collections::HashMap;

use php2rs_rustfony_intl::Languages;

use crate::resource_bundle_test_case::{
    assert_missing, diff, entries, for_each_locale, json, keys, list, locale_aliases, map, set_up,
    sorted, values,
};

const T: &str = "LanguagesTest";

fn codes(name: &str) -> Vec<(String, String)> {
    map(T, name)
        .into_iter()
        .map(|(k, v)| (k, v.as_str().expect("a code").to_owned()))
        .collect()
}

#[test]
fn testGetLanguageCodes() {
    set_up();
    assert_eq!(
        list(T, "LANGUAGES"),
        Languages::get_language_codes().expect("codes")
    );
}

#[test]
fn testGetNames() {
    set_up();
    let languages_list = list(T, "LANGUAGES");
    let alpha3_to_alpha2: HashMap<_, _> = codes("ALPHA3_TO_ALPHA2").into_iter().collect();
    for_each_locale(|display_locale| {
        let names = Languages::get_names(Some(display_locale))?;
        let languages = sorted(keys(&names));
        assert_ne!(Vec::<String>::new(), languages);
        assert_eq!(
            Vec::<String>::new(),
            diff(&languages, &languages_list),
            "{display_locale}"
        );

        let names: HashMap<_, _> = keys(&names).into_iter().zip(values(&names)).collect();
        let alpha3_names = Languages::get_alpha3_names(Some(display_locale))?;
        for (alpha3_code, name) in keys(&alpha3_names).into_iter().zip(values(&alpha3_names)) {
            if let Some(alpha2_code) = alpha3_to_alpha2.get(&alpha3_code) {
                assert_eq!(
                    name, names[alpha2_code],
                    "{alpha3_code} in {display_locale}"
                );
            }
        }
        Ok(())
    });
}

#[test]
fn testGetNamesDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    assert_eq!(
        json(&Languages::get_names(Some("de_AT")).expect("names")),
        json(&Languages::get_names(None).expect("names"))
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
            entries(&Languages::get_names(Some(&of_locale)).expect("names")),
            entries(&Languages::get_names(Some(&alias)).expect("names")),
            "{alias} => {of_locale}"
        );
    }
}

#[test]
fn testGetName() {
    set_up();
    for_each_locale(|display_locale| {
        let names = Languages::get_names(Some(display_locale))?;
        for (language, name) in keys(&names).into_iter().zip(values(&names)) {
            assert_eq!(
                name,
                Languages::get_name(&language, Some(display_locale))?,
                "{language}"
            );
        }
        Ok(())
    });
}

#[test]
fn testLocalizedGetName() {
    set_up();
    assert_eq!(
        "Australian English",
        Languages::get_name("en_AU", Some("en")).expect("name")
    );
    assert_eq!(
        "Australian English",
        Languages::get_name("en_AU_Zzzz", Some("en")).expect("name")
    );
    assert_eq!(
        "English",
        Languages::get_name("en_ZZ", Some("en")).expect("name")
    );
}

#[test]
fn testGetNameDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    let names = Languages::get_names(Some("de_AT")).expect("names");
    for (language, name) in keys(&names).into_iter().zip(values(&names)) {
        assert_eq!(name, Languages::get_name(&language, None).expect("name"));
    }
}

#[test]
fn testGetAlpha3Code() {
    set_up();
    for (language, alpha3) in codes("ALPHA2_TO_ALPHA3") {
        assert_eq!(alpha3, Languages::get_alpha3_code(&language).expect("code"));
    }
}

#[test]
fn testGetAlpha3CodeFailsIfNoAlpha3Equivalent() {
    set_up();
    let with_alpha3: Vec<String> = codes("ALPHA2_TO_ALPHA3")
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    for language in diff(&list(T, "LANGUAGES"), &with_alpha3) {
        assert_missing(Languages::get_alpha3_code(&language));
    }
}

#[test]
fn testGetNameWithInvalidLanguageCode() {
    set_up();
    assert_missing(Languages::get_name("foo", None));
}

#[test]
fn testExists() {
    set_up();
    assert!(Languages::exists("nl").expect("exists"));
    assert!(!Languages::exists("zxx").expect("exists"));
}

#[test]
fn testGetAlpha3Codes() {
    set_up();
    assert_eq!(
        list(T, "ALPHA3_CODES"),
        Languages::get_alpha3_codes().expect("codes")
    );
}

#[test]
fn testGetAlpha2Code() {
    set_up();
    for (language, alpha2) in codes("ALPHA3_TO_ALPHA2") {
        assert_eq!(alpha2, Languages::get_alpha2_code(&language).expect("code"));
    }
}

#[test]
fn testGetAlpha2CodeFailsIfNoAlpha2Equivalent() {
    set_up();
    let with_alpha2: Vec<String> = codes("ALPHA3_TO_ALPHA2")
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    for language in diff(&list(T, "ALPHA3_CODES"), &with_alpha2) {
        assert_missing(Languages::get_alpha2_code(&language));
    }
}

#[test]
fn testAlpha3CodeExists() {
    set_up();
    for code in ["nob", "nld", "ace", "nor", "twi", "tgl"] {
        assert!(
            Languages::alpha3_code_exists(code).expect("exists"),
            "{code}"
        );
    }
    for code in ["en", "foo", "zzz"] {
        assert!(
            !Languages::alpha3_code_exists(code).expect("exists"),
            "{code}"
        );
    }
}

#[test]
fn testGetAlpha3Name() {
    set_up();
    for_each_locale(|display_locale| {
        let names = Languages::get_alpha3_names(Some(display_locale))?;
        for (language, name) in keys(&names).into_iter().zip(values(&names)) {
            assert_eq!(
                name,
                Languages::get_alpha3_name(&language, Some(display_locale))?,
                "{language}"
            );
        }
        Ok(())
    });
}

#[test]
fn testGetAlpha3NameWithInvalidLanguageCode() {
    set_up();
    assert_missing(Languages::get_alpha3_name("zzz", None));
}

#[test]
fn testGetAlpha3Names() {
    set_up();
    let alpha3_codes = list(T, "ALPHA3_CODES");
    let alpha2_to_alpha3: HashMap<_, _> = codes("ALPHA2_TO_ALPHA3").into_iter().collect();
    for_each_locale(|display_locale| {
        let names = Languages::get_alpha3_names(Some(display_locale))?;
        let languages = sorted(keys(&names));
        assert_ne!(Vec::<String>::new(), languages);
        assert_eq!(
            Vec::<String>::new(),
            diff(&languages, &alpha3_codes),
            "{display_locale}"
        );

        let names: HashMap<_, _> = keys(&names).into_iter().zip(values(&names)).collect();
        let alpha2_names = Languages::get_names(Some(display_locale))?;
        for (alpha2_code, name) in keys(&alpha2_names).into_iter().zip(values(&alpha2_names)) {
            let alpha3_code = alpha2_to_alpha3
                .get(&alpha2_code)
                .cloned()
                .or_else(|| (alpha2_code.len() == 3).then(|| alpha2_code.clone()));
            if let Some(alpha3_code) = alpha3_code {
                assert_eq!(
                    name, names[&alpha3_code],
                    "{alpha3_code} in {display_locale}"
                );
            }
        }
        Ok(())
    });
}
