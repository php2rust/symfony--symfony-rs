//! Port of `Tests/Command/DebugFirewallCommandTest.php`.
//!
//! The `Container`s are service locators. The expected outputs are
//! upstream's fixtures (`Tests/Fixtures/Descriptor/*.txt`), read from
//! `upstream/`.
//!
//! Upstream: symfony/security-bundle Tests/Command/DebugFirewallCommandTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::command::DebugFirewallCommand;
use php2rs_rustfony_security_bundle::security::firewall_context::{
    FIREWALL_CONTEXT, FirewallContextInterface,
};
use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext,
};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use psr_container::ContainerInterface;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_event_dispatcher::dependency_injection::EventDispatcherObject;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_http::authentication::AuthenticatorInterface;
use symfony_security_http::authenticator::passport::Passport;

/// `Tests/Fixtures/DummyAuthenticator.php`.
struct DummyAuthenticator(&'static str);

impl AuthenticatorInterface for DummyAuthenticator {
    fn class(&self) -> &str {
        self.0
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(None)
    }

    fn authenticate(&self, _: &RequestHandle) -> Result<Passport, Throwable> {
        unreachable!()
    }

    fn create_token(&self, _: &mut Passport, _: &str) -> Result<TokenRef, Throwable> {
        unreachable!()
    }

    fn on_authentication_success(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
        _: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _: &RequestHandle,
        _: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

fn dummy_authenticator() -> Arc<dyn AuthenticatorInterface> {
    Arc::new(DummyAuthenticator(
        "Symfony\\Bundle\\SecurityBundle\\Tests\\Fixtures\\DummyAuthenticator",
    ))
}

/// `new Container()` with each service `set()`.
fn container(services: Vec<(&str, Value)>) -> Arc<dyn ContainerInterface> {
    Arc::new(ServiceLocator::new(
        services
            .into_iter()
            .map(|(id, service)| {
                (
                    id.to_owned(),
                    LocatorEntry::new(move |_| Ok(service.clone())),
                )
            })
            .collect(),
    ))
}

fn context_value(config: FirewallConfig) -> Value {
    let context: Arc<dyn FirewallContextInterface> = Arc::new(FirewallContext::new(
        Vec::new(),
        None,
        None,
        Some(Arc::new(config)),
    ));
    ServiceObject::value(FIREWALL_CONTEXT, &[], context)
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

fn tester(command: DebugFirewallCommand) -> CommandTester {
    CommandTester::new(command.command().unwrap())
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(false).unwrap()
}

/// `getFixtureOutput($file)`, or `None` when `upstream/` is not fetched.
fn get_fixture_output(file: &str) -> Option<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/security-bundle/Tests/Fixtures/Descriptor")
        .join(file);
    if let Ok(contents) = std::fs::read_to_string(&path) {
        Some(contents.trim().to_owned())
    } else {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

fn main_config(options: FirewallConfigOptions, user_checker: &str) -> FirewallConfig {
    FirewallConfig::new("main", user_checker, options)
}

#[test]
fn testFirewallListOutputMatchesFixture() {
    let firewall_names = names(&["main", "api"]);

    let command = DebugFirewallCommand::new(
        firewall_names,
        container(Vec::new()),
        container(Vec::new()),
        Vec::new(),
    );
    let mut tester = tester(command);

    assert_eq!(
        0,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );
    assert!(display(&mut tester).contains("Firewalls"));
    assert!(display(&mut tester).contains("The following firewalls are defined:"));
    assert!(display(&mut tester).contains("* main"));
    assert!(display(&mut tester).contains("* api"));
    assert!(display(&mut tester).contains("To view details of a specific firewall"));
}

#[test]
fn testFirewallNotFoundDisplaysError() {
    let firewall_names = names(&["main", "api"]);

    let authenticators = Vec::new();

    let command = DebugFirewallCommand::new(
        firewall_names,
        container(Vec::new()),
        container(Vec::new()),
        authenticators,
    );

    let mut tester = tester(command);

    assert_eq!(
        1,
        tester
            .execute(php_array! { "name" => "admin" }, ExecuteOptions::default())
            .unwrap()
    );
    assert!(display(&mut tester).contains("Firewall admin was not found."));
    assert!(display(&mut tester).contains("Available firewalls are: main, api"));
}

#[test]
fn testFirewallMainOutputMatchesFixture() {
    let Some(expected) = get_fixture_output("firewall_main_output.txt") else {
        return;
    };
    let firewall_names = names(&["main"]);

    let config = main_config(
        FirewallConfigOptions {
            request_matcher: None,
            security_enabled: true,
            stateless: false,
            provider: Some("user_provider_service".to_owned()),
            context: Some("main".to_owned()),
            entry_point: Some("entry_point_service".to_owned()),
            access_denied_handler: Some("access_denied_handler_service".to_owned()),
            access_denied_url: Some("/access-denied".to_owned()),
            authenticators: Vec::new(),
            switch_user: None,
            logout: None,
        },
        "user_checker_service",
    );

    let contexts = container(vec![(
        "security.firewall.map.context.main",
        context_value(config),
    )]);

    let event_dispatchers = container(Vec::new());
    let authenticators = vec![("main".to_owned(), vec![dummy_authenticator()])];

    let command =
        DebugFirewallCommand::new(firewall_names, contexts, event_dispatchers, authenticators);
    let mut tester = tester(command);

    assert_eq!(
        0,
        tester
            .execute(
                php_array! { "name" => "main", "--events" => true },
                ExecuteOptions::default()
            )
            .unwrap()
    );
    assert_eq!(expected, display(&mut tester).replace("\r\n", "\n").trim());
}

#[test]
fn testFirewallWithEventsOutputMatchesFixture() {
    let Some(expected) = get_fixture_output("firewall_main_with_events_output.txt") else {
        return;
    };
    let firewall_names = names(&["main"]);

    let config = main_config(
        FirewallConfigOptions {
            context: Some("main".to_owned()),
            stateless: false,
            provider: Some("user_provider_service".to_owned()),
            entry_point: Some("entry_point_service".to_owned()),
            access_denied_handler: Some("access_denied_handler_service".to_owned()),
            access_denied_url: Some("/access-denied".to_owned()),
            ..FirewallConfigOptions::default()
        },
        "user_checker_service",
    );

    let contexts = container(vec![(
        "security.firewall.map.context.main",
        context_value(config),
    )]);

    let dispatcher = Arc::new(EventDispatcher::new());
    let listener = Listener::closure(|_, _, _| Ok(()));
    let listener_two = Listener::closure(|_, _, _| Ok(()));
    dispatcher
        .add_listener("security.event", listener, 42)
        .unwrap();
    dispatcher
        .add_listener("security.event", listener_two, 42)
        .unwrap();

    let event_dispatchers = container(vec![(
        "security.event_dispatcher.main",
        EventDispatcherObject::full(
            "Symfony\\Component\\EventDispatcher\\EventDispatcher",
            dispatcher,
        )
        .into_value(),
    )]);

    let authenticator = dummy_authenticator();
    let authenticator_two = dummy_authenticator();
    let authenticator_three = dummy_authenticator();
    let authenticators = vec![
        ("main".to_owned(), vec![authenticator, authenticator_two]),
        ("api".to_owned(), vec![authenticator_three]),
    ];

    let command =
        DebugFirewallCommand::new(firewall_names, contexts, event_dispatchers, authenticators);
    let mut tester = tester(command);

    assert_eq!(
        0,
        tester
            .execute(
                php_array! { "name" => "main", "--events" => true },
                ExecuteOptions::default()
            )
            .unwrap()
    );
    assert_eq!(expected, display(&mut tester).replace("\r\n", "\n").trim());
}

#[test]
fn testFirewallWithSwitchUserDisplaysSection() {
    let Some(expected) = get_fixture_output("firewall_main_with_switch_user.txt") else {
        return;
    };
    let firewall_names = names(&["main"]);

    let switch_user_config = php_array! {
        "parameter" => "_switch_user_test",
        "provider" => "custom_provider_test",
        "role" => "ROLE_ALLOWED_TO_SWITCH",
    };

    let config = main_config(
        FirewallConfigOptions {
            context: Some("main".to_owned()),
            stateless: false,
            provider: Some("user_provider_service_test".to_owned()),
            entry_point: Some("entry_point_service_test".to_owned()),
            access_denied_handler: Some("access_denied_handler_service_test".to_owned()),
            access_denied_url: Some("/access-denied-test".to_owned()),
            switch_user: Some(switch_user_config),
            ..FirewallConfigOptions::default()
        },
        "user_checker_service_test",
    );

    let contexts = container(vec![(
        "security.firewall.map.context.main",
        context_value(config),
    )]);

    let event_dispatchers = container(Vec::new());
    let authenticator = dummy_authenticator();
    // createStub(AuthenticatorInterface::class)
    let authenticator_two: Arc<dyn AuthenticatorInterface> = Arc::new(DummyAuthenticator(
        "Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface",
    ));
    let authenticators = vec![
        ("main".to_owned(), vec![authenticator]),
        ("api".to_owned(), vec![authenticator_two]),
    ];

    let command =
        DebugFirewallCommand::new(firewall_names, contexts, event_dispatchers, authenticators);
    let mut tester = tester(command);

    assert_eq!(
        0,
        tester
            .execute(php_array! { "name" => "main" }, ExecuteOptions::default())
            .unwrap()
    );
    assert_eq!(expected, display(&mut tester).replace("\r\n", "\n").trim());
}
