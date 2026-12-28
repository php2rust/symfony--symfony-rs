//! Tests/Extension/ExtensionTest.php. Names and assertions are
//! PHPUnit's. The fixture extensions are Rust types that keep an
//! [`Extension`]; the fixture `Configuration` classes are entries of the
//! container's class registry (what upstream's reflection finds), and
//! `ValidConfig\Configuration` is the config tree its `newInstance()`
//! gives.
//!
//! Upstream: symfony/dependency-injection Tests/Extension/ExtensionTest.php Tests/Fixtures/Extension/ValidConfig/ValidConfigExtension.php Tests/Fixtures/Extension/ValidConfig/Configuration.php
//! Upstream: symfony/dependency-injection Tests/Fixtures/Extension/SemiValidConfig/SemiValidConfigExtension.php Tests/Fixtures/Extension/SemiValidConfig/Configuration.php
//! Upstream: symfony/dependency-injection Tests/Fixtures/Extension/InvalidConfig/InvalidConfigExtension.php Tests/Fixtures/Extension/InvalidConfig/Configuration.php
#![allow(non_snake_case, clippy::unwrap_used)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::class_metadata::{MethodMetadata, ParameterMetadata};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::exception::ErrorKind;
use php2rs_rustfony_dependency_injection::extension::{CONFIGURATION_INTERFACE, Extension};
use php2rs_rustfony_dependency_injection::{ClassMetadata, ClassRegistry};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;

const FIXTURES: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Extension\\";

/// `ValidConfig\Configuration` (and `SemiValidConfig\Configuration`,
/// whose tree is the same).
struct Configuration;

impl ConfigurationInterface for Configuration {
    fn get_config_tree_builder(
        &self,
    ) -> Result<TreeBuilder, symfony_config::definition::exception::Error> {
        TreeBuilder::new("root")
    }
}

/// A fixture extension: its class, and the `Extension` it extends.
fn extension(class: &str) -> Extension {
    Extension::new(class)
}

/// The container, with the fixture classes reflection finds.
fn container() -> ContainerBuilder {
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::interface(CONFIGURATION_INTERFACE));
    classes.add_class(
        ClassMetadata::class(&format!("{FIXTURES}ValidConfig\\Configuration"))
            .with_interfaces(&[CONFIGURATION_INTERFACE]),
    );
    classes.add_class(
        ClassMetadata::class(&format!("{FIXTURES}SemiValidConfig\\Configuration"))
            .with_interfaces(&[CONFIGURATION_INTERFACE])
            .with_method(
                MethodMetadata::public("__construct")
                    .with_parameters(vec![ParameterMetadata::new("required", None)]),
            ),
    );
    classes.add_class(ClassMetadata::class(&format!(
        "{FIXTURES}InvalidConfig\\Configuration"
    )));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
}

fn get_configuration(class: &str) -> Option<Box<dyn ConfigurationInterface>> {
    extension(class)
        .get_configuration(&mut container(), || Box::new(Configuration))
        .unwrap()
}

fn enabled(value: Value) -> PhpArray {
    let mut config = PhpArray::new();
    config.insert("enabled", value);
    config
}

#[test]
fn testIsConfigEnabledReturnsTheResolvedValue() {
    // getResolvedEnabledFixtures
    for enabled_value in [true, false] {
        let extension = extension(
            "Symfony\\Component\\DependencyInjection\\Tests\\Extension\\EnableableExtension",
        );
        assert_eq!(
            enabled_value,
            extension
                .is_config_enabled(
                    &ContainerBuilder::new(),
                    &enabled(Value::Bool(enabled_value))
                )
                .unwrap()
        );
    }
}

#[test]
fn testIsConfigEnabledOnNonEnableableConfig() {
    let extension =
        extension("Symfony\\Component\\DependencyInjection\\Tests\\Extension\\EnableableExtension");
    let e = extension
        .is_config_enabled(&ContainerBuilder::new(), &PhpArray::new())
        .unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
    assert_eq!("The config array has no 'enabled' key.", e.message());
}

#[test]
fn testNoConfiguration() {
    assert!(
        get_configuration(
            "Symfony\\Component\\DependencyInjection\\Tests\\Extension\\EnableableExtension"
        )
        .is_none()
    );
}

#[test]
fn testValidConfiguration() {
    assert!(get_configuration(&format!("{FIXTURES}ValidConfig\\ValidConfigExtension")).is_some());
}

#[test]
fn testSemiValidConfiguration() {
    assert!(
        get_configuration(&format!(
            "{FIXTURES}SemiValidConfig\\SemiValidConfigExtension"
        ))
        .is_none()
    );
}

#[test]
fn testInvalidConfiguration() {
    let e = extension(&format!("{FIXTURES}InvalidConfig\\InvalidConfigExtension"))
        .get_configuration(&mut container(), || Box::new(Configuration))
        .err()
        .unwrap();
    assert_eq!(&ErrorKind::Logic, e.kind());
    assert_eq!(
        "The extension configuration class \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Extension\\InvalidConfig\\Configuration\" must implement \"Symfony\\Component\\Config\\Definition\\ConfigurationInterface\".",
        e.message()
    );
}

/// Port-specific: `getAlias()`'s convention, which upstream tests through
/// the extensions of other tests.
#[test]
fn get_alias_follows_the_naming_convention() {
    assert_eq!(
        "acme_hello",
        extension("Acme\\HelloBundle\\DependencyInjection\\AcmeHelloExtension")
            .get_alias()
            .unwrap()
    );
    let e = extension("Acme\\HelloBundle\\DependencyInjection\\AcmeHello")
        .get_alias()
        .unwrap_err();
    assert_eq!(&ErrorKind::BadMethodCall, e.kind());
    assert_eq!(
        "This extension does not follow the naming convention; you must overwrite the getAlias() method.",
        e.message()
    );
}
