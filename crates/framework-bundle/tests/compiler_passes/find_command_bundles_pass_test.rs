//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\FindCommandBundlesPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/FindCommandBundlesPassTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_framework_bundle::dependency_injection::compiler::FindCommandBundlesPass;

const NS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Compiler\\";
const BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Bundle\\Bundle";
const ABSTRACT_BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Bundle\\AbstractBundle";

fn class(name: &str) -> String {
    format!("{NS}{name}")
}

/// A builder that knows `InertBundle`, `CommandRegisteringBundle` and
/// `DiBundle`.
fn container(bundles: PhpArray) -> ContainerBuilder {
    let register_commands = || MethodMetadata::public("registerCommands");
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(BUNDLE).with_method(register_commands()));
    registry.add_class(ClassMetadata::class(ABSTRACT_BUNDLE).with_parent(BUNDLE));
    registry.add_class(ClassMetadata::class(&class("InertBundle")).with_parent(BUNDLE));
    registry.add_class(
        ClassMetadata::class(&class("CommandRegisteringBundle"))
            .with_parent(BUNDLE)
            .with_method(register_commands()),
    );
    registry.add_class(ClassMetadata::class(&class("DiBundle")).with_parent(ABSTRACT_BUNDLE));

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.bundles", bundles).unwrap();
    container
}

#[test]
fn testOnlyBundlesOverridingRegisterCommandsAreListed() {
    let mut container = container(php_array![
        "InertBundle" => class("InertBundle"),
        "CommandRegisteringBundle" => class("CommandRegisteringBundle"),
        "DiBundle" => class("DiBundle"),
        "MissingBundle" => class("MissingBundle"),
    ]);

    FindCommandBundlesPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::Array(php_array!["CommandRegisteringBundle"]),
        container.get_parameter("console.command.bundles").unwrap()
    );
}

#[test]
fn testParameterIsSetWhenNoBundleOverridesRegisterCommands() {
    let mut container = container(php_array!["InertBundle" => class("InertBundle")]);

    FindCommandBundlesPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::Array(PhpArray::new()),
        container.get_parameter("console.command.bundles").unwrap()
    );
}
