//! Port of `Tests/Security/FirewallMapTest.php`.
//!
//! The container is a [`TestContainer`] of contexts by id, which also
//! counts `get()` calls; the listener closure and the stubs of the
//! exception and logout listeners are [`StubListener`]s.
//!
//! Upstream: symfony/security-bundle Tests/Security/FirewallMapTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Value, php_array};
use php2rs_rustfony_security_bundle::security::{
    FirewallConfig, FirewallConfigOptions, FirewallContext, FirewallContextInterface,
    FirewallContextLocator, FirewallMap,
};
use rstest::rstest;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::{ExceptionEvent, RequestEvent};
use symfony_http_kernel::exception::Throwable;
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::firewall_map::{FirewallExceptionListener, FirewallMapInterface};

const ATTRIBUTE_FIREWALL_CONTEXT: &str = "_firewall_context";

/// A listener that does nothing.
pub struct StubListener;

impl FirewallListenerInterface for StubListener {
    fn class(&self) -> &'static str {
        "StubListener"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(true))
    }

    fn authenticate(&self, _: &mut RequestEvent) -> Result<(), Throwable> {
        Ok(())
    }
}

impl FirewallExceptionListener for StubListener {
    fn on_kernel_exception(&self, _: &mut ExceptionEvent) -> Result<(), Throwable> {
        Ok(())
    }
}

/// `new Container()` with contexts set, or `createMock(Container::class)`.
#[derive(Default)]
struct TestContainer {
    services: Vec<(String, Arc<dyn FirewallContextInterface>)>,
    gets: AtomicUsize,
}

impl FirewallContextLocator for TestContainer {
    fn get(&self, context_id: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        Ok(self
            .services
            .iter()
            .find(|(id, _)| id == context_id)
            .map(|(_, context)| Arc::clone(context))
            .expect("a service"))
    }
}

/// `createMock(RequestMatcherInterface::class)` expecting one
/// `matches()` call that returns `true`.
#[derive(Debug, Default)]
struct MockMatcher {
    calls: Mutex<usize>,
}

impl RequestMatcherInterface for MockMatcher {
    fn matches(
        &self,
        _: &mut Request,
    ) -> Result<bool, symfony_http_foundation::streamed_response::Throwable> {
        *self.calls.lock().unwrap() += 1;
        Ok(true)
    }
}

fn new_request(attributes: php2rs_compatibility_tools::value::PhpArray) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            attributes,
            ..Parameters::default()
        })
        .unwrap(),
    )
}

fn has(request: &RequestHandle, attribute: &str) -> bool {
    request.with(|r| r.attributes().has(attribute))
}

#[test]
fn testGetListenersWithEmptyMap() {
    let request = new_request(php_array![]);

    let container = Arc::new(TestContainer::default());

    let firewall_map = FirewallMap::new(container.clone(), Vec::new());

    let listeners = firewall_map.get_listeners(&request).unwrap();
    assert!(listeners.authentication.is_empty());
    assert!(listeners.exception.is_none());
    assert!(listeners.logout.is_none());
    assert!(
        firewall_map
            .get_firewall_config(&request)
            .unwrap()
            .is_none()
    );
    assert!(!has(&request, ATTRIBUTE_FIREWALL_CONTEXT));
    assert_eq!(0, container.gets.load(Ordering::SeqCst));
}

#[test]
fn testGetListenersWithInvalidParameter() {
    let request = new_request(php_array![]);
    request.with_mut(|r| {
        r.attributes_mut()
            .set(ATTRIBUTE_FIREWALL_CONTEXT, Value::from("foo"));
    });

    let container = Arc::new(TestContainer::default());

    let firewall_map = FirewallMap::new(container.clone(), Vec::new());

    let listeners = firewall_map.get_listeners(&request).unwrap();
    assert!(listeners.authentication.is_empty());
    assert!(listeners.exception.is_none());
    assert!(listeners.logout.is_none());
    assert!(
        firewall_map
            .get_firewall_config(&request)
            .unwrap()
            .is_none()
    );
    assert!(!has(&request, ATTRIBUTE_FIREWALL_CONTEXT));
    assert!(!has(&request, "_stateless"));
    assert_eq!(0, container.gets.load(Ordering::SeqCst));
}

