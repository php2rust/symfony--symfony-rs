//! Tests/Loader/DirectoryLoaderTest.php. The resolver of `setUp()` holds
//! an `AttributeFileLoader` too (not ported yet); the fixtures it loads
//! are YAML files only, which it does not support.
//!
//! Upstream: symfony/routing Tests/Loader/DirectoryLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::{DirectoryLoader, YamlFileLoader};
use php2rs_rustfony_routing::route_collection::RouteCollection;
use symfony_config::FileLocator;
use symfony_config::loader::{LoaderInterface, LoaderResolver};

use crate::common::{loaded, routing_fixtures};

fn set_up() -> Arc<DirectoryLoader> {
    let locator = Arc::new(FileLocator::new(Vec::<&str>::new()));
    let loader = DirectoryLoader::new(locator.clone(), None);
    let resolver = LoaderResolver::new(vec![YamlFileLoader::new(locator, None), loader.clone()]);
    loader.set_resolver(resolver);
    loader
}

#[test]
fn testLoadDirectory() {
    let Some(f) = routing_fixtures() else { return };
    let collection = set_up()
        .load(&Value::from(format!("{f}/directory")), Some(b"directory"))
        .unwrap();
    verify_collection(&loaded(&collection));
}

#[test]
fn testImportDirectory() {
    let Some(f) = routing_fixtures() else { return };
    let collection = set_up()
        .load(
            &Value::from(format!("{f}/directory_import")),
            Some(b"directory"),
        )
        .unwrap();
    verify_collection(&loaded(&collection));
}

fn verify_collection(collection: &RouteCollection) {
    let routes = collection.all();

    assert_eq!(3, routes.len(), "Three routes are loaded");

    for i in 1..=3 {
        assert_eq!(
            format!("/route/{i}").as_bytes(),
            collection
                .get(format!("route{i}").as_bytes())
                .unwrap()
                .unwrap()
                .path()
                .as_bytes()
        );
    }
}

#[test]
fn testSupports() {
    let Some(f) = routing_fixtures() else { return };
    let loader = set_up();
    let fixtures_dir = Value::from(f);

    assert!(
        !loader.supports(&fixtures_dir, None),
        "->supports(*) returns false"
    );

    assert!(
        loader.supports(&fixtures_dir, Some(b"directory")),
        "->supports(*, \"directory\") returns true"
    );
    assert!(
        !loader.supports(&fixtures_dir, Some(b"foo")),
        "->supports(*, \"foo\") returns false"
    );
}
