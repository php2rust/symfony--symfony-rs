//! Tests/Loader/Configurator/Traits/PrefixTraitTest.php: the trait's
//! `addPrefix()` is the function [`add_prefix`].
//!
//! Upstream: symfony/routing Tests/Loader/Configurator/Traits/PrefixTraitTest.php

use php_value::{Value, php_array};
use symfony_routing::loader::configurator::traits::add_prefix;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

#[test]
fn testAddLocalizedPrefixUpdatesAliases() {
    let mut collection = RouteCollection::new();
    collection.add("app_route", Route::new("/path").unwrap(), 0);
    collection.add_alias(b"app_alias", b"app_route").unwrap();

    add_prefix(
        &mut collection,
        &Value::Array(php_array!["en" => "/en", "fr" => "/fr"]),
        false,
    )
    .unwrap();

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
