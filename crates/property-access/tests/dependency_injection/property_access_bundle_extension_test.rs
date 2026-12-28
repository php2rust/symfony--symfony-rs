//! Port of PropertyAccessBundleExtensionTest.php and its three fixtures.
//!
//! Upstream: symfony/property-access Tests/DependencyInjection/PropertyAccessBundleExtensionTest.php Tests/DependencyInjection/Fixtures/property_accessor.php Tests/DependencyInjection/Fixtures/property_accessor_disabled.php Tests/DependencyInjection/Fixtures/property_accessor_overridden.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_property_access::bundle::PropertyAccessBundle;
use php2rs_rustfony_property_access::dependency_injection::{CLASS, register_classes};
use php2rs_rustfony_property_access::property_accessor::{
    DISALLOW_MAGIC_METHODS, DO_NOT_THROW, MAGIC_CALL, MAGIC_GET, MAGIC_SET, THROW_ON_INVALID_INDEX,
    THROW_ON_INVALID_PROPERTY_PATH,
};
use symfony_bundle_test::{Passes, container, container_from, registry};
use symfony_cache::ArrayAdapter;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass,
};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::loader::lock;
use symfony_dependency_injection::{ContainerBuilder, Definition};

/// `$this->createContainerFromFile($file, $debug)`.
fn create_container(config: Option<PhpArray>, debug: bool) -> ContainerBuilder {
    let builder = container(
        &registry(register_classes),
        &php_array!["kernel.debug" => debug],
    )
    .unwrap();
    let bundle = PropertyAccessBundle::bundle();
    container_from(&[&bundle], builder, Passes::None, move |file| {
        lock(&file.container)
            .load_from_extension("property_access", config.clone())
            .map(|_| ())
    })
    .unwrap()
}

#[track_caller]
fn assert_arguments(definition: &Definition, magic_methods: i64, throw: i64, wildcard: bool) {
    assert_eq!(Value::Int(magic_methods), definition.argument(0).unwrap());
    assert_eq!(Value::Int(throw), definition.argument(1).unwrap());
    assert_eq!(Value::Bool(wildcard), definition.argument(5).unwrap());
}

#[test]
fn testPropertyAccessWithDefaultValue() {
    let container = create_container(None, false);

    assert_arguments(
        &container.get_definition("property_accessor").unwrap(),
        MAGIC_SET | MAGIC_GET,
        THROW_ON_INVALID_PROPERTY_PATH,
        false,
    );
}

#[test]
fn testPropertyAccessWithOverriddenValues() {
    let config = php_array![
        "magic_call" => true,
        "magic_get" => true,
        "magic_set" => false,
        "throw_exception_on_invalid_index" => true,
        "throw_exception_on_invalid_property_path" => false,
        "wildcard_reads" => true,
    ];
    let container = create_container(Some(config), false);

    assert_arguments(
        &container.get_definition("property_accessor").unwrap(),
        MAGIC_GET | MAGIC_CALL,
        THROW_ON_INVALID_INDEX,
        true,
    );
}

#[test]
fn testDisabledPropertyAccessRegistersNoService() {
    let container = create_container(Some(php_array!["enabled" => false]), false);

    assert!(!container.has("property_accessor"));
    assert!(!container.has("cache.property_access"));
}

#[test]
fn testOptionsReadByTheExtensionResolveEnvVars() {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.debug", false).unwrap();
    container
        .set_parameter("env(PROPERTY_ACCESS_ENABLED)", "0")
        .unwrap();
    let extension = PropertyAccessBundle::bundle().get_container_extension();
    container.register_extension(extension.unwrap().unwrap());
    let config = [
        "magic_call",
        "magic_get",
        "magic_set",
        "throw_exception_on_invalid_index",
        "throw_exception_on_invalid_property_path",
        "wildcard_reads",
    ]
    .into_iter()
    .map(|option| {
        let value = Value::from("%env(bool:PROPERTY_ACCESS_ENABLED)%");
        (Key::from(option), value)
    })
    .collect();
    container
        .load_from_extension("property_access", Some(config))
        .unwrap();

    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    let definition = container.get_definition("property_accessor").unwrap();
    let argument = |i: i64| definition.argument(i).unwrap();
    assert_eq!(Value::Int(DISALLOW_MAGIC_METHODS), argument(0));
    assert_eq!(Value::Int(DO_NOT_THROW), argument(1));
    assert_eq!(
        Value::from("%env(bool:PROPERTY_ACCESS_ENABLED)%"),
        container
            .resolve_env_placeholders(argument(5), &EnvFormat::Placeholder, None)
            .unwrap()
    );
}

#[test]
fn testPropertyAccessCache() {
    let container = create_container(None, false);

    let cache = container.get_definition("cache.property_access").unwrap();
    assert_eq!(
        Value::Array(php_array![CLASS, "createCache"]),
        cache.factory(),
        "PropertyAccessor::createCache() should be used in non-debug mode"
    );
    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\AdapterInterface"),
        cache.class().as_deref()
    );
    assert_eq!(
        php_array![php_array!["clearer" => "cache.system_clearer"]],
        cache.tag("cache.pool")
    );
}

#[test]
fn testPropertyAccessCacheWithDebug() {
    let container = create_container(None, true);

    let cache = container.get_definition("cache.property_access").unwrap();
    assert_eq!(Value::Null, cache.factory());
    assert_eq!(
        Some(ArrayAdapter::CLASS),
        cache.class().as_deref(),
        "ArrayAdapter should be used in debug mode"
    );
}
