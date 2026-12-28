//! Port of TypeInfoBundleExtensionTest.php and its two fixtures.
//!
//! Upstream: symfony/type-info Tests/DependencyInjection/TypeInfoBundleExtensionTest.php Tests/DependencyInjection/Fixtures/type_info.php Tests/DependencyInjection/Fixtures/type_info_default_config.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_type_info::bundle::TypeInfoBundle;
use php2rs_rustfony_type_info::services;
use symfony_bundle_test::{Passes, container, container_from, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::loader::lock;

fn create_container(config: Option<PhpArray>) -> ContainerBuilder {
    let builder = container(
        &registry(|registry| {
            services::register_classes(registry);
            // phpstan/phpdoc-parser is installed
            registry.add_class(ClassMetadata::class(
                "PHPStan\\PhpDocParser\\Parser\\PhpDocParser",
            ));
        }),
        &php_array!["kernel.debug" => false],
    )
    .unwrap();
    container_from(
        &[&TypeInfoBundle::bundle()],
        builder,
        Passes::None,
        move |file| {
            lock(&file.container)
                .load_from_extension("type_info", config.clone())
                .map(|_| ())
        },
    )
    .unwrap()
}

/// Fixtures/type_info.php
fn type_info() -> PhpArray {
    php_array!["aliases" => php_array!["CustomAlias" => "int"]]
}

#[test]
fn testTypeInfoEnabled() {
    assert!(create_container(Some(type_info())).has("type_info.resolver"));
}

#[test]
fn testTypeInfoEnabledWithoutConfiguration() {
    let container = create_container(None);

    assert!(container.has("type_info.resolver"));
    assert!(container.has("type_info.type_context_factory"));
}

#[test]
fn testTypeInfoDisabled() {
    let container = create_container(Some(php_array!["enabled" => false]));

    assert!(!container.has("type_info.resolver"));
}

#[test]
fn testTypeAliasesArePassedToTheContextFactory() {
    let container = create_container(Some(type_info()));
    let aliases = Value::Array(php_array!["CustomAlias" => "int"]);

    let argument = |id: &str, i: i64| container.get_definition(id).unwrap().argument(i).unwrap();
    assert_eq!(aliases, argument("type_info.type_context_factory", 1));
    assert_eq!(aliases, argument("type_info.resolver.string", 2));
}
