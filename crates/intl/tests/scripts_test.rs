//! Upstream: symfony/intl Tests/ScriptsTest.php
#![allow(clippy::expect_used)]

use php2rs_rustfony_intl::Scripts;

use crate::resource_bundle_test_case::{
    assert_missing, diff, entries, for_each_locale, json, keys, list, locale_aliases, set_up,
    sorted, values,
};

const T: &str = "ScriptsTest";

#[test]
fn testGetScriptCodes() {
    set_up();
    assert_eq!(
        list(T, "scripts"),
        Scripts::get_script_codes().expect("codes")
    );
}

#[test]
fn testGetNames() {
    set_up();
    let all = list(T, "scripts");
    for_each_locale(|display_locale| {
        let scripts = sorted(keys(&Scripts::get_names(Some(display_locale))?));
        // We can't assert on exact list of scripts, as there's too many variations between locales.
        // The best we can do is to make sure getNames() returns a subset of what getScripts() returns.
        assert_ne!(Vec::<String>::new(), scripts);
        assert_eq!(
            Vec::<String>::new(),
            diff(&scripts, &all),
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
        json(&Scripts::get_names(Some("de_AT")).expect("names")),
        json(&Scripts::get_names(None).expect("names"))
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
            entries(&Scripts::get_names(Some(&of_locale)).expect("names")),
            entries(&Scripts::get_names(Some(&alias)).expect("names")),
            "{alias} => {of_locale}"
        );
    }
}

#[test]
fn testGetName() {
    set_up();
    for_each_locale(|display_locale| {
        let names = Scripts::get_names(Some(display_locale))?;
        for (script, name) in keys(&names).into_iter().zip(values(&names)) {
            assert_eq!(
                name,
                Scripts::get_name(&script, Some(display_locale))?,
                "{script}"
            );
        }
        Ok(())
    });
}

#[test]
fn testGetNameDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    let names = Scripts::get_names(Some("de_AT")).expect("names");
    for (script, name) in keys(&names).into_iter().zip(values(&names)) {
        assert_eq!(name, Scripts::get_name(&script, None).expect("name"));
    }
}

#[test]
fn testGetNameWithInvalidScriptCode() {
    set_up();
    assert_missing(Scripts::get_name("foo", None));
}

#[test]
fn testExists() {
    set_up();
    assert!(Scripts::exists("Hans").expect("exists"));
    assert!(!Scripts::exists("Zzzz").expect("exists"));
}
