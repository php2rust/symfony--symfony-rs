//! Tests/Loader/GlobFileLoaderTest.php. Upstream's
//! `GlobFileLoaderWithoutImport` overrides `import()` to return an empty
//! collection; a Rust loader has no method to override, so the loader
//! here imports the matched file through a resolver with the YAML loader,
//! and the test looks for the same resource among the collection's
//! resources (the imported file's own resource comes first).
//!
//! Upstream: symfony/routing Tests/Loader/GlobFileLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::{GlobFileLoader, YamlFileLoader};
use symfony_config::FileLocator;
use symfony_config::loader::{LoaderInterface, LoaderResolver};
use symfony_config::resource::{GlobResource, ResourceInterface};

use crate::common::routing_fixtures;

#[test]
fn testSupports() {
    let loader = GlobFileLoader::new(Arc::new(FileLocator::new(Vec::<&str>::new())), None);

    assert!(
        loader.supports(&Value::from("any-path"), Some(b"glob")),
        "->supports() returns true if the resource has the glob type"
    );
    assert!(
        !loader.supports(&Value::from("any-path"), None),
        "->supports() returns false if the resource is not of glob type"
    );
}

#[test]
fn testLoadAddsTheGlobResourceToTheContainer() {
    let Some(f) = routing_fixtures() else { return };
    let locator = Arc::new(FileLocator::new(Vec::<&str>::new()));
    let loader = GlobFileLoader::new(locator.clone(), None);
    let resolver = LoaderResolver::new(vec![YamlFileLoader::new(locator, None)]);
    loader.set_resolver(resolver);
    let collection = loader
        .load_collection(&Value::from(format!("{f}/directory/*.yml")))
        .unwrap();

    let expected = GlobResource::new(
        format!("{f}/directory").as_bytes(),
        b"/*.yml",
        false,
        false,
        php2rs_compatibility_tools::value::PhpArray::new(),
    )
    .unwrap();
    let resources = collection.lock().resources();
    // upstream's [0]: here the imported file's resource comes first
    assert!(
        resources
            .iter()
            .any(|r| r.to_string() == expected.to_string()),
        "{resources:?}"
    );
}
