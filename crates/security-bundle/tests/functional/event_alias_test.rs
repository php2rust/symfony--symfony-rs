//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\EventAliasTest.php.
//!
//! Upstream: symfony/security-bundle Tests/Functional/EventAliasTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_event_dispatcher::dependency_injection::{callable_of, dispatcher_of};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::authentication_events::AUTHENTICATION_SUCCESS;
use symfony_security_core::event::AuthenticationSuccessEvent;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::event::{InteractiveLoginEvent, SwitchUserEvent};
use symfony_security_http::security_events::{INTERACTIVE_LOGIN, SWITCH_USER};

use super::app::{data, with_test_case};
use super::bundles::TestSubscriber;

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\EventAliasTest";

/// `new InMemoryUser($name, 'password')`.
fn user(name: &str) -> UserRef {
    Arc::new(InMemoryUser::new(Some(name), Some("password"), Vec::new(), true).expect("a user"))
}

/// `new UsernamePasswordToken(new InMemoryUser($name, 'password'),
/// 'main')`.
fn token(name: &str) -> TokenRef {
    Arc::new(UsernamePasswordToken::new(user(name), "main", Vec::new()).expect("a token"))
}

/// `new Request()`.
fn request() -> RequestHandle {
    RequestHandle::new(Request::default())
}

/// `testAliasedEvents()`'s dispatches, then `$container->get('test_subscriber')
/// ->calledMethods`.
fn called_methods(test: &str) -> Option<PhpArray> {
    with_test_case(CLASS, test, |case| {
        case.create_client(
            &php_array!["test_case" => "AliasedEvents", "root_config" => "config.yml"],
            &PhpArray::new(),
        )
        .expect("createClient");
        let get = |id: &str| {
            case.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
                .expect("getContainer")
                .expect(id)
        };
        let dispatcher = dispatcher_of(&get("event_dispatcher")).expect("a dispatcher");

        dispatcher
            .dispatch(
                &mut AuthenticationSuccessEvent::new(token("John")),
                Some(AUTHENTICATION_SUCCESS),
            )
            .expect("dispatch");
        dispatcher
            .dispatch(
                &mut InteractiveLoginEvent::new(request(), token("John")),
                Some(INTERACTIVE_LOGIN),
            )
            .expect("dispatch");
        dispatcher
            .dispatch(
                &mut SwitchUserEvent::new(request(), user("John"), Some(token("Alice"))),
                Some(SWITCH_USER),
            )
            .expect("dispatch");

        let subscriber = callable_of(&get("test_subscriber")).expect("a listener");
        subscriber
            .downcast_ref::<TestSubscriber>()
            .expect("TestSubscriber")
            .called_methods()
    })
}

#[test]
fn testAliasedEvents() {
    let Some(called_methods) = called_methods("testAliasedEvents") else {
        return;
    };
    assert_eq!(
        php_array![
            "onAuthenticationSuccess" => 1,
            "onInteractiveLogin" => 1,
            "onSwitchUser" => 1,
        ],
        called_methods
    );
}

#[test]
fn the_calls_are_php_s() {
    let Some(called_methods) = called_methods("the_calls_are_php_s") else {
        return;
    };
    let recorded = &data(CLASS).expect("recorded")["kernels"]["config.yml"]["called_methods"];
    let recorded: PhpArray = recorded
        .as_object()
        .expect("calledMethods")
        .iter()
        .map(|(k, v)| (k.as_str(), Value::Int(v.as_i64().expect("a count"))))
        .collect();
    assert_eq!(recorded, called_methods);
}
