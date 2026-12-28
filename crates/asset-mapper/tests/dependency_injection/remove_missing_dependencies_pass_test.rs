//! Port of Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php.
//!
//! The container loads `Resources/config/asset_mapper.php` with the
//! bundle's extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

#![allow(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_asset_mapper::bundle::AssetMapperBundle;
use php2rs_rustfony_asset_mapper::dependency_injection::{
    RemoveMissingDependenciesPass, register_classes,
};
use symfony_bundle_test::{container, load, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};

fn create_container() -> ContainerBuilder {
    let container = container(
        &registry(register_classes),
        &php_array![
            "kernel.debug" => false,
            "kernel.project_dir" => "/app",
            "kernel.build_dir" => "/app/var",
            "kernel.cache_dir" => "/app/var",
            "kernel.bundles_metadata" => PhpArray::new(),
        ],
    )
    .unwrap();
    load(&AssetMapperBundle::bundle(), &[], container).unwrap()
}

fn process(container: &mut ContainerBuilder) {
    ContainerRemoveMissingDependenciesPass
        .process(container)
        .unwrap();
    RemoveMissingDependenciesPass.process(container).unwrap();
}

#[test]
fn testEverythingIsKeptWhenAllDependenciesAreThere() {
    let mut container = create_container();
    for id in ["assets._default_package", "http_client", "cache.system"] {
        container.register(id, None).unwrap();
    }

    process(&mut container);

    assert!(container.has_definition("asset_mapper.asset_package"));
    assert!(container.has_definition("cache.asset_mapper"));
    assert_eq!(
        "http_client",
        container
            .get_alias("asset_mapper.http_client")
            .unwrap()
            .to_string()
    );
}

#[test]
fn testTheAssetPackageIsDroppedWithoutTheDefaultPackage() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has_definition("asset_mapper.asset_package"));
}

#[test]
fn testTheCachePoolIsDroppedWithoutTheSystemPool() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has_definition("cache.asset_mapper"));
}

#[test]
fn testTheHttpClientIsTurnedIntoAnErrorWhenMissing() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has_alias("asset_mapper.http_client"));
    assert_eq!(
        vec![
            "You cannot use the AssetMapper integration since the HttpClient component is not enabled. Try enabling the \"framework.http_client\" config option.".to_owned()
        ],
        container
            .get_definition("asset_mapper.http_client")
            .unwrap()
            .errors()
    );
}

#[test]
fn testNothingHappensWhenTheAssetMapperIsDisabled() {
    let mut container = ContainerBuilder::new();

    process(&mut container);

    assert!(!container.has("asset_mapper.http_client"));
}
