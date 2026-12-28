//! Port of Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php.
//!
//! The container loads the configuration files with the bundle's
//! extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::bundle::TranslationBundle;
use php2rs_rustfony_translation::dependency_injection::RemoveMissingDependenciesPass;
use symfony_bundle_test::{container, load};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};

use crate::translation_bundle_test::registry;

fn create_container() -> ContainerBuilder {
    let temp_dir = std::env::temp_dir().to_string_lossy().into_owned();
    let container = container(
        &registry(&[]),
        &php_array![
            "kernel.debug" => false,
            "kernel.project_dir" => "/app",
            "kernel.build_dir" => temp_dir.as_str(),
            "kernel.cache_dir" => temp_dir.as_str(),
            "kernel.bundles_metadata" => PhpArray::new(),
        ],
    )
    .unwrap();
    load(&TranslationBundle::bundle(), &[], container).unwrap()
}

fn process(container: &mut ContainerBuilder) {
    ContainerRemoveMissingDependenciesPass
        .process(container)
        .unwrap();
    RemoveMissingDependenciesPass::new()
        .process(container)
        .unwrap();
}

#[test]
fn testTheProviderFactoriesAreKeptWhenAnHttpClientIsRegistered() {
    let mut container = create_container();
    container.register("http_client", None).unwrap();

    process(&mut container);

    assert!(container.has("translation.provider_factory.lokalise"));
    assert!(container.has("translation.provider_factory.loco.http_client"));
}

#[test]
fn testTheProviderFactoriesAreDroppedWithoutAnHttpClient() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has("translation.provider_factory.lokalise"));
    assert!(!container.has("translation.provider_factory.loco.http_client"));
    assert!(
        container.has("translation.provider_factory.null"),
        "the factories that need no HTTP client stay"
    );
}

#[test]
fn testTheDataCollectorGoesWithTheProfiler() {
    let mut container = create_container();

    process(&mut container);

    assert!(!container.has("data_collector.translation"));
    assert!(!container.has("translator.data_collector"));
}
