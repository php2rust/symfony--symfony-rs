//! Port of `Tests/DependencyInjection/Security/Factory/RememberMeFactoryTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/RememberMeFactoryTest.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_framework_bundle::dependency_injection::{FrameworkExtension, Platform};
use symfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, RememberMeFactory,
};

use super::process_config;

/// `Cookie::SAMESITE_LAX`.
const SAMESITE_LAX: &str = "lax";

/// `$options[$key]`.
fn option(options: &PhpArray, key: &str) -> Value {
    options.get(&Key::from(key)).unwrap().clone()
}

/// `createFactory($container, $frameworkConfig)`.
fn create_factory(
    container: &mut ContainerBuilder,
    framework_config: Option<PhpArray>,
) -> RememberMeFactory {
    if let Some(framework_config) = framework_config {
        container.register_extension(Arc::new(FrameworkExtension::new(Platform::default())));
        container
            .load_from_extension("framework", Some(framework_config))
            .unwrap();
    }

    let factory = RememberMeFactory::new();
    factory.prepend(container).unwrap();
    factory
}

/// `processConfig($factory, $rememberMeConfig)`: the config plus
/// `['secret' => 'very']`.
fn process(factory: &RememberMeFactory, mut remember_me_config: PhpArray) -> PhpArray {
    if !remember_me_config.contains_key(&Key::from("secret")) {
        remember_me_config.insert("secret", Value::from("very"));
    }
    process_config(factory, "remember_me", remember_me_config)
}

/// `createHandlerOptions($frameworkConfig, $rememberMeConfig)`.
fn create_handler_options(
    framework_config: Option<PhpArray>,
    remember_me_config: PhpArray,
) -> PhpArray {
    let mut container = ContainerBuilder::new();
    let factory = create_factory(&mut container, framework_config);

    let config = process(&factory, remember_me_config);
    factory
        .create_authenticator(
            &mut container,
            "main",
            &config,
            Some("security.user.provider.concrete.default"),
        )
        .unwrap();

    container
        .get_definition("security.authenticator.remember_me_handler.main")
        .unwrap()
        .argument(3)
        .unwrap()
        .as_array()
        .cloned()
        .unwrap()
}

/// `createFirewallConfig($frameworkConfig, $rememberMeConfig)`.
fn create_firewall_config(
    framework_config: Option<PhpArray>,
    remember_me_config: PhpArray,
) -> PhpArray {
    let mut container = ContainerBuilder::new();
    let factory = create_factory(&mut container, framework_config);
    process(&factory, remember_me_config)
}

#[test]
fn testCookieFollowsTheSessionCookieDefaults() {
    let options = create_handler_options(
        Some(php_array!["session" => php_array!["enabled" => true]]),
        PhpArray::new(),
    );

    assert_eq!(option(&options, "secure"), Value::Null);
    assert_eq!(option(&options, "samesite"), Value::from(SAMESITE_LAX));
}

#[test]
fn testCookieFollowsTheConfiguredSessionCookie() {
    let options = create_handler_options(
        Some(php_array!["session" => php_array![
            "enabled" => true,
            "cookie_secure" => false,
            "cookie_samesite" => Value::Null,
        ]]),
        PhpArray::new(),
    );

    assert_eq!(option(&options, "secure"), Value::Bool(false));
    assert_eq!(option(&options, "samesite"), Value::Null);
}

#[test]
fn testCookieDefaultsWithoutFrameworkBundle() {
    let options = create_handler_options(None, PhpArray::new());

    assert_eq!(option(&options, "secure"), Value::Null);
    assert_eq!(option(&options, "samesite"), Value::from(SAMESITE_LAX));
}

#[test]
fn testFirewallConfigWinsOverTheSessionCookie() {
    let options = create_handler_options(
        Some(php_array!["session" => php_array!["enabled" => true]]),
        php_array!["secure" => false, "samesite" => Value::Null],
    );

    assert_eq!(option(&options, "secure"), Value::Bool(false));
    assert_eq!(option(&options, "samesite"), Value::Null);
}

#[test]
fn testSecureIsAnAllowedValue() {
    let config = create_firewall_config(None, php_array!["secure" => "auto"]);

    assert_eq!(option(&config, "secure"), Value::from("auto"));
}

#[test]
fn testTheConfigTreeDoesNotDependOnTheSessionCookie() {
    let with_session_defaults = create_firewall_config(
        Some(php_array!["session" => php_array!["enabled" => true]]),
        PhpArray::new(),
    );
    let with_configured_session = create_firewall_config(
        Some(php_array!["session" => php_array![
            "enabled" => true,
            "cookie_secure" => false,
            "cookie_samesite" => Value::Null,
        ]]),
        PhpArray::new(),
    );

    assert_eq!(with_session_defaults, with_configured_session);
    assert!(!with_session_defaults.contains_key(&Key::from("secure")));
    assert!(!with_session_defaults.contains_key(&Key::from("samesite")));
}
