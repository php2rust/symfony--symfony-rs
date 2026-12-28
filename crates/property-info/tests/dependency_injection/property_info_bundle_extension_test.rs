//! Port of PropertyInfoBundleExtensionTest.php and its three fixtures.
//!
//! Upstream: symfony/property-info Tests/DependencyInjection/PropertyInfoBundleExtensionTest.php Tests/DependencyInjection/Fixtures/property_info.php Tests/DependencyInjection/Fixtures/property_info_disabled.php Tests/DependencyInjection/Fixtures/property_info_without_constructor_extractor.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_property_info::bundle::PropertyInfoBundle;
use php2rs_rustfony_property_info::dependency_injection::register_classes;
use symfony_bundle_test::{Passes, container, container_from, reference_id, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::loader::lock;

/// `$this->createContainerFromFile($file, $debug)`.
fn create_container(config: Option<PhpArray>, debug: bool) -> ContainerBuilder {
    let builder = container(
        &registry(register_classes),
        &php_array!["kernel.debug" => debug],
    )
    .unwrap();
    let bundle = PropertyInfoBundle::bundle();
    container_from(&[&bundle], builder, Passes::None, move |file| {
        lock(&file.container)
            .load_from_extension("property_info", config.clone())
            .map(|_| ())
    })
    .unwrap()
}

#[test]
fn testPropertyInfoEnabled() {
    let container = create_container(None, false);

    assert!(container.has("property_info"));
    assert!(container.has("property_info.reflection_extractor"));
    assert!(container.has("property_info.constructor_extractor"));
}

#[test]
fn testPropertyInfoWithConstructorExtractorDisabled() {
    let config = php_array!["with_constructor_extractor" => false];
    let container = create_container(Some(config), false);

    assert!(container.has("property_info"));
    assert!(!container.has("property_info.constructor_extractor"));
}

#[test]
fn testDisabledPropertyInfoRegistersNoService() {
    let container = create_container(Some(php_array!["enabled" => false]), false);

    assert!(!container.has("property_info"));
    assert!(!container.has("cache.property_info"));
}

#[test]
fn testPropertyInfoCacheActivated() {
    let container = create_container(None, false);

    assert!(container.has_definition("property_info.cache"));
    let pool_of = |id: &str| {
        let definition = container.get_definition(id).unwrap();
        reference_id(&definition.argument(1).unwrap())
    };
    assert_eq!(
        "property_info.cache.adapter",
        pool_of("property_info.cache")
    );
    assert_eq!(
        "cache.property_info",
        pool_of("property_info.cache.adapter")
    );
    let pool = container.get_definition("cache.property_info").unwrap();
    assert_eq!(Some("cache.system"), pool.parent().as_deref());
    let warmer = container
        .get_definition("property_info.cache_warmer")
        .unwrap();
    assert_eq!(
        php_array![php_array!["priority" => 100]],
        warmer.tag("kernel.cache_warmer")
    );
}

#[test]
fn testPropertyInfoCacheDisabledInDebug() {
    let container = create_container(None, true);

    for id in [
        "property_info.cache",
        "property_info.cache.adapter",
        "property_info.cache_warmer",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
}
