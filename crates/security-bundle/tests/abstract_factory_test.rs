//! Port of `Tests/DependencyInjection/Security/Factory/AbstractFactoryTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/AbstractFactoryTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::authenticator_factory_interface::Authenticators;
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AbstractFactory, AuthenticatorFactoryInterface,
};

/// `class StubFactory extends AbstractFactory`.
#[derive(Debug, Default)]
struct StubFactory {
    parent: AbstractFactory,
}

impl AuthenticatorFactoryInterface for StubFactory {
    fn get_priority(&self) -> i64 {
        0
    }

    fn get_key(&self) -> &'static str {
        "stub"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.parent.add_configuration(builder)
    }

    fn create_authenticator(
        &self,
        container: &mut ContainerBuilder,
        firewall_name: &str,
        config: &PhpArray,
        _user_provider_id: Option<&str>,
    ) -> Result<Authenticators> {
        let key = self.get_key();
        self.parent
            .create_authentication_success_handler(key, container, firewall_name, config)?;
        self.parent
            .create_authentication_failure_handler(key, container, firewall_name, config)?;

        Ok(Authenticators::One("stub_authenticator_id".to_owned()))
    }

    fn is_abstract_factory(&self) -> bool {
        true
    }
}

/// `callFactory($firewallName, $config, $userProviderId, $defaultEntryPointId)`.
fn call_factory(
    container: &mut ContainerBuilder,
    firewall_name: &str,
    config: &PhpArray,
    user_provider_id: &str,
) {
    StubFactory::default()
        .create_authenticator(container, firewall_name, config, Some(user_provider_id))
        .unwrap();
}

/// `$methodCalls[$i]`: the method and its first argument.
fn call(calls: &PhpArray, i: i64) -> (String, Value) {
    let call = calls.get(&Key::Int(i)).unwrap().as_array().unwrap();
    let method = call.get(&Key::Int(0)).unwrap().to_php_string().unwrap();
    let arguments = call.get(&Key::Int(1)).unwrap().as_array().unwrap();
    (
        method.to_string_lossy().into_owned(),
        arguments.get(&Key::Int(0)).unwrap().clone(),
    )
}

/// `(string) $arguments[$key]`, a reference's service id.
fn reference_id(arguments: &PhpArray, key: &str) -> Option<String> {
    Reference::from_value(arguments.get(&Key::from(key)).unwrap()).map(|r| r.id().to_owned())
}

#[rstest]
#[case::default(None, true)]
#[case::custom(Some("custom_failure_handler"), false)]
fn testDefaultFailureHandler(
    #[case] service_id: Option<&str>,
    #[case] default_handler_injection: bool,
) {
    let mut container = ContainerBuilder::new();
    let mut options = php_array!["remember_me" => true, "login_path" => "/bar"];
    if let Some(service_id) = service_id {
        options.insert("failure_handler", Value::from(service_id));
        container.register(service_id, Some("stdClass")).unwrap();
    }

    call_factory(&mut container, "foo", &options, "user_provider");

    let failure_handler = container
        .get_definition("security.authentication.failure_handler.foo.stub")
        .unwrap();

    let expected_failure_handler_options = Value::from(php_array!["login_path" => "/bar"]);
    let method_calls = failure_handler.method_calls();
    if default_handler_injection {
        assert_eq!(
            ("setOptions".to_owned(), expected_failure_handler_options),
            call(&method_calls, 0)
        );
    } else {
        assert_eq!(0, method_calls.len());
        assert!(failure_handler.is_child());
        assert_eq!(
            Some("security.authentication.custom_failure_handler".to_owned()),
            failure_handler.parent()
        );
        let arguments = failure_handler.arguments();
        assert_eq!(
            service_id.map(str::to_owned),
            reference_id(&arguments, "index_0")
        );
        assert_eq!(
            Some(&expected_failure_handler_options),
            arguments.get(&Key::from("index_1"))
        );
    }
}

#[rstest]
#[case::default(None, true)]
#[case::custom(Some("custom_success_handler"), false)]
fn testDefaultSuccessHandler(
    #[case] service_id: Option<&str>,
    #[case] default_handler_injection: bool,
) {
    let mut container = ContainerBuilder::new();
    let mut options = php_array!["remember_me" => true, "default_target_path" => "/bar"];
    if let Some(service_id) = service_id {
        options.insert("success_handler", Value::from(service_id));
        container.register(service_id, Some("stdClass")).unwrap();
    }

    call_factory(&mut container, "foo", &options, "user_provider");

    let success_handler = container
        .get_definition("security.authentication.success_handler.foo.stub")
        .unwrap();
    let method_calls = success_handler.method_calls();

    let expected_success_handler_options = Value::from(php_array!["default_target_path" => "/bar"]);
    let expected_firewall_name = Value::from("foo");
    if default_handler_injection {
        assert_eq!(
            vec![
                ("setOptions".to_owned(), expected_success_handler_options),
                ("setFirewallName".to_owned(), expected_firewall_name),
            ],
            vec![call(&method_calls, 0), call(&method_calls, 1)]
        );
    } else {
        assert_eq!(0, method_calls.len());
        assert!(success_handler.is_child());
        assert_eq!(
            Some("security.authentication.custom_success_handler".to_owned()),
            success_handler.parent()
        );
        let arguments = success_handler.arguments();
        assert_eq!(
            service_id.map(str::to_owned),
            reference_id(&arguments, "index_0")
        );
        assert_eq!(
            (
                Some(&expected_success_handler_options),
                Some(&expected_firewall_name)
            ),
            (
                arguments.get(&Key::from("index_1")),
                arguments.get(&Key::from("index_2"))
            )
        );
    }
}

#[test]
fn testDefaultFailureHandlerReceivesRefererOptionsAndFirewallName() {
    let mut container = ContainerBuilder::new();

    call_factory(
        &mut container,
        "main",
        &php_array!["use_referer" => true],
        "user_provider",
    );

    let handler = container
        .get_definition("security.authentication.failure_handler.main.stub")
        .unwrap();

    assert_eq!(handler.argument(4).unwrap(), Value::from("main"));
    assert_eq!(handler.method_calls().len(), 1);
    assert_eq!(
        call(&handler.method_calls(), 0),
        (
            "setOptions".to_owned(),
            Value::Array(php_array!["use_referer" => true])
        )
    );
}
