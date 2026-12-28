//! Port of `Tests/EventListener/FirewallListenerTest.php`.
//!
//! The mocked `LogoutUrlGenerator` is a real one with a current firewall,
//! which it does not have after `setCurrentFirewall(null)`.
//!
//! Upstream: symfony/security-bundle Tests/EventListener/FirewallListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_security_bundle::event_listener::firewall_listener::{FirewallListener, Map};
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::FinishRequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_http::firewall_map::{FirewallListeners, FirewallMapInterface};
use symfony_security_http::logout::LogoutUrlGenerator;

/// `$this->createStub(FirewallMapInterface::class)`.
struct StubMap;

impl FirewallMapInterface for StubMap {
    fn get_listeners(&self, _: &RequestHandle) -> Result<FirewallListeners, Throwable> {
        Ok(FirewallListeners::default())
    }
}

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

#[test]
fn testTheDispatcherArgumentOfTheOldSignatureIsDeprecated() {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::default()));
    let logout_url_generator = Arc::new(LogoutUrlGenerator::new(Some(request_stack), None, None));
    logout_url_generator.register_listener("main", "/logout", None, None, None, None);
    logout_url_generator.set_current_firewall(Some("main"), None);
    assert!(logout_url_generator.get_logout_path(None).is_ok());

    let (listener, deprecations) = symfony_deprecation_contracts::collect(|| {
        FirewallListener::with_dispatcher(
            Map::Other(Arc::new(StubMap)),
            Arc::new(EventDispatcher::new()),
            Arc::clone(&logout_url_generator),
        )
    });
    let messages: Vec<String> = deprecations
        .iter()
        .map(|seen| String::from_utf8_lossy(&seen.message).into_owned())
        .collect();
    assert_eq!(
        vec![
            "Since symfony/security-bundle 8.2: Passing an event dispatcher to \"Symfony\\Bundle\\SecurityBundle\\EventListener\\FirewallListener::__construct()\" is deprecated, the argument will be removed in 9.0."
        ],
        messages
    );

    listener.on_kernel_finish_request(&FinishRequestEvent::new(
        Arc::new(StubKernel),
        Handle::new(Request::default()),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        None,
    ));

    assert!(logout_url_generator.get_logout_path(None).is_err());
}
