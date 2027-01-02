//! Tests/Loader/Configurator/Traits/HostTraitTest.php: the trait's
//! `addHost()` is the function [`add_host`].
//!
//! Upstream: symfony/routing Tests/Loader/Configurator/Traits/HostTraitTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_routing::alias::Alias;
use php2rs_rustfony_routing::loader::configurator::traits::add_host;
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::RouteCollection;
use rstest::rstest;

/// `['en' => 'en.example.com', 'fr' => 'fr.example.com']`.
fn locales() -> Value {
    Value::Array(php_array!["en" => "en.example.com", "fr" => "fr.example.com"])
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

fn host(collection: &RouteCollection, name: &str) -> String {
    let route = collection.get(name.as_bytes()).unwrap().unwrap();
    route.host().to_string_lossy().into_owned()
}

#[test]
fn testAddLocalizedHostsUpdatesAliases() {
    let mut collection = RouteCollection::new();
    collection.add("app_route", Route::new("/path").unwrap(), 0);
    collection.add_alias(b"app_alias", b"app_route").unwrap();
    deprecate(collection.add_alias(b"old_alias", b"app_route").unwrap());

    add_host(&mut collection, &locales()).unwrap();

    assert!(collection.get(b"app_route").unwrap().is_none());
    assert_eq!(None, alias(&collection, "app_alias"));
    assert_eq!(None, alias(&collection, "old_alias"));

    for locale in ["en", "fr"] {
        let route = format!("app_route.{locale}");
        assert_eq!(format!("{locale}.example.com"), host(&collection, &route));

        let app_alias = format!("app_alias.{locale}");
        assert_eq!(Some((route.clone(), None)), alias(&collection, &app_alias));
        assert_eq!(
            collection.get(route.as_bytes()).unwrap(),
            collection.get(app_alias.as_bytes()).unwrap()
        );

        let message = format!("The \"old_alias.{locale}\" alias is deprecated.");
        assert_eq!(
            Some((route, Some(message))),
            alias(&collection, &format!("old_alias.{locale}"))
        );
    }
}

#[test]
fn testAddLocalizedHostsUpdatesAliasesOfAliases() {
    let mut collection = RouteCollection::new();
    collection.add("app_route", Route::new("/path").unwrap(), 0);
    collection.add_alias(b"app_alias", b"app_route").unwrap();
    deprecate(collection.add_alias(b"old_alias", b"app_alias").unwrap());
    collection.add_alias(b"older_alias", b"old_alias").unwrap();

    add_host(&mut collection, &locales()).unwrap();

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

#[test]
fn testAddLocalizedHostsKeepsAliasesOfLocalizedRoutes() {
    let mut collection = RouteCollection::new();
    let mut route = Route::new("/en/path").unwrap();
    route.set_default(b"_locale", Value::string("en")).unwrap();
    collection.add("app_route.en", route, 0);
    collection
        .add_alias(b"app_alias.en", b"app_route.en")
        .unwrap();

    add_host(
        &mut collection,
        &Value::Array(php_array!["en" => "en.example.com"]),
    )
    .unwrap();

    assert_eq!("en.example.com", host(&collection, "app_route.en"));
    assert_eq!(
        Some(("app_route.en".to_owned(), None)),
        alias(&collection, "app_alias.en")
    );
}

#[rstest]
#[case::localized_first(["about.en", "about"])]
#[case::localized_last(["about", "about.en"])]
fn testAddLocalizedHostsKeepsTheLocalizedPaths(#[case] names: [&str; 2]) {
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

    add_host(&mut collection, &locales()).unwrap();

    assert!(collection.get(b"about").unwrap().is_none());
    assert_eq!("/about-us", path(&collection, "about.en"));
    assert_eq!("en.example.com", host(&collection, "about.en"));
    assert_eq!("/about", path(&collection, "about.fr"));
    assert_eq!("fr.example.com", host(&collection, "about.fr"));
    assert_eq!(
        Some(("about.en".to_owned(), None)),
        alias(&collection, "app_alias.en")
    );
    assert_eq!(
        Some(("about.fr".to_owned(), None)),
        alias(&collection, "app_alias.fr")
    );
}
