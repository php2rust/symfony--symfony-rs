//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\RegisterGlobalSecurityEventListenersPassTest.php.
//!
//! The extension is the bundle's (`getContainerExtension()`), which has
//! the factories `SecurityBundle::build()` adds in PHP. The classes are
//! those PHP declares (`passes_recorded`), `TestSubscriber` and its
//! `getSubscribedEvents()` included.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/RegisterGlobalSecurityEventListenersPassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::SecurityBundle;
use rstest::rstest;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::kernel::bundle_interface::BundleInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};
use symfony_event_dispatcher::dependency_injection::RegisterListenersPass;

const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const CHECK_PASSPORT_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\CheckPassportEvent";
const LOGIN_FAILURE_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\LoginFailureEvent";
const LOGIN_SUCCESS_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\LoginSuccessEvent";
const LOGOUT_EVENT: &str = "Symfony\\Component\\Security\\Http\\Event\\LogoutEvent";
const AUTHENTICATION_TOKEN_CREATED_EVENT: &str =
    "Symfony\\Component\\Security\\Http\\Event\\AuthenticationTokenCreatedEvent";
const AUTHENTICATION_SUCCESS_EVENT: &str =
    "Symfony\\Component\\Security\\Core\\Event\\AuthenticationSuccessEvent";
const INTERACTIVE_LOGIN_EVENT: &str =
    "Symfony\\Component\\Security\\Http\\Event\\InteractiveLoginEvent";
/// `AuthenticationEvents::AUTHENTICATION_SUCCESS`.
const AUTHENTICATION_SUCCESS: &str = "security.authentication.success";
/// `SecurityEvents::INTERACTIVE_LOGIN`.
const INTERACTIVE_LOGIN: &str = "security.interactive_login";
const TEST_SUBSCRIBER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\Compiler\\TestSubscriber";

/// `setUp()`.
fn container() -> ContainerBuilder {
    let mut container = crate::passes_recorded::container();
    container.set_parameter("kernel.debug", false).unwrap();
    container
        .register("request_stack", Some("stdClass"))
        .unwrap();
    container
        .register("event_dispatcher", Some(EVENT_DISPATCHER))
        .unwrap();

    let security_bundle = SecurityBundle::new();
    container.register_extension(security_bundle.get_container_extension().unwrap().unwrap());

    container
        .add_compiler_pass(
            Pass::new(RegisterListenersPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .unwrap();
    container
        .get_compiler_pass_config()
        .set_removing_passes(Vec::new());
    container
        .get_compiler_pass_config()
        .set_after_removing_passes(Vec::new());

    security_bundle.build(&mut container).unwrap();
    container
}

fn load_firewalls(container: &mut ContainerBuilder, firewalls: PhpArray) {
    container
        .load_from_extension("security", Some(php_array! { "firewalls" => firewalls }))
        .unwrap();
}

fn main_firewall() -> PhpArray {
    php_array! {
        "main" => php_array! { "pattern" => "/", "http_basic" => true },
    }
}

/// `addTag('kernel.event_listener', ['method' => ..., 'event' => ...])`
/// and the other attributes.
fn listener_tag(method: &str, event: &str, more: &[(&str, Value)]) -> PhpArray {
    let mut tag = php_array! { "method" => method, "event" => event };
    for (key, value) in more {
        tag.insert(*key, value.clone());
    }
    tag
}

/// `app.security_listener` with the three listener tags of the tests.
fn register_security_listener(container: &mut ContainerBuilder, logout: &[(&str, Value)]) {
    let definition = container
        .register("app.security_listener", Some("stdClass"))
        .unwrap();
    definition.add_tag(
        "kernel.event_listener",
        listener_tag("onLogout", LOGOUT_EVENT, logout),
    );
    definition.add_tag(
        "kernel.event_listener",
        listener_tag(
            "onLoginSuccess",
            LOGIN_SUCCESS_EVENT,
            &[("priority", Value::Int(20))],
        ),
    );
    definition.add_tag(
        "kernel.event_listener",
        listener_tag("onAuthenticationSuccess", AUTHENTICATION_SUCCESS, &[]),
    );
}

/// `[$event, [$serviceId, $method], $priority]`.
type Listener = (String, (String, String), i64);

fn listener(event: &str, service: &str, method: &str, priority: i64) -> Listener {
    (
        event.to_owned(),
        (service.to_owned(), method.to_owned()),
        priority,
    )
}

/// `assertListeners($expectedListeners, $dispatcherId)`.
fn assert_listeners(
    container: &ContainerBuilder,
    expected_listeners: &[Listener],
    dispatcher_id: &str,
) {
    let mut actual_listeners: Vec<Listener> = Vec::new();
    let calls = container
        .find_definition(dispatcher_id)
        .unwrap()
        .method_calls();
    for (_, method_call) in calls.iter() {
        let method_call = method_call.as_array().unwrap();
        if method_call.get(&Key::Int(0)) != Some(&Value::from("addListener")) {
            continue;
        }
        let arguments = method_call
            .get(&Key::Int(1))
            .and_then(Value::as_array)
            .unwrap();
        let event = arguments
            .get(&Key::Int(0))
            .unwrap()
            .to_php_string()
            .unwrap();
        let callable = arguments
            .get(&Key::Int(1))
            .and_then(Value::as_array)
            .unwrap();
        // (string) $arguments[1][0]->getValues()[0]
        let closure =
            ServiceClosureArgument::from_value(callable.get(&Key::Int(0)).unwrap()).unwrap();
        let values = closure.values();
        let service = Reference::from_value(values.get(&Key::Int(0)).unwrap())
            .unwrap()
            .id()
            .to_owned();
        let method = callable.get(&Key::Int(1)).unwrap().to_php_string().unwrap();
        let priority = match arguments.get(&Key::Int(2)) {
            Some(Value::Int(priority)) => *priority,
            other => panic!("priority {other:?}"),
        };
        actual_listeners.push((
            event.to_string_lossy().into_owned(),
            (service, method.to_string_lossy().into_owned()),
            priority,
        ));
    }

    // array_uintersect($expectedListeners, $actualListeners, ...)
    let found_listeners: Vec<Listener> = expected_listeners
        .iter()
        .filter(|expected| actual_listeners.contains(expected))
        .cloned()
        .collect();

    assert_eq!(expected_listeners, found_listeners.as_slice());
}

const MAIN: &str = "security.event_dispatcher.main";

#[rstest]
#[case::check_passport(CHECK_PASSPORT_EVENT, CHECK_PASSPORT_EVENT)]
#[case::login_failure(LOGIN_FAILURE_EVENT, LOGIN_FAILURE_EVENT)]
#[case::login_success(LOGIN_SUCCESS_EVENT, LOGIN_SUCCESS_EVENT)]
#[case::logout(LOGOUT_EVENT, LOGOUT_EVENT)]
#[case::authentication_token_created(
    AUTHENTICATION_TOKEN_CREATED_EVENT,
    AUTHENTICATION_TOKEN_CREATED_EVENT
)]
#[case::authentication_success_name(AUTHENTICATION_SUCCESS, AUTHENTICATION_SUCCESS)]
#[case::interactive_login_name(INTERACTIVE_LOGIN, INTERACTIVE_LOGIN)]
// These events are ultimately registered by their event name instead of the FQN
#[case::authentication_success_event(AUTHENTICATION_SUCCESS_EVENT, AUTHENTICATION_SUCCESS)]
#[case::interactive_login_event(INTERACTIVE_LOGIN_EVENT, INTERACTIVE_LOGIN)]
fn testEventIsPropagated(#[case] configured_event: &str, #[case] registered_event: &str) {
    let mut container = container();
    load_firewalls(&mut container, main_firewall());

    container
        .register("app.security_listener", Some("stdClass"))
        .unwrap()
        .add_tag(
            "kernel.event_listener",
            listener_tag("onEvent", configured_event, &[]),
        );

    container.compile(false).unwrap();

    assert_listeners(
        &container,
        &[listener(
            registered_event,
            "app.security_listener",
            "onEvent",
            0,
        )],
        MAIN,
    );
}

