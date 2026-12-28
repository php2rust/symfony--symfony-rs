//! Port of `Tests/Security/LazyFirewallContextTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Security/LazyFirewallContextTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Handle, PhpString};
use php2rs_rustfony_security_bundle::security::LazyFirewallContext;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_http::firewall::FirewallListenerInterface;

/// `createMock(FirewallListenerInterface::class)`: `supports()` returns
/// `null` once, `authenticate()` is never called.
#[derive(Default)]
struct LazyListener {
    supports: AtomicUsize,
}

impl FirewallListenerInterface for LazyListener {
    fn class(&self) -> &'static str {
        "AbstractListener@anonymous"
    }

    fn supports(&self, _: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.supports.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    }

    fn authenticate(&self, _: &mut RequestEvent) -> Result<(), Throwable> {
        panic!("authenticate() must NOT be called eagerly");
    }
}

/// `createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!()
    }
}

#[test]
fn testPostRequestWithOnlyLazyAuthenticatorsIsHandledLazily() {
    let lazy_listener = Arc::new(LazyListener::default());

    let token_storage = Arc::new(TokenStorage::new());

    let context =
        LazyFirewallContext::new(vec![lazy_listener.clone()], None, None, None, token_storage);

    let request = Handle::new(
        Request::create_with(
            "/public-route",
            Create {
                method: Some(PhpString::from("POST")),
                ..Create::default()
            },
        )
        .unwrap(),
    );
    let mut event = RequestEvent::new(
        Arc::new(StubKernel),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );

    context.authenticate(&mut event).unwrap();

    // No response should be set for a lazy firewall on a public route.
    assert!(!event.has_response());
    assert_eq!(1, lazy_listener.supports.load(Ordering::SeqCst));
}
