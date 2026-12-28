//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\RegisterEntryPointsPassTest.php.
//!
//! `CustomAuthenticator` is in the class registry as an
//! `AuthenticationEntryPointInterface`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/RegisterEntryPointsPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::RegisterEntryPointPass;
use symfony_dependency_injection::argument::AbstractArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};

const ENTRY_POINT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\AuthenticationEntryPointInterface";
const CUSTOM_AUTHENTICATOR: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\Compiler\\CustomAuthenticator";

fn abstract_argument() -> Value {
    Value::from(AbstractArgument::new(""))
}

#[test]
fn testProcessResolvesChildDefinitionsClass() {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(ENTRY_POINT_INTERFACE));
    registry.add_class(
        ClassMetadata::class(CUSTOM_AUTHENTICATOR).with_interfaces(&[ENTRY_POINT_INTERFACE]),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    container
        .set_parameter("security.firewalls", php_array!["main"])
        .unwrap();
    container
        .set_parameter(
            "security.main._indexed_authenticators",
            php_array!["custom" => "security.authenticator.custom_authenticator.main"],
        )
        .unwrap();

    container
        .register(
            "security.authenticator.manager.main",
            Some("Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager"),
        )
        .unwrap();
    container
        .register(
            "security.exception_listener.main",
            Some("Symfony\\Component\\Security\\Http\\Firewall\\ExceptionListener"),
        )
        .unwrap()
        .set_arguments(PhpArray::list([
            abstract_argument(),
            abstract_argument(),
            abstract_argument(),
            abstract_argument(),
            Value::Null, // entry point
        ]));
    let config = container
        .register(
            "security.firewall.map.config.main",
            Some("Symfony\\Bundle\\SecurityBundle\\Security\\FirewallConfig"),
        )
        .unwrap();
    config.set_arguments(PhpArray::list([
        abstract_argument(),
        abstract_argument(),
        abstract_argument(),
        abstract_argument(),
        abstract_argument(),
        abstract_argument(),
        abstract_argument(),
        Value::Null, // entry point,
    ]));

    container
        .register("custom_authenticator", Some(CUSTOM_AUTHENTICATOR))
        .unwrap()
        .set_abstract(true);

    container
        .set_definition(
            "security.authenticator.custom_authenticator.main",
            Definition::child("custom_authenticator"),
        )
        .unwrap();

    RegisterEntryPointPass::new()
        .process(&mut container)
        .unwrap();

    assert!(config.argument(7).unwrap().identical(&Value::from(
        "security.authenticator.custom_authenticator.main"
    )));
}