fn three_listeners() -> Vec<Listener> {
    vec![
        listener(LOGOUT_EVENT, "app.security_listener", "onLogout", 0),
        listener(
            LOGIN_SUCCESS_EVENT,
            "app.security_listener",
            "onLoginSuccess",
            20,
        ),
        listener(
            AUTHENTICATION_SUCCESS,
            "app.security_listener",
            "onAuthenticationSuccess",
            0,
        ),
    ]
}

#[test]
fn testRegisterCustomListener() {
    let mut container = container();
    load_firewalls(&mut container, main_firewall());

    register_security_listener(&mut container, &[]);

    container.compile(false).unwrap();

    assert_listeners(&container, &three_listeners(), MAIN);
}

#[test]
fn testRegisterCustomSubscriber() {
    let mut container = container();
    load_firewalls(&mut container, main_firewall());

    container
        .register(TEST_SUBSCRIBER, None)
        .unwrap()
        .add_tag("kernel.event_subscriber", PhpArray::new());

    container.compile(false).unwrap();

    assert_listeners(
        &container,
        &[
            listener(LOGOUT_EVENT, TEST_SUBSCRIBER, "onLogout", -200),
            listener(
                CHECK_PASSPORT_EVENT,
                TEST_SUBSCRIBER,
                "onCheckPassport",
                120,
            ),
            listener(LOGIN_SUCCESS_EVENT, TEST_SUBSCRIBER, "onLoginSuccess", 0),
            listener(
                AUTHENTICATION_SUCCESS,
                TEST_SUBSCRIBER,
                "onAuthenticationSuccess",
                0,
            ),
        ],
        MAIN,
    );
}

fn register_api_dispatcher(container: &mut ContainerBuilder) {
    container
        .register("security.event_dispatcher.api", Some(EVENT_DISPATCHER))
        .unwrap()
        .add_tag("security.event_dispatcher", PhpArray::new())
        .set_public(true);
}

#[test]
fn testMultipleFirewalls() {
    let mut container = container();
    load_firewalls(
        &mut container,
        php_array! {
            "main" => php_array! { "pattern" => "/", "http_basic" => true },
            "api" => php_array! { "pattern" => "/api", "http_basic" => true },
        },
    );

    register_api_dispatcher(&mut container);

    register_security_listener(&mut container, &[]);

    container.compile(false).unwrap();

    assert_listeners(&container, &three_listeners(), MAIN);
    assert_listeners(
        &container,
        &three_listeners(),
        "security.event_dispatcher.api",
    );
}

#[test]
fn testListenerAlreadySpecific() {
    let mut container = container();
    load_firewalls(&mut container, main_firewall());

    register_api_dispatcher(&mut container);

    register_security_listener(
        &mut container,
        &[("dispatcher", Value::from("security.event_dispatcher.main"))],
    );

    container.compile(false).unwrap();

    assert_listeners(&container, &three_listeners(), MAIN);
}
