//! Port of `Tests/DependencyInjection/Security/Factory/LoginLinkFactoryTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/LoginLinkFactoryTest.php

use php_value::{Key, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, LoginLinkFactory,
};

use super::process_config;

#[test]
fn testBasicServiceConfiguration() {
    let mut container = ContainerBuilder::new();

    let config = php_array![
        "check_route" => "app_check_login_link",
        "lifetime" => Value::Int(500),
        "signature_properties" => php_array!["email", "password"],
        "success_handler" => "success_handler_service_id",
        "failure_handler" => "failure_handler_service_id",
    ];

    let factory = LoginLinkFactory::new();
    let finalized_config = process_config(&factory, "login-link", config);
    factory
        .create_authenticator(
            &mut container,
            "firewall1",
            &finalized_config,
            Some("userprovider"),
        )
        .unwrap();

    assert!(container.has_definition("security.authenticator.login_link"));
    assert!(container.has_definition("security.authenticator.login_link_handler.firewall1"));
    assert_eq!(
        container
            .get_definition("security.authenticator.abstract_login_link_signature_hasher")
            .unwrap()
            .arguments()
            .get(&Key::from("$purpose")),
        Some(&Value::from("login_link"))
    );
}
