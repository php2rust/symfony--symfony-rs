//! Port of Symfony\Component\Routing\Tests\Loader\AttributeServicesLoaderTest.php.
//!
//! Upstream: symfony/routing Tests/Loader/AttributeServicesLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_routing::loader::AttributeServicesLoader;
use symfony_config::loader::{LoaderInterface, LoaderResolver};

use crate::attribute_fixtures::{FIXTURES, traceable};

#[test]
fn testSupports() {
    let loader = AttributeServicesLoader::new(Vec::new());

    assert!(!loader.supports(&Value::string("attributes"), None));
    assert!(!loader.supports(&Value::string("attributes"), Some(b"attribute")));
    assert!(!loader.supports(&Value::string("other"), Some(b"routing.controllers")));
    assert!(loader.supports(&Value::string("routing.controllers"), None));
}

#[test]
fn testDelegatesToAttributeLoaderAndMergesCollections() {
    let attribute_loader = traceable(None);

    let services_loader = AttributeServicesLoader::new(vec![
        Value::string(format!("{FIXTURES}ActionPathController")),
        Value::string(format!("{FIXTURES}MethodActionControllers")),
    ]);

    let resolver = LoaderResolver::new(vec![
        Arc::clone(&attribute_loader) as Arc<dyn LoaderInterface>,
        Arc::clone(&services_loader) as Arc<dyn LoaderInterface>,
    ]);

    attribute_loader.set_resolver(resolver.clone());
    services_loader.set_resolver(resolver);

    let collection = services_loader.load_collection().unwrap();

    let names: Vec<_> = collection
        .all()
        .into_iter()
        .map(|(n, _)| n.clone())
        .collect();
    assert!(names.iter().any(|n| n.as_bytes() == b"action"));
    assert!(names.iter().any(|n| n.as_bytes() == b"put"));
    assert!(names.iter().any(|n| n.as_bytes() == b"post"));

    let path = |name: &str| {
        collection
            .get(name.as_bytes())
            .unwrap()
            .unwrap()
            .path()
            .clone()
    };
    assert_eq!(b"/path", path("action").as_bytes());
    assert_eq!(b"/the/path", path("put").as_bytes());
    assert_eq!(b"/the/path", path("post").as_bytes());

    assert_eq!(
        vec![
            format!("{FIXTURES}ActionPathController"),
            format!("{FIXTURES}MethodActionControllers"),
        ],
        attribute_loader.subclass().found()
    );
}
