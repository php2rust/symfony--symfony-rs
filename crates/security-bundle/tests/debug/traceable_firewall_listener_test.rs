//! Port of `Tests/Debug/TraceableFirewallListenerTest.php`.
//!
//! The mocked `FirewallMap` is a real one whose only context, matching
//! every request, has no config and the listener.
//! `testOnKernelRequestRecordsAuthenticatorsInfo` stays pending: it needs
//! authenticators that authenticate (`Passport`, `TraceableAuthenticator`).
//!
//! Upstream: symfony/security-bundle Tests/Debug/TraceableFirewallListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::Handle;
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_bundle::debug::TraceableFirewallListener;
use symfony_security_bundle::event_listener::firewall_listener::Map;
use symfony_security_bundle::security::{
    FirewallContext, FirewallContextInterface, FirewallContextLocator, FirewallMap,
};
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::logout::LogoutUrlGenerator;

/// `new class extends AbstractListener`.
#[derive(Default)]
struct CountingListener {
    call_count: AtomicUsize,
}

impl FirewallListenerInterface for CountingListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Http\\Firewall\\AbstractListener@anonymous"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(true))
    }

    fn authenticate(&self, _: &mut RequestEvent) -> Result<(), Throwable> {
        self.call_count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!()
    }
}

/// The context of every request.
struct Contexts(Arc<dyn FirewallContextInterface>);

impl FirewallContextLocator for Contexts {
    fn get(&self, _: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable> {
        Ok(Arc::clone(&self.0))
    }
}

#[test]
fn testOnKernelRequestRecordsListeners() {
    let request = Handle::new(Request::new(Parameters::default()).unwrap());
    let mut event = RequestEvent::new(
        Arc::new(StubKernel),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    event.set_response(Handle::new(Response::default()));
    let listener = Arc::new(CountingListener::default());
    let context = FirewallContext::new(vec![listener.clone()], None, None, None);
    let firewall_map = Arc::new(FirewallMap::new(
        Arc::new(Contexts(Arc::new(context))),
        vec![("security.firewall.map.context.main".to_owned(), None)],
    ));

    let firewall = TraceableFirewallListener::new(
        Map::Bundle(firewall_map),
        Arc::new(EventDispatcher::new()),
        Arc::new(LogoutUrlGenerator::new(None, None, None)),
    );
    firewall.configure_logout_url_generator(&event).unwrap();
    firewall.on_kernel_request(&mut event).unwrap();

    let listeners = firewall.get_wrapped_listeners();
    assert_eq!(1, listeners.len());
    assert_eq!(listener.class(), listeners[0].stub);
    assert_eq!(1, listener.call_count.load(Ordering::SeqCst));
}
