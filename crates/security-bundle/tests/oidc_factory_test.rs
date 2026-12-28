//! Port of `Tests/DependencyInjection/Security/UserProvider/OidcFactoryTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/UserProvider/OidcFactoryTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_config::Processor;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::ContainerBuilder;
use symfony_security_bundle::dependency_injection::security::user_provider::{
    OidcFactory, UserProviderFactoryInterface as _,
};

#[test]
fn testGetKey() {
    assert_eq!(OidcFactory.get_key(), "oidc");
}

#[test]
fn testCreateRegistersChildOfBuiltinProvider() {
    let mut container = ContainerBuilder::new();

    OidcFactory
        .create(
            &mut container,
            "security.user.provider.concrete.oidc_users",
            &PhpArray::new(),
        )
        .unwrap();

    assert!(container.has_definition("security.user.provider.concrete.oidc_users"));
    let definition = container
        .get_definition("security.user.provider.concrete.oidc_users")
        .unwrap();
    assert!(definition.is_child());
    assert_eq!(
        definition.parent().as_deref(),
        Some("security.user.provider.oidc")
    );
}

#[test]
fn testAddConfigurationDefaultsEmptyToEnabled() {
    let root_node = ArrayNodeDefinition::new("oidc");
    OidcFactory.add_configuration(&root_node).unwrap();

    let config = Processor::new()
        .process(&root_node.get_node(true).unwrap(), &php_array![Value::Null])
        .unwrap();

    assert_eq!(config, php_array!["enabled" => true]);
}
