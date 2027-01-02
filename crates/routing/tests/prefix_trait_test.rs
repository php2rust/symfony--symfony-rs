//! Tests/Loader/Configurator/Traits/PrefixTraitTest.php: the trait's
//! `addPrefix()` is the function [`add_prefix`].
//!
//! Upstream: symfony/routing Tests/Loader/Configurator/Traits/PrefixTraitTest.php

use php2rs_compatibility_tools::value::{PhpString, Value, php_array};
use php2rs_rustfony_routing::alias::Alias;
use php2rs_rustfony_routing::loader::configurator::traits::add_prefix;
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::RouteCollection;
use rstest::rstest;

/// `['en' => '/en', 'fr' => '/fr']`.
fn locales() -> Value {
    Value::Array(php_array!["en" => "/en", "fr" => "/fr"])
}

/// The ids of an alias, and its deprecation message for its own name.
fn alias(collection: &RouteCollection, name: &str) -> Option<(String, Option<String>)> {
    let alias = collection.alias(name.as_bytes())?;
    let deprecation = alias.deprecation(name.as_bytes());
    Some((
        alias.id().to_string_lossy().into_owned(),
        deprecation.map(|d| d.message.to_string_lossy().into_owned()),
    ))
}

/// `setDeprecated('foo/bar', '1.2', 'The "%alias_id%" alias is
/// deprecated.')`.
fn deprecate(alias: &mut Alias) {
    alias
        .set_deprecated("foo/bar", "1.2", "The \"%alias_id%\" alias is deprecated.")
        .unwrap();
}

fn path(collection: &RouteCollection, name: &str) -> String {
    let route = collection.get(name.as_bytes()).unwrap().unwrap();
    route.path().to_string_lossy().into_owned()
}

#[test]
fn testAddLocalizedPrefixUpdatesAliases() {
    let mut collection = RouteCollection::new();
    collection.add("app_route", Route::new("/path").unwrap(), 0);
    collection.add_alias(b"app_alias", b"app_route").unwrap();

    add_prefix(&mut collection, &locales(), false).unwrap();

    assert!(collection.get(b"app_route").unwrap().is_none());

    assert!(collection.get(b"app_route.en").unwrap().is_some());
    assert!(collection.get(b"app_route.fr").unwrap().is_some());

    assert!(
        collection.alias(b"app_alias").is_none(),
        "The original alias should be removed as its target no longer exists"
    );

    let alias_en = collection.alias(b"app_alias.en");
    assert!(alias_en.is_some(), "Localized alias for EN should exist");
    assert_eq!(b"app_route.en", alias_en.unwrap().id().as_bytes());

    let alias_fr = collection.alias(b"app_alias.fr");
    assert!(alias_fr.is_some(), "Localized alias for FR should exist");
    assert_eq!(b"app_route.fr", alias_fr.unwrap().id().as_bytes());
}

#[test]
fn testAddLocalizedPrefixKeepsAliasDeprecations() {
    let mut collection = RouteCollection::new();
    collection.add("app_route", Route::new("/path").unwrap(), 0);
    deprecate(collection.add_alias(b"app_alias", b"app_route").unwrap());
    collection.add_alias(b"other_alias", b"app_route").unwrap();

    add_prefix(&mut collection, &locales(), false).unwrap();

    for locale in ["en", "fr"] {
        let name = format!("app_alias.{locale}");
        let alias = collection.alias(name.as_bytes()).unwrap();
        assert!(alias.is_deprecated());
        let deprecation = alias.deprecation(name.as_bytes()).unwrap();
        assert_eq!(
            (
                "foo/bar".into(),
                "1.2".into(),
                PhpString::from(format!("The \"app_alias.{locale}\" alias is deprecated."))
            ),
            (
                deprecation.package,
                deprecation.version,
                deprecation.message
            )
        );
        let other = collection.alias(format!("other_alias.{locale}").as_bytes());
        assert!(!other.unwrap().is_deprecated());
    }
}

#[test]
fn testAddLocalizedPrefixUpdatesAliasesOfAliases() {
    let mut collection = RouteCollection::new();
    collection.add("app_route", Route::new("/path").unwrap(), 0);
    collection.add_alias(b"app_alias", b"app_route").unwrap();
    deprecate(collection.add_alias(b"old_alias", b"app_alias").unwrap());
    collection.add_alias(b"older_alias", b"old_alias").unwrap();

    add_prefix(&mut collection, &locales(), false).unwrap();

    assert_eq!(None, alias(&collection, "old_alias"));
    assert_eq!(None, alias(&collection, "older_alias"));

    for locale in ["en", "fr"] {
        assert_eq!(
            Some((format!("app_route.{locale}"), None)),
            alias(&collection, &format!("app_alias.{locale}"))
        );
        assert_eq!(
            Some((
                format!("app_alias.{locale}"),
                Some(format!("The \"old_alias.{locale}\" alias is deprecated."))
            )),
            alias(&collection, &format!("old_alias.{locale}"))
        );
        assert_eq!(
            Some((format!("old_alias.{locale}"), None)),
            alias(&collection, &format!("older_alias.{locale}"))
        );
    }
}

#[rstest]
#[case::localized_first(["about.en", "about"])]
#[case::localized_last(["about", "about.en"])]
fn testAddLocalizedPrefixKeepsTheLocalizedPaths(#[case] names: [&str; 2]) {
    let mut collection = RouteCollection::new();
    for name in names {
        let route = if name == "about" {
            Route::new("/about").unwrap()
        } else {
            let arguments = Arguments {
                defaults: php_array!["_locale" => "en", "_canonical_route" => "about"],
                requirements: php_array!["_locale" => "en"],
                ..Arguments::default()
            };
            Route::with("/about-us", arguments).unwrap()
        };
        collection.add(name, route, 0);
    }
    collection.add_alias(b"app_alias", b"about").unwrap();

    add_prefix(&mut collection, &locales(), false).unwrap();

    assert!(collection.get(b"about").unwrap().is_none());
    assert_eq!("/en/about-us", path(&collection, "about.en"));
    assert_eq!("/fr/about", path(&collection, "about.fr"));
    assert_eq!(
        Some(("about.en".to_owned(), None)),
        alias(&collection, "app_alias.en")
    );
    assert_eq!(
        Some(("about.fr".to_owned(), None)),
        alias(&collection, "app_alias.fr")
    );
}
