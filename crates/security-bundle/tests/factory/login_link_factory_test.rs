//! Port of `Tests/DependencyInjection/Security/Factory/LoginLinkFactoryTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/LoginLinkFactoryTest.php

use php2rs_compatibility_tools::value::{Key, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, LoginLinkFactory,
};
use symfony_dependency_injection::ContainerBuilder;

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

#[test]
fn testSecretAcceptsSeveralSecrets() {
    let mut container = ContainerBuilder::new();
    let factory = LoginLinkFactory::new();
    let config = process_config(
        &factory,
        "login-link",
        php_array![
            "check_route" => "app_check_login_link",
            "signature_properties" => php_array!["email"],
            "secret" => php_array!["new", "old"],
        ],
    );

    factory
        .create_authenticator(&mut container, "firewall1", &config, Some("userprovider"))
        .unwrap();

    assert_eq!(
        container
            .get_definition("security.authenticator.login_link_signature_hasher.firewall1")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::Array(php_array!["new", "old"])
    );
}

#[test]
fn testSecretDefaultsToTheKernelSecret() {
    let config = process_config(
        &LoginLinkFactory::new(),
        "login-link",
        php_array![
            "check_route" => "app_check_login_link",
            "signature_properties" => php_array!["email"],
        ],
    );

    assert_eq!(
        config.get(&Key::from("secret")),
        Some(&Value::Array(php_array!["%kernel.secret%"]))
    );
}