#[rstest]
#[case::no_attribute(php_array![], false)]
#[case::stateful(php_array!["_stateless" => false], false)]
#[case::stateless(php_array!["_stateless" => true], true)]
fn testGetListeners(
    #[case] attributes: php2rs_compatibility_tools::value::PhpArray,
    #[case] expected_state: bool,
) {
    let request = new_request(attributes);
    let firewall_config = Arc::new(FirewallConfig::new(
        "main",
        "user_checker",
        FirewallConfigOptions {
            stateless: true,
            ..FirewallConfigOptions::default()
        },
    ));
    let listener: Arc<dyn FirewallListenerInterface> = Arc::new(StubListener);
    let exception_listener: Arc<dyn FirewallExceptionListener> = Arc::new(StubListener);
    let logout_listener: Arc<dyn FirewallListenerInterface> = Arc::new(StubListener);
    let firewall_context: Arc<dyn FirewallContextInterface> = Arc::new(FirewallContext::new(
        vec![listener.clone()],
        Some(exception_listener.clone()),
        Some(logout_listener.clone()),
        Some(firewall_config.clone()),
    ));

    let matcher = Arc::new(MockMatcher::default());

    let container = Arc::new(TestContainer {
        services: vec![(
            "security.firewall.map.context.foo".to_owned(),
            firewall_context,
        )],
        ..TestContainer::default()
    });

    let firewall_map = FirewallMap::new(
        container,
        vec![(
            "security.firewall.map.context.foo".to_owned(),
            Some(matcher.clone() as Arc<dyn RequestMatcherInterface>),
        )],
    );

    let listeners = firewall_map.get_listeners(&request).unwrap();
    assert_eq!(1, listeners.authentication.len());
    assert!(Arc::ptr_eq(&listener, &listeners.authentication[0]));
    assert!(Arc::ptr_eq(
        &exception_listener,
        listeners.exception.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &logout_listener,
        listeners.logout.as_ref().unwrap()
    ));
    assert_eq!(
        *firewall_config,
        *firewall_map.get_firewall_config(&request).unwrap().unwrap()
    );
    assert_eq!(
        Value::from("security.firewall.map.context.foo"),
        request.with(|r| r.attributes().get(ATTRIBUTE_FIREWALL_CONTEXT, Value::Null))
    );
    // assertEquals($expectedState, null) is true for false
    assert_eq!(
        expected_state,
        request.with(|r| r.attributes().get("_stateless", Value::Null).is_truthy())
    );
    assert_eq!(1, *matcher.calls.lock().unwrap());
}

#[test]
fn testGetListenersWithFirewallAttribute() {
    let request = new_request(php_array!["_firewall" => "main"]);

    let firewall_config = Arc::new(FirewallConfig::new(
        "main",
        "user_checker",
        FirewallConfigOptions::default(),
    ));
    let listener: Arc<dyn FirewallListenerInterface> = Arc::new(StubListener);
    let exception_listener: Arc<dyn FirewallExceptionListener> = Arc::new(StubListener);
    let logout_listener: Arc<dyn FirewallListenerInterface> = Arc::new(StubListener);
    let firewall_context: Arc<dyn FirewallContextInterface> = Arc::new(FirewallContext::new(
        vec![listener.clone()],
        Some(exception_listener.clone()),
        Some(logout_listener.clone()),
        Some(firewall_config.clone()),
    ));

    let matcher = Arc::new(MockMatcher::default());

    let container = Arc::new(TestContainer {
        services: vec![(
            "security.firewall.map.context.main".to_owned(),
            firewall_context,
        )],
        ..TestContainer::default()
    });

    let firewall_map = FirewallMap::new(
        container,
        vec![(
            "security.firewall.map.context.main".to_owned(),
            Some(matcher.clone() as Arc<dyn RequestMatcherInterface>),
        )],
    );

    let listeners = firewall_map.get_listeners(&request).unwrap();
    assert_eq!(1, listeners.authentication.len());
    assert!(Arc::ptr_eq(&listener, &listeners.authentication[0]));
    assert!(Arc::ptr_eq(
        &exception_listener,
        listeners.exception.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &logout_listener,
        listeners.logout.as_ref().unwrap()
    ));
    assert_eq!(
        *firewall_config,
        *firewall_map.get_firewall_config(&request).unwrap().unwrap()
    );
    assert_eq!(
        Value::from("security.firewall.map.context.main"),
        request.with(|r| r.attributes().get(ATTRIBUTE_FIREWALL_CONTEXT, Value::Null))
    );
    assert_eq!(0, *matcher.calls.lock().unwrap());
}

/// `getListeners()` throws a `\LogicException` with this message.
fn assert_logic_exception(map: &FirewallMap, request: &RequestHandle, message: &str) {
    let error = map.get_listeners(request).err().expect("an exception");
    let thrown = symfony_http_kernel::exception::to_thrown(&*error);
    assert_eq!("LogicException", thrown.class);
    assert_eq!(message, thrown.message.to_string_lossy());
}

#[test]
fn testGetListenersWithUnknownFirewallAttributeThrows() {
    let request = new_request(php_array!["_firewall" => "mian"]);

    let map = FirewallMap::new(
        Arc::new(TestContainer::default()),
        vec![("security.firewall.map.context.main".to_owned(), None)],
    );

    assert_logic_exception(
        &map,
        &request,
        "Invalid firewall \"mian\" requested by the route: no firewall with this name is configured.",
    );
}

#[test]
fn testGetListenersWithNonStringFirewallAttributeThrows() {
    let request = new_request(php_array!["_firewall" => php_array!["main"]]);

    let map = FirewallMap::new(Arc::new(TestContainer::default()), Vec::new());

    assert_logic_exception(
        &map,
        &request,
        "The \"_firewall\" route default must be a non-empty string, \"array\" given.",
    );
}
